#![warn(clippy::pedantic)]

mod app;
mod audio;
mod export;
mod morse;
mod ui;

use std::env;
use std::error::Error;
use std::io;
use std::time::Duration;

use ratatui::crossterm::event::{
    self, Event, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal;

use app::{App, Timings};

type Res<T> = Result<T, Box<dyn Error>>;

const FRAME_TIME: Duration = Duration::from_millis(16);
const USAGE: &str = "usage: morse-tui [--hold-dot-ms <ms>] \
                     [--letter-gap-ms <ms>]";

fn main() -> Res<()> {
    let Some(timings) = parse_args()? else {
        return Ok(());
    };
    enable_ansi_support();
    let mut terminal = ratatui::init();
    let enhanced = enable_keyboard_enhancement();
    let mut app = App::new(enhanced || cfg!(windows), timings);
    let result = run(&mut terminal, &mut app);
    if enhanced {
        disable_keyboard_enhancement();
    }
    ratatui::restore();
    result
}

fn parse_args() -> Res<Option<Timings>> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args
        .iter()
        .any(|arg| matches!(arg.as_str(), "-h" | "--help"))
    {
        println!("{USAGE}");
        return Ok(None);
    }
    let mut timings = Timings::default();
    let mut index = 0;
    while index < args.len() {
        index = apply_arg(&args, index, &mut timings)?;
    }
    Ok(Some(timings))
}

struct ArgError(String);

impl std::fmt::Debug for ArgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::fmt::Display for ArgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for ArgError {}

fn apply_arg(
    args: &[String],
    index: usize,
    timings: &mut Timings,
) -> Result<usize, ArgError> {
    let arg = args[index].as_str();
    match arg {
        "--hold-dot-ms" => {
            timings.hold_dot_max = parse_ms(args, index, arg)?;
        }
        "--letter-gap-ms" => {
            timings.letter_gap = parse_ms(args, index, arg)?;
        }
        _ => {
            return Err(ArgError(format!("unknown argument: {arg}\n{USAGE}")));
        }
    }
    Ok(index + 2)
}

fn parse_ms(
    args: &[String],
    index: usize,
    flag: &str,
) -> Result<Duration, ArgError> {
    let value = args.get(index + 1).ok_or_else(|| {
        ArgError(format!("missing value for {flag}\n{USAGE}"))
    })?;
    let ms: u64 = value
        .parse()
        .map_err(|_| ArgError(format!("invalid value for {flag}: {value}")))?;
    if ms == 0 {
        return Err(ArgError(format!("{flag} must be greater than 0")));
    }
    Ok(Duration::from_millis(ms))
}

#[cfg(windows)]
fn enable_ansi_support() {
    let _ = ratatui::crossterm::ansi_support::supports_ansi();
}

#[cfg(not(windows))]
fn enable_ansi_support() {}

fn enable_keyboard_enhancement() -> bool {
    let supported = terminal::supports_keyboard_enhancement().unwrap_or(false);
    if !supported {
        return false;
    }
    let flags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
        | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
        | KeyboardEnhancementFlags::REPORT_EVENT_TYPES;
    execute!(io::stdout(), PushKeyboardEnhancementFlags(flags)).is_ok()
}

fn disable_keyboard_enhancement() {
    let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags);
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> Res<()> {
    loop {
        app.tick();
        terminal.draw(|frame| ui::draw(frame, app))?;
        if app.should_quit() {
            return Ok(());
        }
        poll_event(app)?;
    }
}

fn poll_event(app: &mut App) -> Res<()> {
    if !event::poll(FRAME_TIME)? {
        return Ok(());
    }
    if let Event::Key(key) = event::read()? {
        app.handle_key(key);
    }
    Ok(())
}
