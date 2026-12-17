use std::path::PathBuf;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
};

use crate::audio::{Audio, RecordedAudio};
use crate::export;
use crate::morse;

pub const DEFAULT_HOLD_DOT_MAX: Duration = Duration::from_millis(220);
pub const DEFAULT_LETTER_GAP: Duration = Duration::from_millis(800);
const HOLD_TIMEOUT: Duration = Duration::from_secs(2);
const DOT_TONE: Duration = Duration::from_millis(90);
const ERROR_TIME: Duration = Duration::from_millis(800);
const TOAST_TIME: Duration = Duration::from_secs(3);
const PROMPT_MAX: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Normal,
    Blind,
}

struct Hold {
    started: Instant,
    last_event: Instant,
}

struct TimedTone {
    until: Instant,
    symbol: char,
}

struct Toast {
    text: String,
    error: bool,
    until: Instant,
}

#[derive(Clone, Copy)]
pub struct Timings {
    pub hold_dot_max: Duration,
    pub letter_gap: Duration,
}

impl Default for Timings {
    fn default() -> Self {
        Self {
            hold_dot_max: DEFAULT_HOLD_DOT_MAX,
            letter_gap: DEFAULT_LETTER_GAP,
        }
    }
}

pub struct App {
    path: String,
    text: String,
    commit_at: Option<Instant>,
    hold_keys: bool,
    view: View,
    timings: Timings,
    audio: Audio,
    hold: Option<Hold>,
    timed_tone: Option<TimedTone>,
    error_until: Option<Instant>,
    recording: bool,
    recorded: Option<RecordedAudio>,
    prompt: Option<String>,
    toast: Option<Toast>,
    quit: bool,
}

impl App {
    pub fn new(hold_keys: bool, timings: Timings) -> Self {
        Self {
            path: String::new(),
            text: String::new(),
            commit_at: None,
            hold_keys,
            view: View::Normal,
            timings,
            audio: Audio::start(),
            hold: None,
            timed_tone: None,
            error_until: None,
            recording: false,
            recorded: None,
            prompt: None,
            toast: None,
            quit: false,
        }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn commit_in(&self) -> Option<Duration> {
        let deadline = self.commit_at?;
        Some(deadline.saturating_duration_since(Instant::now()))
    }

    pub fn hold_keys(&self) -> bool {
        self.hold_keys
    }

    pub fn blind(&self) -> bool {
        self.view == View::Blind
    }

    pub fn hold_dot_max(&self) -> Duration {
        self.timings.hold_dot_max
    }

    pub fn audio_available(&self) -> bool {
        self.audio.available()
    }

    pub fn is_recording(&self) -> bool {
        self.recording
    }

    pub fn prompt(&self) -> Option<&str> {
        self.prompt.as_deref()
    }

    pub fn toast(&self) -> Option<(&str, bool)> {
        let toast = self.toast.as_ref()?;
        (Instant::now() < toast.until)
            .then_some((toast.text.as_str(), toast.error))
    }

    pub fn should_quit(&self) -> bool {
        self.quit
    }

    pub fn hold_elapsed(&self) -> Option<Duration> {
        self.hold.as_ref().map(|hold| hold.started.elapsed())
    }

    pub fn timed_tone(&self) -> Option<char> {
        self.timed_tone.as_ref().map(|tone| tone.symbol)
    }

    pub fn error_active(&self) -> bool {
        self.error_until.is_some_and(|until| Instant::now() < until)
    }

    pub fn tick(&mut self) {
        self.expire_tone();
        self.expire_hold();
        self.commit_if_due();
        let playing = self.hold.is_some() || self.timed_tone.is_some();
        self.audio.set_playing(playing);
    }

    fn expire_tone(&mut self) {
        let finished = self
            .timed_tone
            .as_ref()
            .is_some_and(|tone| Instant::now() >= tone.until);
        if finished {
            self.timed_tone = None;
        }
    }

    fn expire_hold(&mut self) {
        let stale = self
            .hold
            .as_ref()
            .is_some_and(|hold| hold.last_event.elapsed() >= HOLD_TIMEOUT);
        if stale {
            self.finish_hold();
        }
    }

    fn commit_if_due(&mut self) {
        if self.hold.is_some() {
            return;
        }
        let due = self
            .commit_at
            .is_some_and(|deadline| Instant::now() >= deadline);
        if due {
            self.commit_current();
        }
    }

    fn commit_current(&mut self) {
        self.commit_at = None;
        if self.path.is_empty() {
            return;
        }
        if let Some(symbol) = morse::decode(&self.path) {
            self.text.push(symbol);
        }
        self.path.clear();
        self.error_until = None;
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if has_ctrl_c(&key) {
            self.quit = true;
            return;
        }
        if self.prompt.is_some() {
            self.handle_prompt_key(key);
            return;
        }
        match key.kind {
            KeyEventKind::Press => self.handle_press(key),
            KeyEventKind::Repeat => self.handle_repeat(key.code),
            KeyEventKind::Release => self.handle_release(key.code),
        }
    }

    fn handle_press(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.quit = true,
            KeyCode::Char('r') => self.toggle_recording(),
            KeyCode::Char('b' | 'B') => {
                self.view = match self.view {
                    View::Normal => View::Blind,
                    View::Blind => View::Normal,
                };
            }
            KeyCode::Char(' ') if self.hold_keys => self.start_hold(),
            KeyCode::Char(' ') => self.key_symbol('.', DOT_TONE),
            KeyCode::Backspace => self.clear(),
            _ => {}
        }
    }

    fn handle_prompt_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Repeat && key.code == KeyCode::Backspace {
            self.pop_prompt_char();
        }
        if key.kind != KeyEventKind::Press {
            return;
        }
        match key.code {
            KeyCode::Esc => self.cancel_prompt(),
            KeyCode::Enter => self.confirm_save(),
            KeyCode::Backspace => self.pop_prompt_char(),
            KeyCode::Char(ch) if !matches!(ch, '/' | '\\') => {
                self.push_prompt_char(ch);
            }
            _ => {}
        }
    }

    fn handle_repeat(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char(' ') => self.touch_hold(),
            KeyCode::Backspace => self.clear(),
            _ => {}
        }
    }

    fn touch_hold(&mut self) {
        if let Some(hold) = &mut self.hold {
            hold.last_event = Instant::now();
        }
    }

    fn handle_release(&mut self, code: KeyCode) {
        if code == KeyCode::Char(' ') {
            self.finish_hold();
        }
    }

    fn start_hold(&mut self) {
        let now = Instant::now();
        if self.hold.is_some() {
            self.touch_hold();
            return;
        }
        self.hold = Some(Hold {
            started: now,
            last_event: now,
        });
        self.timed_tone = None;
    }

    fn finish_hold(&mut self) {
        let Some(hold) = self.hold.take() else {
            return;
        };
        let dot_max = self.timings.hold_dot_max;
        self.push_symbol(hold_symbol(hold.started.elapsed(), dot_max));
    }

    fn key_symbol(&mut self, symbol: char, duration: Duration) {
        if self.hold.is_some() {
            return;
        }
        self.push_symbol(symbol);
        self.timed_tone = Some(TimedTone {
            until: Instant::now() + duration,
            symbol,
        });
    }

    fn push_symbol(&mut self, symbol: char) {
        let candidate = format!("{}{symbol}", self.path);
        if morse::is_valid_path(&candidate) {
            self.path = candidate;
            let gap = self.timings.letter_gap;
            self.commit_at = Some(Instant::now() + gap);
            self.error_until = None;
        } else {
            self.error_until = Some(Instant::now() + ERROR_TIME);
        }
    }

    fn clear(&mut self) {
        if !self.path.is_empty() {
            self.path.clear();
            self.commit_at = None;
            self.error_until = None;
            return;
        }
        self.text.pop();
    }

    fn toggle_recording(&mut self) {
        if self.recording {
            self.stop_recording();
        } else {
            self.start_recording();
        }
    }

    fn start_recording(&mut self) {
        if self.hold.is_some() {
            return;
        }
        if !self.audio.start_recording() {
            self.set_toast("audio unavailable", true);
            return;
        }
        self.recording = true;
        self.recorded = None;
    }

    fn stop_recording(&mut self) {
        self.recording = false;
        let recorded = self.audio.stop_recording();
        self.commit_current();
        if recorded.is_silent() {
            self.set_toast("nothing recorded", true);
            return;
        }
        self.recorded = Some(recorded);
        self.prompt = Some(String::new());
    }

    fn push_prompt_char(&mut self, ch: char) {
        let Some(input) = &mut self.prompt else {
            return;
        };
        if input.chars().count() < PROMPT_MAX {
            input.push(ch);
        }
    }

    fn pop_prompt_char(&mut self) {
        if let Some(input) = &mut self.prompt {
            input.pop();
        }
    }

    fn cancel_prompt(&mut self) {
        self.prompt = None;
        self.recorded = None;
        self.set_toast("save cancelled", false);
    }

    fn confirm_save(&mut self) {
        let Some(input) = self.prompt.take() else {
            return;
        };
        let name = input.trim().to_owned();
        if name.is_empty() {
            self.prompt = Some(input);
            return;
        }
        let Some(recorded) = self.recorded.take() else {
            return;
        };
        let filename = export::mp3_filename(&name);
        let path = PathBuf::from(&filename);
        let outcome = export::save_mp3(&path, &recorded, &self.text);
        match outcome {
            Ok(()) => self.set_toast(format!("saved {filename}"), false),
            Err(err) => {
                self.set_toast(format!("save failed: {err}"), true);
            }
        }
    }

    fn set_toast(&mut self, text: impl Into<String>, error: bool) {
        self.toast = Some(Toast {
            text: text.into(),
            error,
            until: Instant::now() + TOAST_TIME,
        });
    }
}

fn has_ctrl_c(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL)
        && key.code == KeyCode::Char('c')
}

fn hold_symbol(duration: Duration, dot_max: Duration) -> char {
    if duration < dot_max { '.' } else { '-' }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{DEFAULT_HOLD_DOT_MAX, hold_symbol};

    #[test]
    fn short_hold_is_a_dot_and_long_hold_is_a_dash() {
        let max = DEFAULT_HOLD_DOT_MAX;
        assert_eq!(hold_symbol(Duration::from_millis(50), max), '.');
        assert_eq!(hold_symbol(Duration::from_millis(219), max), '.');
        assert_eq!(hold_symbol(max, max), '-');
        assert_eq!(hold_symbol(Duration::from_millis(400), max), '-');
    }
}
