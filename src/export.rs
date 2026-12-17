use std::error::Error;
use std::fs;
use std::path::Path;

use id3::frame::Comment;
use id3::{Tag, TagLike, Version};
use shine_rs::{
    Mp3EncoderConfig, SUPPORTED_SAMPLE_RATES, StereoMode, encode_pcm_to_mp3,
};

use crate::audio::RecordedAudio;

const SILENCE_FLOOR: f32 = 0.002;
const SILENCE_PAD_MS: u32 = 100;

pub fn mp3_filename(input: &str) -> String {
    let name = input.trim();
    if name.to_ascii_lowercase().ends_with(".mp3") {
        name.to_string()
    } else {
        format!("{name}.mp3")
    }
}

pub fn save_mp3(
    path: &Path,
    recording: &RecordedAudio,
    text: &str,
) -> Result<(), Box<dyn Error>> {
    let samples = trim_silence(&recording.samples, recording.sample_rate);
    if samples.is_empty() {
        return Err("nothing recorded".into());
    }
    let (pcm, sample_rate, bitrate) =
        prepare_pcm(samples, recording.sample_rate);
    let config = Mp3EncoderConfig::new()
        .sample_rate(sample_rate)
        .bitrate(bitrate)
        .channels(1)
        .stereo_mode(StereoMode::Mono);
    let mp3 = encode_pcm_to_mp3(config, &pcm)?;
    fs::write(path, &mp3)?;
    write_tags(path, text)?;
    Ok(())
}

fn trim_silence(samples: &[f32], sample_rate: u32) -> &[f32] {
    let first = samples
        .iter()
        .position(|sample| sample.abs() > SILENCE_FLOOR);
    let Some(first) = first else {
        return &[];
    };
    let last = samples
        .iter()
        .rposition(|sample| sample.abs() > SILENCE_FLOOR)
        .unwrap_or(first);
    let pad = usize::try_from(sample_rate * SILENCE_PAD_MS / 1000).unwrap_or(0);
    let start = first.saturating_sub(pad);
    let end = (last + pad + 1).min(samples.len());
    &samples[start..end]
}

fn prepare_pcm(samples: &[f32], source_rate: u32) -> (Vec<i16>, u32, u32) {
    let target_rate = if SUPPORTED_SAMPLE_RATES.contains(&source_rate) {
        source_rate
    } else {
        44_100
    };
    let resampled = if target_rate == source_rate {
        samples.to_vec()
    } else {
        resample(samples, source_rate, target_rate)
    };
    let pcm = resampled.into_iter().map(to_i16).collect();
    let bitrate = if target_rate >= 32_000 { 128 } else { 64 };
    (pcm, target_rate, bitrate)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "sample is clamped to the i16 range before conversion"
)]
fn to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16
}

#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "recordings are short so these sample indices stay small"
)]
fn resample(samples: &[f32], source_rate: u32, target_rate: u32) -> Vec<f32> {
    if samples.is_empty() {
        return Vec::new();
    }
    let ratio = f64::from(source_rate) / f64::from(target_rate);
    let target_len = ((samples.len() as f64) / ratio).round() as usize;
    let target_len = target_len.max(1);
    let mut output = Vec::with_capacity(target_len);
    let last = samples.len() - 1;
    for index in 0..target_len {
        let position = index as f64 * ratio;
        let left = (position.floor() as usize).min(last);
        let right = (left + 1).min(last);
        let fraction = (position - left as f64) as f32;
        let sample =
            samples[left] + (samples[right] - samples[left]) * fraction;
        output.push(sample);
    }
    output
}

fn write_tags(path: &Path, text: &str) -> Result<(), Box<dyn Error>> {
    let mut tag = Tag::new();
    tag.set_title(text);
    tag.set_artist("morse-learn-tui");
    tag.add_frame(Comment {
        lang: "eng".to_string(),
        description: "decoded text".to_string(),
        text: text.to_string(),
    });
    tag.write_to_path(path, Version::Id3v24)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{mp3_filename, to_i16};

    #[test]
    fn filename_gets_mp3_extension_once() {
        assert_eq!(mp3_filename("hello"), "hello.mp3");
        assert_eq!(mp3_filename(" hello "), "hello.mp3");
        assert_eq!(mp3_filename("hello.mp3"), "hello.mp3");
        assert_eq!(mp3_filename("hello.MP3"), "hello.MP3");
    }

    #[test]
    fn samples_clamp_to_i16_range() {
        assert_eq!(to_i16(0.0), 0);
        assert_eq!(to_i16(2.0), i16::MAX);
        assert_eq!(to_i16(-2.0), -i16::MAX);
    }
}
