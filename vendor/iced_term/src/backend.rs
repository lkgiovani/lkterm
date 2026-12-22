use crate::actions::Action;
use crate::pty::Drained;
use crate::search::{self, Found, Step};
use crate::settings::BackendSettings;
use alacritty_terminal::event::{
    Event, EventListener, Notify, OnResize, WindowSize,
};
use alacritty_terminal::event_loop::{EventLoop, Msg, Notifier};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Direction, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionRange, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};
use alacritty_terminal::term::{
    self, cell::Cell, test::TermSize, viewport_to_point, Term, TermMode,
};
use alacritty_terminal::tty;
use iced::keyboard::Modifiers;
use iced_core::Size;
use std::borrow::Cow;
use std::cmp::min;
use std::io::Result;
use std::ops::{Index, RangeInclusive};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

const URL_REGEX: &str = r#"(ipfs:|ipns:|magnet:|mailto:|gemini://|gopher://|https://|http://|news:|file://|git://|ssh:|ftp://)[^\u{0000}-\u{001F}\u{007F}-\u{009F}<>"\s{-}\^⟨⟩`]+"#;

#[derive(Debug, Clone)]
pub enum Command {
    Write(Vec<u8>),
    Scroll(i32),
    Resize(Option<Size<f32>>, Option<Size<f32>>),
    SelectStart(SelectionType, (f32, f32)),
    SelectUpdate((f32, f32)),
    ProcessLink(LinkAction, Point),
    MouseReport(MouseButton, Modifiers, Point, bool),
    ProcessAlacrittyEvent(Event),
}

#[derive(Debug, Clone)]
pub enum MouseMode {
    Sgr,
    Normal(bool),
}

impl From<TermMode> for MouseMode {
    fn from(term_mode: TermMode) -> Self {
        if term_mode.contains(TermMode::SGR_MOUSE) {
            MouseMode::Sgr
        } else if term_mode.contains(TermMode::UTF8_MOUSE) {
            MouseMode::Normal(true)
        } else {
            MouseMode::Normal(false)
        }
    }
}

#[derive(Debug, Clone)]
pub enum MouseButton {
    LeftButton = 0,
    MiddleButton = 1,
    RightButton = 2,
    LeftMove = 32,
    MiddleMove = 33,
    RightMove = 34,
    NoneMove = 35,
    ScrollUp = 64,
    ScrollDown = 65,
    Other = 99,
}

#[derive(Debug, Clone)]
pub enum LinkAction {
    Clear,
    Hover,
    Open,
}

#[derive(Clone, Copy, Debug)]
pub struct TerminalSize {
    /// Exact advance of one glyph. It is fractional, so a run of N glyphs
    /// drawn as one text covers exactly N cells.
    pub cell_width: f32,
    pub cell_height: f32,
    num_cols: u16,
    num_lines: u16,
    layout_width: f32,
    layout_height: f32,
}

impl Default for TerminalSize {
    fn default() -> Self {
        Self {
            cell_width: 1.0,
            cell_height: 1.0,
            num_cols: 80,
            num_lines: 50,
            layout_width: 80.0,
            layout_height: 50.0,
        }
    }
}

impl Dimensions for TerminalSize {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn columns(&self) -> usize {
        self.num_cols as usize
    }

    fn last_column(&self) -> Column {
        Column(self.num_cols as usize - 1)
    }

    fn bottommost_line(&self) -> Line {
        Line(self.num_lines as i32 - 1)
    }

    fn screen_lines(&self) -> usize {
        self.num_lines as usize
    }
}

impl From<TerminalSize> for WindowSize {
    fn from(size: TerminalSize) -> Self {
        Self {
            num_lines: size.num_lines,
            num_cols: size.num_cols,
            cell_width: size.cell_width.round() as u16,
            cell_height: size.cell_height.round() as u16,
        }
    }
}

pub struct Backend {
    term: Arc<FairMutex<Term<EventProxy>>>,
    size: TerminalSize,
    /// The way to the program. `None`: the terminal has no program, or its
    /// program was stopped.
    notifier: Option<Notifier>,
    /// The last directory that the shell reported.
    cwd: Arc<Mutex<Option<String>>>,
    last_content: RenderableContent,
    wakeup_pending: Arc<AtomicBool>,
    pub(crate) url_regex: RegexSearch,
    /// lkterm: finds the paths of files.
    file_regex: RegexSearch,
    /// The hovered link is the path of a file, not a URL.
    hovers_file: bool,
    /// What the user looks for. Its matches on screen are marked.
    search: Option<RegexSearch>,
}

impl Backend {
    pub fn new(
        id: u64,
        pty_event_proxy_sender: mpsc::UnboundedSender<Event>,
        settings: BackendSettings,
    ) -> Result<Self> {
        let pty_config = tty::Options {
            shell: Some(tty::Shell::new(settings.program, settings.args)),
            working_directory: settings.working_directory,
            env: settings.env,
            // Read what the program wrote before it ended. A command that
            // prints its result and exits must not lose that result.
            drain_on_exit: true,
            // Quote the arguments like a C runtime expects them, so an
            // argument with spaces arrives as one argument.
            #[cfg(target_os = "windows")]
            escape_args: true,
        };

        let (mut backend, event_proxy) = Self::parts(pty_event_proxy_sender);
        let cwd = backend.cwd.clone();
        let pty =
            Drained::new(tty::new(&pty_config, backend.size.into(), id)?, cwd);

        // `true`: read what the program wrote before it ended.
        let drain_on_exit = true;
        let pty_event_loop = EventLoop::new(
            backend.term.clone(),
            event_proxy,
            pty,
            drain_on_exit,
            false,
        )?;

        backend.notifier = Some(Notifier(pty_event_loop.channel()));
        let _ = pty_event_loop.spawn();

        Ok(backend)
    }

    /// A terminal without a program. It shows nothing until a program
    /// writes to it, and keys go nowhere.
    pub fn detached(
        pty_event_proxy_sender: mpsc::UnboundedSender<Event>,
    ) -> Self {
        Self::parts(pty_event_proxy_sender).0
    }

    /// A terminal without a program, and the way for a program to tell it
    /// about events.
    fn parts(
        pty_event_proxy_sender: mpsc::UnboundedSender<Event>,
    ) -> (Self, EventProxy) {
        let config = term::Config::default();
        let terminal_size = TerminalSize::default();

        let wakeup_pending = Arc::new(AtomicBool::new(false));
        let event_proxy = EventProxy {
            sender: pty_event_proxy_sender,
            wakeup_pending: wakeup_pending.clone(),
        };

        let mut term = Term::new(config, &terminal_size, event_proxy.clone());

        let mut initial_content = RenderableContent {
            terminal_size,
            ..RenderableContent::default()
        };
        initial_content.snapshot(&mut term);

        let backend = Self {
            term: Arc::new(FairMutex::new(term)),
            size: terminal_size,
            notifier: None,
            cwd: Arc::new(Mutex::new(None)),
            last_content: initial_content,
            wakeup_pending,
            url_regex: RegexSearch::new(URL_REGEX).expect("invalid url regexp"),
            file_regex: search::file_regex(),
            hovers_file: false,
            search: None,
        };

        (backend, event_proxy)
    }

    /// The last directory that the shell reported with OSC 7.
    pub fn cwd(&self) -> Option<String> {
        self.cwd.lock().ok()?.clone()
    }

    /// Sends bytes to the program, if there is one.
    fn notify<B: Into<Cow<'static, [u8]>>>(&self, bytes: B) {
        if let Some(notifier) = &self.notifier {
            notifier.notify(bytes);
        }
    }

    pub fn handle(&mut self, cmd: Command) -> Action {
        let mut action = Action::default();
        let term = self.term.clone();
        let mut term = term.lock();
        match cmd {
            Command::ProcessAlacrittyEvent(event) => {
                match event {
                    // Clear the flag before the sync that follows this call.
                    // Output parsed after this point queues a new wakeup.
                    Event::Wakeup => {
                        self.wakeup_pending.store(false, Ordering::Release);
                    },
                    Event::Exit => {
                        action = Action::Shutdown;
                    },
                    Event::Title(title) => {
                        action = Action::ChangeTitle(title);
                    },
                    Event::ResetTitle => {
                        action = Action::ResetTitle;
                    },
                    Event::PtyWrite(pty) => self.notify(pty.into_bytes()),
                    _ => {},
                };
            },
            Command::Write(input) => {
                self.write(input);
                term.scroll_display(Scroll::Bottom);
            },
            Command::Scroll(delta) => {
                self.scroll(&mut term, delta);
            },
            Command::Resize(layout_size, font_measure) => {
                self.resize(&mut term, layout_size, font_measure);
            },
            Command::SelectStart(selection_type, (x, y)) => {
                self.start_selection(&mut term, selection_type, x, y);
            },
            Command::SelectUpdate((x, y)) => {
                self.update_selection(&mut term, x, y);
            },
            Command::ProcessLink(link_action, point) => {
                action = self.process_link_action(&term, link_action, point);
            },
            Command::MouseReport(button, modifiers, point, pressed) => {
                // lkterm: a click for the program ends the selection that
                // the user made with Shift.
                if pressed && matches!(button, MouseButton::LeftButton) {
                    term.selection = None;
                }
                self.process_mouse_report(button, modifiers, point, pressed);
            },
        };

        action
    }

    fn process_link_action(
        &mut self,
        terminal: &Term<EventProxy>,
        link_action: LinkAction,
        point: Point,
    ) -> Action {
        match link_action {
            LinkAction::Hover => {
                self.last_content.hovered_hyperlink = self.regex_match_at(
                    terminal,
                    point,
                    &mut self.url_regex.clone(),
                );
                self.hovers_file = false;
                if self.last_content.hovered_hyperlink.is_none() {
                    self.last_content.hovered_hyperlink = self.regex_match_at(
                        terminal,
                        point,
                        &mut self.file_regex.clone(),
                    );
                    self.hovers_file = true;
                }
            },
            LinkAction::Clear => {
                self.last_content.hovered_hyperlink = None;
            },
            LinkAction::Open => return self.open_link(terminal),
        };

        Action::default()
    }

    fn open_link(&self, terminal: &Term<EventProxy>) -> Action {
        if let Some(range) = &self.last_content.hovered_hyperlink {
            let start = range.start();
            let end = range.end();
            let grid = terminal.grid();

            let mut url = String::from(grid.index(*start).c);
            for indexed in grid.iter_from(*start) {
                url.push(indexed.c);
                if indexed.point == *end {
                    break;
                }
            }

            if self.hovers_file {
                return Action::OpenFile(url);
            }
            // A link that fails to open must not close the terminal.
            let _ = open::that(url);
        }

        Action::default()
    }

    /// Looks for `text` and selects one match. An empty text ends the
    /// search: the marks go away, and the selection stays.
    pub fn search(&mut self, text: &str, step: Step) -> Found {
        self.search = search::regex_of(text);
        let term = self.term.clone();
        let mut term = term.lock();
        match &mut self.search {
            Some(regex) => search::go(&mut term, regex, step),
            None => Found::default(),
        }
    }

    fn process_mouse_report(
        &self,
        button: MouseButton,
        modifiers: Modifiers,
        point: Point,
        pressed: bool,
    ) {
        let mut mods = 0;
        if modifiers.contains(Modifiers::SHIFT) {
            mods += 4;
        }
        if modifiers.contains(Modifiers::ALT) {
            mods += 8;
        }
        if modifiers.contains(Modifiers::COMMAND) {
            mods += 16;
        }

        match MouseMode::from(self.last_content.terminal_mode) {
            MouseMode::Sgr => {
                self.sgr_mouse_report(point, button as u8 + mods, pressed)
            },
            MouseMode::Normal(is_utf8) => {
                if pressed {
                    self.normal_mouse_report(
                        point,
                        button as u8 + mods,
                        is_utf8,
                    )
                } else {
                    self.normal_mouse_report(point, 3 + mods, is_utf8)
                }
            },
        }
    }

    fn sgr_mouse_report(&self, point: Point, button: u8, pressed: bool) {
        let c = if pressed { 'M' } else { 'm' };

        let msg = format!(
            "\x1b[<{};{};{}{}",
            button,
            point.column + 1,
            point.line + 1,
            c
        );

        self.notify(msg.as_bytes().to_vec());
    }

    fn normal_mouse_report(&self, point: Point, button: u8, is_utf8: bool) {
        let Point { line, column } = point;
        let max_point = if is_utf8 { 2015 } else { 223 };

        if line >= max_point || column >= max_point {
            return;
        }

        let mut msg = vec![b'\x1b', b'[', b'M', 32 + button];

        let mouse_pos_encode = |pos: usize| -> Vec<u8> {
            let pos = 32 + 1 + pos;
            let first = 0xC0 + pos / 64;
            let second = 0x80 + (pos & 63);
            vec![first as u8, second as u8]
        };

        if is_utf8 && column >= Column(95) {
            msg.append(&mut mouse_pos_encode(column.0));
        } else {
            msg.push(32 + 1 + column.0 as u8);
        }

        if is_utf8 && line >= 95 {
            msg.append(&mut mouse_pos_encode(line.0 as usize));
        } else {
            msg.push(32 + 1 + line.0 as u8);
        }

        self.notify(msg);
    }

    fn start_selection(
        &mut self,
        terminal: &mut Term<EventProxy>,
        selection_type: SelectionType,
        x: f32,
        y: f32,
    ) {
        let location = Self::selection_point(
            x,
            y,
            &self.size,
            terminal.grid().display_offset(),
        );
        terminal.selection = Some(Selection::new(
            selection_type,
            location,
            self.selection_side(x),
        ));
    }

    fn update_selection(
        &mut self,
        terminal: &mut Term<EventProxy>,
        x: f32,
        y: f32,
    ) {
        let display_offset = terminal.grid().display_offset();
        if let Some(ref mut selection) = terminal.selection {
            let location =
                Self::selection_point(x, y, &self.size, display_offset);
            selection.update(location, self.selection_side(x));
        }
    }

    pub fn selection_point(
        x: f32,
        y: f32,
        terminal_size: &TerminalSize,
        display_offset: usize,
    ) -> Point {
        let col = (x.max(0.0) / terminal_size.cell_width) as usize;
        let col = min(Column(col), Column(terminal_size.num_cols as usize - 1));

        let line = (y.max(0.0) / terminal_size.cell_height) as usize;
        let line = min(line, terminal_size.num_lines as usize - 1);

        viewport_to_point(display_offset, Point::new(line, col))
    }

    fn selection_side(&self, x: f32) -> Side {
        let cell_x = x.rem_euclid(self.size.cell_width);

        if cell_x > self.size.cell_width / 2.0 {
            Side::Right
        } else {
            Side::Left
        }
    }

    fn resize(
        &mut self,
        terminal: &mut Term<EventProxy>,
        layout_size: Option<Size<f32>>,
        font_measure: Option<Size<f32>>,
    ) {
        let mut size = self.size;

        if let Some(layout) = layout_size {
            size.layout_height = layout.height;
            size.layout_width = layout.width;
        };

        if let Some(measure) = font_measure {
            // Whole pixels for the height keep every line at the same
            // vertical subpixel position. The width stays exact.
            size.cell_height = measure.height.floor().max(1.0);
            size.cell_width = measure.width.max(1.0);
        }

        let lines = (size.layout_height / size.cell_height).floor() as u16;
        let cols = (size.layout_width / size.cell_width).floor() as u16;
        if lines == 0 || cols == 0 {
            return;
        }
        size.num_lines = lines;
        size.num_cols = cols;

        let grid_changed = size.num_lines != self.size.num_lines
            || size.num_cols != self.size.num_cols;
        let cell_changed = size.cell_width != self.size.cell_width
            || size.cell_height != self.size.cell_height;
        self.size = size;

        // A resize makes the shell repaint. Send it only when it is real,
        // or every event causes output, and that output causes an event.
        if grid_changed || cell_changed {
            if let Some(notifier) = &mut self.notifier {
                notifier.on_resize(size.into());
            }
        }
        if grid_changed {
            terminal.resize(TermSize::new(
                size.num_cols as usize,
                size.num_lines as usize,
            ));
        }
    }

    fn write<I: Into<Cow<'static, [u8]>>>(&self, input: I) {
        self.notify(input);
    }

    fn scroll(&mut self, terminal: &mut Term<EventProxy>, delta_value: i32) {
        if delta_value != 0 {
            let scroll = Scroll::Delta(delta_value);
            if terminal
                .mode()
                .contains(TermMode::ALTERNATE_SCROLL | TermMode::ALT_SCREEN)
            {
                let line_cmd = if delta_value > 0 { b'A' } else { b'B' };
                let mut content = vec![];

                for _ in 0..delta_value.abs() {
                    content.push(0x1b);
                    content.push(b'O');
                    content.push(line_cmd);
                }

                self.notify(content);
            } else {
                terminal.grid_mut().scroll_display(scroll);
            }
        }
    }

    /// The text of the terminal: scrollback and screen, without the empty
    /// lines at the start and at the end. `max_lines` keeps only the last
    /// lines.
    pub fn text(&self, max_lines: Option<usize>) -> String {
        let text = {
            let term = self.term.lock();
            let start = Point::new(term.topmost_line(), Column(0));
            let end = Point::new(term.bottommost_line(), term.last_column());
            term.bounds_to_string(start, end)
        };
        let text = trim_blank_lines(&text);

        match max_lines {
            Some(count) => last_lines(text, count).to_string(),
            None => text.to_string(),
        }
    }

    pub fn selectable_content(&self) -> String {
        self.term.lock().selection_to_string().unwrap_or_default()
    }

    pub fn sync(&mut self) {
        let term = self.term.clone();
        let mut term = term.lock();
        self.internal_sync(&mut term);
    }

    fn internal_sync(&mut self, terminal: &mut Term<EventProxy>) {
        self.last_content.snapshot(terminal);
        self.last_content.terminal_size = self.size;
        self.last_content.matches = match &mut self.search {
            Some(regex) => visible_regex_match_iter(terminal, regex).collect(),
            None => Vec::new(),
        };
    }

    pub fn renderable_content(&self) -> &RenderableContent {
        &self.last_content
    }

    /// Based on alacritty/src/display/hint.rs > regex_match_at
    /// Retrieve the match, if the specified point is inside the content matching the regex.
    fn regex_match_at(
        &self,
        terminal: &Term<EventProxy>,
        point: Point,
        regex: &mut RegexSearch,
    ) -> Option<Match> {
        let x = visible_regex_match_iter(terminal, regex)
            .find(|rm| rm.contains(&point));
        x
    }
}

/// Copied from alacritty/src/display/hint.rs:
/// Iterate over all visible regex matches.
fn visible_regex_match_iter<'a>(
    term: &'a Term<EventProxy>,
    regex: &'a mut RegexSearch,
) -> impl Iterator<Item = Match> + 'a {
    let viewport_start = Line(-(term.grid().display_offset() as i32));
    let viewport_end = viewport_start + term.bottommost_line();
    let mut start =
        term.line_search_left(Point::new(viewport_start, Column(0)));
    let mut end = term.line_search_right(Point::new(viewport_end, Column(0)));
    start.line = start.line.max(viewport_start - 100);
    end.line = end.line.min(viewport_end + 100);

    RegexIter::new(start, end, Direction::Right, term, regex)
        .skip_while(move |rm| rm.end().line < viewport_start)
        .take_while(move |rm| rm.start().line <= viewport_end)
}

/// `text` without the empty lines at its start and at its end. The first
/// line with text keeps its indentation.
fn trim_blank_lines(text: &str) -> &str {
    let text = text.trim_end();
    let first_text = text.len() - text.trim_start().len();
    let line_start =
        text[..first_text].rfind('\n').map_or(0, |index| index + 1);

    &text[line_start..]
}

/// The last `count` lines of `text`.
fn last_lines(text: &str, count: usize) -> &str {
    if count == 0 {
        return "";
    }

    match text.rmatch_indices('\n').nth(count - 1) {
        Some((index, _)) => &text[index + 1..],
        None => text,
    }
}

/// One visible cell and its position in the grid.
#[derive(Debug, Clone)]
pub struct RenderableCell {
    pub point: Point,
    pub cell: Cell,
}

/// What the view needs to draw one frame.
///
/// It holds the visible cells only. A copy of the whole grid includes the
/// scrollback, and that copy on every event made the terminal slow.
pub struct RenderableContent {
    pub cells: Vec<RenderableCell>,
    pub display_offset: usize,
    pub cursor_point: Point,
    pub hovered_hyperlink: Option<RangeInclusive<Point>>,
    pub selectable_range: Option<SelectionRange>,
    /// The matches of the search that are on screen.
    pub matches: Vec<Match>,
    pub cursor: Cell,
    pub terminal_mode: TermMode,
    pub terminal_size: TerminalSize,
}

impl RenderableContent {
    fn snapshot(&mut self, terminal: &mut Term<EventProxy>) {
        self.selectable_range = match &terminal.selection {
            Some(selection) => selection.to_range(terminal),
            None => None,
        };
        self.cursor = terminal.grid_mut().cursor_cell().clone();
        self.terminal_mode = *terminal.mode();

        let grid = terminal.grid();
        self.display_offset = grid.display_offset();
        self.cursor_point = grid.cursor.point;
        self.cells.clear();
        self.cells
            .extend(grid.display_iter().map(|indexed| RenderableCell {
                point: indexed.point,
                cell: indexed.cell.clone(),
            }));
    }
}

impl Default for RenderableContent {
    fn default() -> Self {
        Self {
            cells: Vec::new(),
            display_offset: 0,
            cursor_point: Point::default(),
            hovered_hyperlink: None,
            selectable_range: None,
            matches: Vec::new(),
            cursor: Cell::default(),
            terminal_mode: TermMode::empty(),
            terminal_size: TerminalSize::default(),
        }
    }
}

impl Backend {
    /// Stops the loop of the PTY. The loop drops the PTY, and that ends the
    /// program. The terminal and its text stay.
    pub fn stop(&mut self) {
        if let Some(notifier) = self.notifier.take() {
            let _ = notifier.0.send(Msg::Shutdown);
        }
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Clone)]
pub struct EventProxy {
    sender: mpsc::UnboundedSender<Event>,
    /// True while a redraw request waits for the UI thread.
    wakeup_pending: Arc<AtomicBool>,
}

impl EventListener for EventProxy {
    /// The PTY thread calls this while it holds the terminal lock, and the
    /// UI thread needs that lock to draw. So this function must never block:
    /// with a bounded channel, a burst of output filled the channel and the
    /// two threads waited for each other forever.
    fn send_event(&self, event: Event) {
        // One pending redraw request is enough. More of them only add work.
        if matches!(event, Event::Wakeup)
            && self.wakeup_pending.swap(true, Ordering::AcqRel)
        {
            return;
        }

        let _ = self.sender.send(event);
    }
}

#[cfg(test)]
mod tests {
    use super::{last_lines, trim_blank_lines};

    #[test]
    fn trim_blank_lines_keeps_the_indentation_of_the_first_line() {
        assert_eq!(trim_blank_lines("\n \n  one\ntwo\n\n"), "  one\ntwo");
        assert_eq!(trim_blank_lines("one"), "one");
        assert_eq!(trim_blank_lines(" \n\n"), "");
        assert_eq!(trim_blank_lines(""), "");
    }

    #[test]
    fn last_lines_keeps_the_end_of_the_text() {
        let text = "one\ntwo\nthree";
        assert_eq!(last_lines(text, 0), "");
        assert_eq!(last_lines(text, 1), "three");
        assert_eq!(last_lines(text, 2), "two\nthree");
        assert_eq!(last_lines(text, 3), text);
        assert_eq!(last_lines(text, 9), text);
    }
}
