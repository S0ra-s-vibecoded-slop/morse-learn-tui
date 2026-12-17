#![warn(clippy::pedantic)]

mod app;
mod audio;
mod export;
mod morse;
mod ui;

use std::error::Error;
use std::io;
use std::time::Duration;

use ratatui::crossterm::event::{
    self, Event, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal;

use app::App;

type Res<T> = Result<T, Box<dyn Error>>;

const FRAME_TIME: Duration = Duration::from_millis(16);

fn main() -> Res<()> {
    let mut terminal = ratatui::init();
    let enhanced = enable_keyboard_enhancement();
    let mut app = App::new(enhanced);
    let result = run(&mut terminal, &mut app);
    if enhanced {
        disable_keyboard_enhancement();
    }
    ratatui::restore();
    result
}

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
