use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use crate::app::App;
use crate::morse;

fn title() -> Color {
    rgb_or(Color::Rgb(225, 230, 240), Color::White)
}

fn idle() -> Color {
    rgb_or(Color::Rgb(170, 175, 185), Color::Gray)
}

fn dim() -> Color {
    rgb_or(Color::Rgb(75, 78, 88), Color::DarkGray)
}

fn green() -> Color {
    rgb_or(Color::Rgb(55, 235, 90), Color::Green)
}

fn orange() -> Color {
    rgb_or(Color::Rgb(255, 125, 25), Color::Yellow)
}

#[cfg(windows)]
fn rgb_or(rgb: Color, fallback: Color) -> Color {
    if ratatui::crossterm::ansi_support::supports_ansi() {
        rgb
    } else {
        fallback
    }
}

#[cfg(not(windows))]
#[expect(
    clippy::missing_const_for_fn,
    reason = "mirrors the Windows runtime capability check"
)]
fn rgb_or(rgb: Color, _fallback: Color) -> Color {
    rgb
}
const COL_STEP: usize = 5;
const ROW_STEP: usize = 2;
const NUMBERS_WIDTH: u16 = 20;
const BOARDS_GAP: u16 = 3;
const BOARDS_WIDTH: u16 = morse::TREE_WIDTH + BOARDS_GAP + NUMBERS_WIDTH;

#[derive(Clone, Copy)]
struct Cell {
    ch: char,
    style: Style,
}

pub fn draw(frame: &mut Frame, app: &App) {
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(morse::TREE_HEIGHT),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(3),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .split(frame.area());
    draw_header(frame, chunks[1], app.is_recording());
    if !app.blind() {
        draw_boards(frame, chunks[3], app);
    }
    draw_status(frame, chunks[5], app.path());
    draw_tone(frame, chunks[6], app);
    draw_text(frame, chunks[8], app.text());
    draw_footer(frame, chunks[10], app);
    if let Some(input) = app.prompt() {
        draw_prompt(frame, frame.area(), input);
    }
}

fn draw_header(frame: &mut Frame, area: Rect, recording: bool) {
    let mut spans = vec![
        Span::styled("M O R S E", Style::new().fg(title()).bold()),
        Span::styled("  ▼  ", Style::new().fg(Color::Yellow).bold()),
        Span::styled("C O D E", Style::new().fg(title()).bold()),
    ];
    if recording {
        spans
            .push(Span::styled("   ● REC", Style::new().fg(Color::Red).bold()));
    }
    let paragraph =
        Paragraph::new(Line::from(spans)).alignment(Alignment::Center);
    frame.render_widget(paragraph, area);
}

fn draw_boards(frame: &mut Frame, area: Rect, app: &App) {
    let width = BOARDS_WIDTH.min(area.width);
    let x = area.x + (area.width - width) / 2;
    let boards = Rect::new(x, area.y, width, area.height);
    let columns = Layout::horizontal([
        Constraint::Length(morse::TREE_WIDTH),
        Constraint::Length(BOARDS_GAP),
        Constraint::Min(NUMBERS_WIDTH),
    ])
    .split(boards);
    draw_tree(frame, columns[0], app.path());
    draw_numbers(frame, columns[2], app.path());
}

fn draw_tree(frame: &mut Frame, area: Rect, path: &str) {
    let grid = build_tree(path);
    let lines: Vec<Line> = grid.into_iter().map(row_to_line).collect();
    frame.render_widget(Paragraph::new(lines), area);
}

fn draw_numbers(frame: &mut Frame, area: Rect, path: &str) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(dim()))
        .title(Span::styled(" numbers ", Style::new().fg(title()).bold()));
    let lines: Vec<Line> = morse::NUMBERS
        .iter()
        .map(|number| number_line(number, path))
        .collect();
    let paragraph = Paragraph::new(lines)
        .alignment(Alignment::Center)
        .block(block);
    frame.render_widget(paragraph, area);
}

fn number_line(number: &morse::Number, path: &str) -> Line<'static> {
    let exact = !path.is_empty() && number.code == path;
    let candidate = !path.is_empty() && number.code.starts_with(path);
    let token_style = if exact {
        Style::new().fg(Color::Black).bg(orange()).bold()
    } else if candidate {
        Style::new().fg(green()).bold()
    } else {
        Style::new().fg(idle())
    };
    let mut spans = vec![
        Span::styled(number_token(number), token_style),
        Span::raw(" "),
    ];
    for (index, symbol) in number.code.chars().enumerate() {
        if index > 0 {
            spans.push(Span::raw(" "));
        }
        spans.push(Span::styled(
            symbol.to_string(),
            number_symbol_style(path, index, candidate, exact),
        ));
    }
    Line::from(spans)
}

fn number_token(number: &morse::Number) -> String {
    if number.code.ends_with('-') {
        format!("[{}]", number.digit)
    } else {
        format!("({})", number.digit)
    }
}

fn number_symbol_style(
    path: &str,
    index: usize,
    candidate: bool,
    exact: bool,
) -> Style {
    if candidate && (exact || index < path.len()) {
        Style::new().fg(green()).bold()
    } else {
        Style::new().fg(dim())
    }
}

fn draw_status(frame: &mut Frame, area: Rect, path: &str) {
    let line = status_line(path);
    let paragraph = Paragraph::new(line).alignment(Alignment::Center);
    frame.render_widget(paragraph, area);
}

fn status_line(path: &str) -> Line<'static> {
    if path.is_empty() {
        return Line::from(Span::styled(
            "press a dot or dash to begin",
            Style::new().fg(Color::DarkGray),
        ));
    }
    let mut spans = Vec::new();
    if let Some(symbol) = morse::decode(path) {
        spans.push(Span::styled(
            symbol.to_string(),
            Style::new().fg(orange()).bold(),
        ));
        spans.push(Span::raw("   "));
    }
    spans.push(Span::styled(
        spaced_code(path),
        Style::new().fg(Color::White).bold(),
    ));
    Line::from(spans)
}

fn draw_tone(frame: &mut Frame, area: Rect, app: &App) {
    let line = tone_line(app);
    let paragraph = Paragraph::new(line).alignment(Alignment::Center);
    frame.render_widget(paragraph, area);
}

fn draw_text(frame: &mut Frame, area: Rect, text: &str) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(dim()))
        .title(Span::styled(" text ", Style::new().fg(title()).bold()));
    let capacity = usize::from(area.width.saturating_sub(3));
    let content = if text.is_empty() {
        String::from("decoded text appears here")
    } else {
        tail_text(text, capacity)
    };
    let style = if text.is_empty() {
        Style::new().fg(Color::DarkGray)
    } else {
        Style::new().fg(Color::White)
    };
    let paragraph = Paragraph::new(content).style(style).block(block);
    frame.render_widget(paragraph, area);
}

fn draw_prompt(frame: &mut Frame, area: Rect, input: &str) {
    let width = 52.min(area.width);
    let height = 4.min(area.height);
    let x = area.x + (area.width - width) / 2;
    let y = area.y + (area.height - height) / 2;
    let popup = Rect::new(x, y, width, height);
    frame.render_widget(Clear, popup);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(orange()))
        .title(Span::styled(" save mp3 ", Style::new().fg(orange()).bold()));
    let input_line = Line::from(vec![
        Span::styled("> ", Style::new().fg(green()).bold()),
        Span::styled(input.to_string(), Style::new().fg(Color::White).bold()),
        Span::styled("▌", Style::new().fg(orange()).bold()),
    ]);
    let hint_line = Line::from(Span::styled(
        "Enter: save   Esc: cancel   (.mp3 auto-added)",
        Style::new().fg(Color::DarkGray),
    ));
    let paragraph = Paragraph::new(vec![input_line, hint_line]).block(block);
    frame.render_widget(paragraph, popup);
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App) {
    let key_hint = if app.hold_keys() {
        "hold SPACE: key"
    } else {
        "Space: key"
    };
    let record_hint = if app.is_recording() {
        "r: stop recording"
    } else {
        "r: record"
    };
    let text = format!(
        "{key_hint}   Backspace: delete   {record_hint}   \
         b: blind   q: quit"
    );
    let line = Line::from(Span::styled(text, Style::new().fg(Color::DarkGray)));
    let paragraph = Paragraph::new(line).alignment(Alignment::Center);
    frame.render_widget(paragraph, area);
}

fn tone_line(app: &App) -> Line<'static> {
    if let Some(elapsed) = app.hold_elapsed() {
        let kind = if elapsed < app.hold_dot_max() {
            "DOT"
        } else {
            "DASH"
        };
        let text = format!("● KEYING {} ms  → {kind}", elapsed.as_millis());
        return Line::from(Span::styled(
            text,
            Style::new().fg(orange()).bold(),
        ));
    }
    if app.error_active() {
        return Line::from(Span::styled(
            "no letter on that branch",
            Style::new().fg(Color::Red).bold(),
        ));
    }
    if let Some(symbol) = app.timed_tone() {
        let name = if symbol == '.' { "dot" } else { "dash" };
        return Line::from(Span::styled(
            format!("● {name}"),
            Style::new().fg(green()).bold(),
        ));
    }
    if let Some((text, error)) = app.toast() {
        let color = if error { Color::Red } else { green() };
        return Line::from(Span::styled(
            text.to_string(),
            Style::new().fg(color).bold(),
        ));
    }
    if let Some(remaining) = app.commit_in() {
        return Line::from(Span::styled(
            format!("○ next letter in {} ms", remaining.as_millis()),
            Style::new().fg(Color::Gray),
        ));
    }
    if app.is_recording() {
        return Line::from(Span::styled(
            "● recording",
            Style::new().fg(Color::Red).bold(),
        ));
    }
    if !app.audio_available() {
        return Line::from(Span::styled(
            "○ audio unavailable",
            Style::new().fg(Color::DarkGray),
        ));
    }
    Line::from(Span::styled("○ ready", Style::new().fg(Color::DarkGray)))
}

fn build_tree(path: &str) -> Vec<Vec<Cell>> {
    let width = usize::from(morse::TREE_WIDTH);
    let height = usize::from(morse::TREE_HEIGHT);
    let blank = Cell {
        ch: ' ',
        style: Style::new(),
    };
    let mut grid = vec![vec![blank; width]; height];
    draw_edges(&mut grid, path);
    draw_nodes(&mut grid, path);
    grid
}

fn draw_edges(grid: &mut [Vec<Cell>], path: &str) {
    for node in morse::NODES.iter().filter(|node| !node.code.is_empty()) {
        let Some(parent) = parent_of(node) else {
            continue;
        };
        let style = edge_style(path.starts_with(node.code));
        draw_edge(grid, parent, node, style);
    }
}

fn draw_edge(
    grid: &mut [Vec<Cell>],
    from: &morse::Node,
    to: &morse::Node,
    style: Style,
) {
    let from_x = node_left(from) + 1;
    let from_y = node_top(from);
    let to_x = node_left(to) + 1;
    let to_y = node_top(to);
    if from_y == to_y {
        for x in from_x.min(to_x)..=from_x.max(to_x) {
            set_cell(grid, x, from_y, '─', style);
        }
        return;
    }
    for y in from_y.min(to_y)..=from_y.max(to_y) {
        set_cell(grid, from_x, y, '│', style);
    }
}

fn draw_nodes(grid: &mut [Vec<Cell>], path: &str) {
    for node in morse::NODES {
        let token = node_token(node);
        let style = node_style(node, path);
        let left = node_left(node);
        let top = node_top(node);
        for (offset, ch) in token.into_iter().enumerate() {
            set_cell(grid, left + offset, top, ch, style);
        }
    }
}

fn row_to_line(row: Vec<Cell>) -> Line<'static> {
    let spans: Vec<Span> = row
        .into_iter()
        .map(|cell| Span::styled(cell.ch.to_string(), cell.style))
        .collect();
    Line::from(spans)
}

fn node_token(node: &morse::Node) -> [char; 3] {
    let Some(letter) = node.letter else {
        return ['─', '▼', '─'];
    };
    if node.code.ends_with('-') {
        ['[', letter, ']']
    } else {
        ['(', letter, ')']
    }
}

fn node_style(node: &morse::Node, path: &str) -> Style {
    if !node.code.is_empty() && node.code == path {
        return Style::new().fg(Color::Black).bg(orange()).bold();
    }
    if !node.code.is_empty() && path.starts_with(node.code) {
        return Style::new().fg(Color::Black).bg(green()).bold();
    }
    if node.letter.is_none() {
        return Style::new().fg(Color::Yellow).bold();
    }
    Style::new().fg(idle())
}

fn edge_style(lit: bool) -> Style {
    if lit {
        Style::new().fg(green()).bold()
    } else {
        Style::new().fg(dim())
    }
}

fn parent_of(node: &morse::Node) -> Option<&'static morse::Node> {
    let parent_code = node.code.strip_suffix(['.', '-'])?;
    morse::node_for_code(parent_code)
}

fn node_left(node: &morse::Node) -> usize {
    usize::from(node.col) * COL_STEP
}

fn node_top(node: &morse::Node) -> usize {
    usize::from(node.row) * ROW_STEP
}

fn set_cell(
    grid: &mut [Vec<Cell>],
    x: usize,
    y: usize,
    ch: char,
    style: Style,
) {
    if let Some(cell) = grid.get_mut(y).and_then(|row| row.get_mut(x)) {
        *cell = Cell { ch, style };
    }
}

fn spaced_code(code: &str) -> String {
    code.chars()
        .map(|ch| ch.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

fn tail_text(text: &str, capacity: usize) -> String {
    let total = text.chars().count();
    if total <= capacity {
        return text.to_string();
    }
    text.chars().skip(total - capacity).collect()
}
