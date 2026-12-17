use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

const TONE_HZ: f32 = 700.0;
const VOLUME: f32 = 0.22;
const RAMP: f32 = 0.005;
const SILENCE_THRESHOLD: f32 = 0.002;

pub struct RecordedAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

impl RecordedAudio {
    pub fn is_silent(&self) -> bool {
        !self
            .samples
            .iter()
            .any(|sample| sample.abs() > SILENCE_THRESHOLD)
    }
}

struct Recorder {
    active: AtomicBool,
    samples: Mutex<Vec<f32>>,
}

impl Recorder {
    fn new() -> Self {
        Self {
            active: AtomicBool::new(false),
            samples: Mutex::new(Vec::new()),
        }
    }
}

struct OpenedStream {
    stream: cpal::Stream,
    sample_rate: u32,
}

pub struct Audio {
    playing: Arc<AtomicBool>,
    recorder: Arc<Recorder>,
    stream: Option<cpal::Stream>,
    sample_rate: u32,
}

impl Audio {
    pub fn start() -> Self {
        let playing = Arc::new(AtomicBool::new(false));
        let recorder = Arc::new(Recorder::new());
        let opened =
            open_stream(Arc::clone(&playing), Arc::clone(&recorder)).ok();
        let (stream, sample_rate) = match opened {
            Some(opened) => (Some(opened.stream), opened.sample_rate),
            None => (None, 44_100),
        };
        Self {
            playing,
            recorder,
            stream,
            sample_rate,
        }
    }

    pub fn available(&self) -> bool {
        self.stream.is_some()
    }

    pub fn set_playing(&self, playing: bool) {
        self.playing.store(playing, Ordering::Relaxed);
    }

    pub fn start_recording(&self) -> bool {
        if self.stream.is_none() {
            return false;
        }
        self.recorder.active.store(false, Ordering::Release);
        if let Ok(mut buffer) = self.recorder.samples.lock() {
            buffer.clear();
        }
        self.recorder.active.store(true, Ordering::Release);
        true
    }

    pub fn stop_recording(&self) -> RecordedAudio {
        self.recorder.active.store(false, Ordering::Release);
        let samples = self
            .recorder
            .samples
            .lock()
            .map(|mut buffer| std::mem::take(&mut *buffer))
            .unwrap_or_default();
        RecordedAudio {
            samples,
            sample_rate: self.sample_rate,
        }
    }
}

fn open_stream(
    playing: Arc<AtomicBool>,
    recorder: Arc<Recorder>,
) -> Result<OpenedStream, Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let Some(device) = host.default_output_device() else {
        return Err("no audio output device".into());
    };
    let supported = device.default_output_config()?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let sample_rate = config.sample_rate;
    let stream = build_for_format(format, &device, config, playing, recorder)?;
    Ok(OpenedStream {
        stream,
        sample_rate,
    })
}

fn build_for_format(
    format: SampleFormat,
    device: &cpal::Device,
    config: StreamConfig,
    playing: Arc<AtomicBool>,
    recorder: Arc<Recorder>,
) -> Result<cpal::Stream, Box<dyn std::error::Error>> {
    match format {
        SampleFormat::F32 => {
            Ok(build_stream::<f32>(device, config, playing, recorder)?)
        }
        SampleFormat::F64 => {
            Ok(build_stream::<f64>(device, config, playing, recorder)?)
        }
        SampleFormat::I16 => {
            Ok(build_stream::<i16>(device, config, playing, recorder)?)
        }
        SampleFormat::U16 => {
            Ok(build_stream::<u16>(device, config, playing, recorder)?)
        }
        SampleFormat::I32 => {
            Ok(build_stream::<i32>(device, config, playing, recorder)?)
        }
        SampleFormat::U32 => {
            Ok(build_stream::<u32>(device, config, playing, recorder)?)
        }
        SampleFormat::I8 => {
            Ok(build_stream::<i8>(device, config, playing, recorder)?)
        }
        SampleFormat::U8 => {
            Ok(build_stream::<u8>(device, config, playing, recorder)?)
        }
        _ => Err(format!("unsupported sample format: {format:?}").into()),
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "sample rates fit exactly enough in f32 for phase stepping"
)]
fn build_stream<T>(
    device: &cpal::Device,
    config: StreamConfig,
    playing: Arc<AtomicBool>,
    recorder: Arc<Recorder>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels);
    let sample_rate = config.sample_rate as f32;
    let mut phase = 0.0_f32;
    let mut gain = 0.0_f32;
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            let target = if playing.load(Ordering::Relaxed) {
                VOLUME
            } else {
                0.0
            };
            let mut capture = recorder
                .active
                .load(Ordering::Relaxed)
                .then(|| recorder.samples.lock().ok())
                .flatten();
            render_block(
                data,
                channels,
                sample_rate,
                target,
                &mut phase,
                &mut gain,
                capture.as_deref_mut(),
            );
        },
        |_| {},
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

fn render_block<T>(
    data: &mut [T],
    channels: usize,
    sample_rate: f32,
    target: f32,
    phase: &mut f32,
    gain: &mut f32,
    capture: Option<&mut Vec<f32>>,
) where
    T: SizedSample + FromSample<f32>,
{
    if let Some(buffer) = capture {
        for frame in data.chunks_mut(channels) {
            let sample = tone_sample(phase, gain, target, sample_rate);
            buffer.push(sample);
            frame.fill(T::from_sample(sample));
        }
        return;
    }
    for frame in data.chunks_mut(channels) {
        let sample = tone_sample(phase, gain, target, sample_rate);
        frame.fill(T::from_sample(sample));
    }
}

fn tone_sample(
    phase: &mut f32,
    gain: &mut f32,
    target: f32,
    sample_rate: f32,
) -> f32 {
    *gain += (target - *gain) * RAMP;
    let sample = (*phase * TAU).sin() * *gain;
    *phase = (*phase + TONE_HZ / sample_rate).fract();
    sample
}
