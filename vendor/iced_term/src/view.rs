use crate::backend::{
    Backend, Command, LinkAction, MouseButton, RenderableContent,
};
use crate::bindings::{BindingAction, BindingsLayout, InputKind};
use crate::terminal::{Event, Terminal};
use crate::theme::TerminalStyle;
use alacritty_terminal::index::Point as TerminalGridPoint;
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::term::{cell, TermMode};
use alacritty_terminal::vte::ansi::{self as ansi, NamedColor};
use iced::alignment::Vertical;
use iced::font::{Style as FontStyle, Weight as FontWeight};
use iced::mouse::{Cursor, ScrollDelta};
use iced::widget::canvas::{Frame, Path, Text};
use iced::widget::container;
use iced::{Color, Element, Font, Length, Point, Rectangle, Size, Theme};
use iced_core::clipboard::Kind as ClipboardKind;
use iced_core::keyboard::{Key, Modifiers};
use iced_core::mouse::{self, Click};
use iced_core::text::{Alignment, LineHeight, Shaping};
use iced_core::widget::operation::{self, Focusable};
use iced_graphics::core::widget::{tree, Tree};
use iced_graphics::core::Widget;
use iced_graphics::geometry::Stroke;

/// The background of a match of the search.
const MATCH_BACKGROUND: Color = Color::from_rgb(0.42, 0.33, 0.06);

pub struct TerminalView<'a> {
    term: &'a Terminal,
    /// False: the view only draws. Keys and the mouse do nothing in it.
    takes_input: bool,
}

impl<'a> TerminalView<'a> {
    pub fn show(term: &'a Terminal) -> Element<'a, Event> {
        Self::element(term, true)
    }

    /// Shows the terminal, but keys and the mouse do nothing in it. Use it
    /// while another part of the window owns the input, for example a menu.
    pub fn show_inert(term: &'a Terminal) -> Element<'a, Event> {
        Self::element(term, false)
    }

    fn element(term: &'a Terminal, takes_input: bool) -> Element<'a, Event> {
        container(Self { term, takes_input })
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| term.theme.container_style())
            .into()
    }

    pub fn focus<Message: 'static>(
        id: iced::widget::Id,
    ) -> iced::Task<Message> {
        iced::widget::operation::focus(id)
    }

    fn is_cursor_in_layout(
        &self,
        cursor: Cursor,
        layout: iced_graphics::core::Layout<'_>,
    ) -> bool {
        if let Some(cursor_position) = cursor.position() {
            let layout_position = layout.position();
            let layout_size = layout.bounds();
            let is_triggered = cursor_position.x >= layout_position.x
                && cursor_position.y >= layout_position.y
                && cursor_position.x < (layout_position.x + layout_size.width)
                && cursor_position.y < (layout_position.y + layout_size.height);

            return is_triggered;
        }

        false
    }

    fn is_cursor_hovered_hyperlink(&self, state: &TerminalViewState) -> bool {
        let content = self.term.backend.renderable_content();
        if let Some(hyperlink_range) = &content.hovered_hyperlink {
            return hyperlink_range.contains(&state.mouse_position_on_grid);
        }

        false
    }

    fn handle_resize(
        &mut self,
        state: &mut TerminalViewState,
        layout: iced_graphics::core::Layout<'_>,
        shell: &mut iced_graphics::core::Shell<'_, Event>,
    ) {
        let layout_size = layout.bounds().size();
        if state.size != layout_size {
            state.size = layout_size;
            let cmd = Command::Resize(
                Some(layout_size),
                Some(self.term.font.measure),
            );
            shell.publish(Event::BackendCall(self.term.id, cmd));
        }
    }

    fn handle_focus(
        &self,
        event: &iced_core::Event,
        state: &mut TerminalViewState,
        is_cursor_in_layout: bool,
    ) {
        use iced::Event::Mouse;
        use iced_core::mouse::{Button::Left, Event::ButtonPressed};

        if let Mouse(ButtonPressed(Left)) = event {
            state.focus = is_cursor_in_layout;
        }
    }

    fn handle_mouse_event(
        &self,
        state: &mut TerminalViewState,
        layout_position: Point,
        cursor_position: Point,
        event: &iced::mouse::Event,
    ) -> Vec<Command> {
        let mut commands = Vec::new();
        let terminal_content = self.term.backend.renderable_content();
        let terminal_mode = terminal_content.terminal_mode;

        match event {
            iced_core::mouse::Event::ButtonPressed(
                iced_core::mouse::Button::Left,
            ) => {
                if !state.is_focused() {
                    return Vec::default();
                }

                Self::handle_left_button_pressed(
                    state,
                    &terminal_mode,
                    cursor_position,
                    layout_position,
                    &mut commands,
                );
            },
            iced_core::mouse::Event::CursorMoved { position } => {
                if !state.is_focused() {
                    return Vec::default();
                }

                Self::handle_cursor_moved(
                    state,
                    self.term.backend.renderable_content(),
                    position,
                    layout_position,
                    &mut commands,
                );
            },
            iced_core::mouse::Event::ButtonReleased(
                iced_core::mouse::Button::Left,
            ) => {
                if !state.is_focused() {
                    return Vec::default();
                }

                Self::handle_button_released(
                    state,
                    &terminal_mode,
                    &self.term.bindings,
                    &mut commands,
                );
            },
            iced::mouse::Event::WheelScrolled { delta } => {
                // lkterm: the cell under the mouse now. The stored one is
                // only kept up to date for a view with the keys.
                let point = Backend::selection_point(
                    cursor_position.x - layout_position.x,
                    cursor_position.y - layout_position.y,
                    &terminal_content.terminal_size,
                    terminal_content.display_offset,
                );
                Self::handle_wheel_scrolled(
                    state,
                    *delta,
                    &self.term.font.measure,
                    &terminal_mode,
                    point,
                    &mut commands,
                );
            },
            _ => {},
        }

        commands
    }

    fn handle_left_button_pressed(
        state: &mut TerminalViewState,
        terminal_mode: &TermMode,
        cursor_position: Point,
        layout_position: Point,
        commands: &mut Vec<Command>,
    ) {
        // lkterm: with Shift, the mouse selects text of the terminal, also
        // when the program asked for the mouse.
        state.selects = state.keyboard_modifiers.shift()
            || !terminal_mode.intersects(TermMode::MOUSE_MODE);
        let cmd = if !state.selects {
            Command::MouseReport(
                MouseButton::LeftButton,
                state.keyboard_modifiers,
                state.mouse_position_on_grid,
                true,
            )
        } else {
            let current_click = Click::new(
                cursor_position,
                mouse::Button::Left,
                state.last_click,
            );
            let selection_type = match current_click.kind() {
                mouse::click::Kind::Single => SelectionType::Simple,
                mouse::click::Kind::Double => SelectionType::Semantic,
                mouse::click::Kind::Triple => SelectionType::Lines,
            };
            state.last_click = Some(current_click);
            Command::SelectStart(
                selection_type,
                (
                    cursor_position.x - layout_position.x,
                    cursor_position.y - layout_position.y,
                ),
            )
        };
        commands.push(cmd);
        state.is_dragged = true;
    }

    fn handle_cursor_moved(
        state: &mut TerminalViewState,
        terminal_content: &RenderableContent,
        position: &Point,
        layout_position: Point,
        commands: &mut Vec<Command>,
    ) {
        let cursor_x = position.x - layout_position.x;
        let cursor_y = position.y - layout_position.y;
        state.mouse_position_on_grid = Backend::selection_point(
            cursor_x,
            cursor_y,
            &terminal_content.terminal_size,
            terminal_content.display_offset,
        );

        // Handle command or selection update based on terminal mode and modifiers
        if state.is_dragged {
            let terminal_mode = terminal_content.terminal_mode;
            let cmd = if terminal_mode.intersects(TermMode::MOUSE_MOTION)
                && !state.selects
            {
                Command::MouseReport(
                    MouseButton::LeftMove,
                    state.keyboard_modifiers,
                    state.mouse_position_on_grid,
                    true,
                )
            } else {
                Command::SelectUpdate((cursor_x, cursor_y))
            };
            commands.push(cmd);
        }

        // Handle link hover if applicable
        if state.keyboard_modifiers == Modifiers::COMMAND {
            commands.push(Command::ProcessLink(
                LinkAction::Hover,
                state.mouse_position_on_grid,
            ));
        }
    }

    fn handle_button_released(
        state: &mut TerminalViewState,
        terminal_mode: &TermMode,
        bindings: &BindingsLayout, // Use the actual type of your bindings here
        commands: &mut Vec<Command>,
    ) {
        state.is_dragged = false;

        // lkterm: the program did not get the press of a selection.
        let selects = std::mem::take(&mut state.selects);
        if terminal_mode.intersects(TermMode::MOUSE_MODE) && !selects {
            commands.push(Command::MouseReport(
                MouseButton::LeftButton,
                state.keyboard_modifiers,
                state.mouse_position_on_grid,
                false,
            ));
        }

        if bindings.get_action(
            InputKind::Mouse(iced_core::mouse::Button::Left),
            state.keyboard_modifiers,
            *terminal_mode,
        ) == BindingAction::LinkOpen
        {
            commands.push(Command::ProcessLink(
                LinkAction::Open,
                state.mouse_position_on_grid,
            ));
        }
    }

    fn handle_wheel_scrolled(
        state: &mut TerminalViewState,
        delta: ScrollDelta,
        font_measure: &Size<f32>,
        terminal_mode: &TermMode,
        point: TerminalGridPoint,
        commands: &mut Vec<Command>,
    ) {
        let lines = match delta {
            ScrollDelta::Lines { y, .. } => {
                (y.signum() * y.abs().round()) as i32
            },
            ScrollDelta::Pixels { y, .. } => {
                state.scroll_pixels -= y;
                let line_height = font_measure.height; // Assume this method exists and gives the height of a line
                let lines = (state.scroll_pixels / line_height).trunc();
                state.scroll_pixels %= line_height;
                lines as i32
            },
        };
        if lines == 0 {
            return;
        }

        // lkterm: a program that asked for the mouse gets the wheel as
        // presses of the wheel buttons, one for each line. Upstream gave
        // it arrow keys in the alternate screen, as to a program without
        // the mouse: a program that moves its own text with the wheel got
        // "up" and "down" in the place where the user types.
        //
        // With Shift, the wheel moves the lines of the terminal itself.
        // The alternate screen has no such lines, so Shift changes nothing
        // there.
        let own_lines = state.keyboard_modifiers.shift()
            && !terminal_mode.contains(TermMode::ALT_SCREEN);
        if terminal_mode.intersects(TermMode::MOUSE_MODE) && !own_lines {
            let button = if lines > 0 {
                MouseButton::ScrollUp
            } else {
                MouseButton::ScrollDown
            };
            for _ in 0..lines.unsigned_abs() {
                commands.push(Command::MouseReport(
                    button.clone(),
                    state.keyboard_modifiers,
                    point,
                    true,
                ));
            }
        } else {
            commands.push(Command::Scroll(lines));
        }
    }

    fn handle_keyboard_event(
        &self,
        state: &mut TerminalViewState,
        clipboard: &mut dyn iced_graphics::core::Clipboard,
        event: &iced::keyboard::Event,
    ) -> Option<Command> {
        let mut binding_action = BindingAction::Ignore;
        let last_content = self.term.backend.renderable_content();
        match event {
            iced::keyboard::Event::ModifiersChanged(m) => {
                state.keyboard_modifiers = *m;
                let action = if state.keyboard_modifiers == Modifiers::COMMAND {
                    LinkAction::Hover
                } else {
                    LinkAction::Clear
                };
                return Some(Command::ProcessLink(
                    action,
                    state.mouse_position_on_grid,
                ));
            },
            iced::keyboard::Event::KeyPressed {
                key,
                modifiers,
                text,
                ..
            } => match &key {
                // Use the physical character key for bindings even when text is None (e.g., Ctrl/Cmd combos)
                Key::Character(k) => {
                    // Use the modifiers of this key press. The stored ones
                    // are stale when the view is new and the keys were
                    // already held, for example after a tab switch.
                    state.keyboard_modifiers = *modifiers;

                    let lower = k.to_ascii_lowercase();
                    binding_action = self.term.bindings.get_action(
                        InputKind::Char(lower),
                        *modifiers,
                        last_content.terminal_mode,
                    );

                    // Ctrl+Shift+<key> without a binding belongs to the
                    // application (tab shortcuts). Do not send it to the shell.
                    let is_app_shortcut =
                        modifiers.contains(Modifiers::CTRL | Modifiers::SHIFT);

                    // If no binding matched, only write printable text (when provided)
                    if binding_action == BindingAction::Ignore
                        && !is_app_shortcut
                    {
                        // With Alt held, a platform can give no text. The
                        // key itself is the text then.
                        let typed = match text {
                            Some(text) => Some(text.as_str()),
                            None if modifiers.alt() => Some(k.as_str()),
                            None => None,
                        };
                        if let Some(typed) = typed {
                            return Some(Command::Write(key_bytes(
                                typed, *modifiers,
                            )));
                        }
                    }
                },
                Key::Named(code) => {
                    binding_action = self.term.bindings.get_action(
                        InputKind::KeyCode(*code),
                        *modifiers,
                        last_content.terminal_mode,
                    );
                },
                _ => {},
            },
            _ => {},
        }

        match binding_action {
            BindingAction::Char(c) => {
                let mut buf = [0, 0, 0, 0];
                let str = c.encode_utf8(&mut buf);
                return Some(Command::Write(str.as_bytes().to_vec()));
            },
            BindingAction::Esc(seq) => {
                return Some(Command::Write(seq.as_bytes().to_vec()));
            },
            BindingAction::Paste => {
                if let Some(data) = clipboard.read(ClipboardKind::Standard) {
                    let bracketed = last_content
                        .terminal_mode
                        .contains(TermMode::BRACKETED_PASTE);
                    return Some(Command::Write(paste_bytes(&data, bracketed)));
                }
            },
            BindingAction::Copy => {
                // lkterm: without a selection the clipboard stays as it is.
                let selection = self.term.backend.selectable_content();
                if !selection.is_empty() {
                    clipboard.write(ClipboardKind::Standard, selection);
                }
            },
            _ => {},
        };

        None
    }
}

impl Widget<Event, Theme, iced::Renderer> for TerminalView<'_> {
    fn size(&self) -> Size<Length> {
        Size {
            width: Length::Fill,
            height: Length::Fill,
        }
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<TerminalViewState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(TerminalViewState::of(self.term.id))
    }

    /// The state belongs to one terminal. A parent widget can give this
    /// view the state of the view that was at the same place before, with
    /// another terminal in it. That state has the size and the focus of the
    /// other terminal, so start again.
    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<TerminalViewState>();
        if state.terminal != self.term.id {
            *state = TerminalViewState::of(self.term.id);
        }
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &iced_core::layout::Limits,
    ) -> iced_core::layout::Node {
        let size = limits.resolve(Length::Fill, Length::Fill, Size::ZERO);
        iced::advanced::layout::Node::new(size)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: iced_core::Layout<'_>,
        _renderer: &iced::Renderer,
        operation: &mut dyn operation::Operation,
    ) {
        let state = tree.state.downcast_mut::<TerminalViewState>();
        let wid = self.term.widget_id();
        operation.focusable(Some(wid), layout.bounds(), state);
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &Theme,
        _style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout,
        _cursor: Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<TerminalViewState>();
        let content = self.term.backend.renderable_content();
        let term_size = content.terminal_size;
        let cell_width = term_size.cell_width;
        let cell_height = term_size.cell_height;
        let font_size = self.term.font.size;
        let font_scale_factor = self.term.font.scale_factor;
        let layout_offset_x = layout.position().x;
        let layout_offset_y = layout.position().y;

        let geom = self.term.cache.draw(renderer, viewport.size(), |frame| {
            // Precompute constants used in the inner loop
            let display_offset = content.display_offset as f32;
            let cell_size = Size::new(cell_width, cell_height);
            let half_w = cell_width * 0.5;
            let half_h = cell_height * 0.5;
            let show_cursor =
                content.terminal_mode.contains(TermMode::SHOW_CURSOR);
            // We use the background pallete color as a default
            // because the widget global background color must be the same
            let default_bg = self
                .term
                .theme
                .get_color(ansi::Color::Named(NamedColor::Background));

            let fill_background = |frame: &mut Frame, run: BackgroundRun| {
                // Whole pixels: two runs side by side share one edge,
                // so no line of the default background shows between them.
                let left = (layout_offset_x
                    + run.start_col as f32 * cell_width)
                    .round();
                let right =
                    (layout_offset_x + run.end_col as f32 * cell_width).round();
                let top = layout_offset_y
                    + ((run.line as f32 + display_offset) * cell_height);
                frame.fill_rectangle(
                    Point::new(left, top),
                    Size::new(right - left, cell_height),
                    run.color,
                );
            };
            let fill_text_run = |frame: &mut Frame, run: TextRun| {
                frame.fill_text(Text {
                    content: run.content,
                    position: Point::new(run.x, run.center_y),
                    font: run.font,
                    size: iced_core::Pixels(font_size),
                    color: run.color,
                    align_x: Alignment::Left,
                    align_y: Vertical::Center,
                    shaping: Shaping::Advanced,
                    line_height: LineHeight::Relative(font_scale_factor),
                    ..Default::default()
                });
            };

            let mut last_line: Option<i32> = None;
            let mut bg_run: Option<BackgroundRun> = None;
            let mut text_run: Option<TextRun> = None;

            for indexed in &content.cells {
                // Compute per-cell geometry cheaply
                let line = indexed.point.line.0;
                let col = indexed.point.column.0;
                let flags = indexed.cell.flags;

                // Resolve position point for this cell
                let x = layout_offset_x + (col as f32 * cell_width);
                let y = layout_offset_y
                    + (((line as f32) + display_offset) * cell_height);
                let cell_center_y = y + half_h;

                // Resolve colors for this cell
                let mut fg = self.term.theme.get_color(indexed.cell.fg);
                let mut bg = self.term.theme.get_color(indexed.cell.bg);

                // Runs never continue on another line
                if last_line != Some(line) {
                    if let Some(run) = bg_run.take() {
                        fill_background(frame, run);
                    }
                    if let Some(run) = text_run.take() {
                        fill_text_run(frame, run);
                    }
                    last_line = Some(line);
                }

                // Handle dim, inverse, and selected text
                if flags.intersects(cell::Flags::DIM | cell::Flags::DIM_BOLD) {
                    fg.a *= 0.7;
                }
                if flags.contains(cell::Flags::INVERSE)
                    || content
                        .selectable_range
                        .is_some_and(|r| r.contains(indexed.point))
                {
                    std::mem::swap(&mut fg, &mut bg);
                }
                // lkterm: a match of the search. The selected one keeps the
                // colors of the selection.
                else if content
                    .matches
                    .iter()
                    .any(|found| found.contains(&indexed.point))
                {
                    bg = MATCH_BACKGROUND;
                }

                // Batch draw backgrounds: skip default background (container already paints it)
                if bg != default_bg {
                    match &mut bg_run {
                        // Same color and contiguous: extend current run
                        Some(run) if run.color == bg && run.end_col == col => {
                            run.end_col += 1;
                        },
                        // New colored run: draw the previous one, if any
                        _ => {
                            if let Some(run) = bg_run.take() {
                                fill_background(frame, run);
                            }
                            bg_run = Some(BackgroundRun {
                                color: bg,
                                line,
                                start_col: col,
                                end_col: col + 1,
                            });
                        },
                    }
                } else if let Some(run) = bg_run.take() {
                    // Background returns to default
                    fill_background(frame, run);
                }

                // Draw hovered hyperlink underline (rare; keep per-cell for correctness)
                if content.hovered_hyperlink.as_ref().is_some_and(|range| {
                    range.contains(&indexed.point)
                        && range.contains(&state.mouse_position_on_grid)
                }) || flags.contains(cell::Flags::UNDERLINE)
                {
                    let underline_height = y + cell_size.height;
                    let underline = Path::line(
                        Point::new(x, underline_height),
                        Point::new(x + cell_size.width, underline_height),
                    );
                    frame.stroke(
                        &underline,
                        Stroke::default()
                            .with_width(font_size * 0.15)
                            .with_color(fg),
                    );
                }

                // Handle cursor rendering
                let is_cursor_cell =
                    show_cursor && content.cursor_point == indexed.point;
                if is_cursor_cell {
                    let cursor_color =
                        self.term.theme.get_color(content.cursor.fg);
                    frame.fill_rectangle(
                        Point::new(x, y),
                        cell_size,
                        cursor_color,
                    );
                    // The block has the text color. Draw the character on
                    // it with the background color, or it is not visible.
                    fg = bg;
                }

                // Draw text
                let c = indexed.cell.c;
                let is_spacer = flags.intersects(
                    cell::Flags::WIDE_CHAR_SPACER
                        | cell::Flags::LEADING_WIDE_CHAR_SPACER,
                );
                if c == ' ' || c == '\t' || is_spacer {
                    // A blank ends the run: no ligature contains one
                    if let Some(run) = text_run.take() {
                        fill_text_run(frame, run);
                    }
                    continue;
                }

                // Resolve font style (bold/italic) from cell flags
                let mut font = self.term.font.font_type;
                if flags.intersects(cell::Flags::BOLD | cell::Flags::DIM_BOLD) {
                    font.weight = FontWeight::Bold;
                }
                if flags.contains(cell::Flags::ITALIC) {
                    font.style = FontStyle::Italic;
                }

                // Neighbor cells with the same style are drawn as one text.
                // The font can then shape them together (ligatures), and
                // the renderer gets one text for each word, not each cell.
                let joins_run = is_run_char(c) && !is_cursor_cell;
                if joins_run {
                    match &mut text_run {
                        Some(run) if run.accepts(col, fg, font) => {
                            run.push(c);
                            continue;
                        },
                        _ => {},
                    }
                }
                if let Some(run) = text_run.take() {
                    fill_text_run(frame, run);
                }

                if joins_run {
                    text_run = Some(TextRun::new(
                        c,
                        col,
                        Point::new(x, cell_center_y),
                        fg,
                        font,
                    ));
                } else {
                    // Other characters can come from a fallback font with
                    // another width. Each one is centered on its own cells.
                    let cell_center_x =
                        if flags.contains(cell::Flags::WIDE_CHAR) {
                            x + cell_width
                        } else {
                            x + half_w
                        };
                    frame.fill_text(Text {
                        content: c.to_string(),
                        position: Point::new(cell_center_x, cell_center_y),
                        font,
                        size: iced_core::Pixels(font_size),
                        color: fg,
                        align_x: Alignment::Center,
                        align_y: Vertical::Center,
                        shaping: Shaping::Advanced,
                        line_height: LineHeight::Relative(font_scale_factor),
                        ..Default::default()
                    });
                }
            }

            // Flush any remaining runs at the end
            if let Some(run) = bg_run.take() {
                fill_background(frame, run);
            }
            if let Some(run) = text_run.take() {
                fill_text_run(frame, run);
            }
        });

        use iced::advanced::graphics::geometry::Renderer as _;
        renderer.draw_geometry(geom);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced_core::Event,
        layout: iced_graphics::core::Layout<'_>,
        cursor: Cursor,
        _renderer: &iced::Renderer,
        clipboard: &mut dyn iced_graphics::core::Clipboard,
        shell: &mut iced_graphics::core::Shell<'_, Event>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<TerminalViewState>();
        self.handle_resize(state, layout, shell);

        if !self.takes_input {
            // The release of the button will not come here. Without this,
            // the selection follows the mouse again when input comes back.
            state.is_dragged = false;
            return;
        }

        let is_cursor_in_layout = self.is_cursor_in_layout(cursor, layout);
        self.handle_focus(event, state, is_cursor_in_layout);

        // The right button belongs to the application: it opens a menu.
        if let iced::Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Right,
        )) = event
        {
            if let Some(position) =
                cursor.position().filter(|_| is_cursor_in_layout)
            {
                shell.publish(Event::ContextMenu(self.term.id, position));
                shell.capture_event();
                return;
            }
        }

        let commands = match event {
            iced::Event::Mouse(mouse_event) if is_cursor_in_layout => self
                .handle_mouse_event(
                    state,
                    layout.position(),
                    cursor.position().unwrap(),
                    mouse_event,
                ),
            iced::Event::Keyboard(keyboard_event) => {
                if !state.is_focused() {
                    return;
                }

                self.handle_keyboard_event(state, clipboard, keyboard_event)
                    .into_iter()
                    .collect()
            },
            _ => Vec::new(),
        };

        if !commands.is_empty() {
            shell.capture_event();
        }

        for cmd in commands {
            shell.publish(Event::BackendCall(self.term.id, cmd));
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: iced_core::Layout<'_>,
        cursor: iced_core::mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> iced_core::mouse::Interaction {
        let state = tree.state.downcast_ref::<TerminalViewState>();
        let mut cursor_mode = iced_core::mouse::Interaction::Idle;
        let terminal_mode =
            self.term.backend.renderable_content().terminal_mode;
        if self.is_cursor_in_layout(cursor, layout)
            && !terminal_mode.contains(TermMode::SGR_MOUSE)
        {
            cursor_mode = iced_core::mouse::Interaction::Text;
        }

        if self.is_cursor_hovered_hyperlink(state) {
            cursor_mode = iced_core::mouse::Interaction::Pointer;
        }

        cursor_mode
    }
}

impl<'a> From<TerminalView<'a>> for Element<'a, Event, Theme, iced::Renderer> {
    fn from(widget: TerminalView<'a>) -> Self {
        Self::new(widget)
    }
}

#[derive(Debug, Clone)]
struct TerminalViewState {
    /// The terminal that this state is for.
    terminal: u64,
    focus: bool,
    is_dragged: bool,
    /// The drag selects text. Otherwise it is for the program.
    selects: bool,
    last_click: Option<mouse::Click>,
    scroll_pixels: f32,
    keyboard_modifiers: Modifiers,
    size: Size<f32>,
    mouse_position_on_grid: TerminalGridPoint,
}

impl TerminalViewState {
    fn new() -> Self {
        Self::of(0)
    }

    fn of(terminal: u64) -> Self {
        Self {
            terminal,
            focus: false,
            is_dragged: false,
            selects: false,
            last_click: None,
            scroll_pixels: 0.0,
            keyboard_modifiers: Modifiers::empty(),
            size: Size::from([0.0, 0.0]),
            mouse_position_on_grid: TerminalGridPoint::default(),
        }
    }
}

impl Default for TerminalViewState {
    fn default() -> Self {
        Self::new()
    }
}

impl operation::Focusable for TerminalViewState {
    fn is_focused(&self) -> bool {
        self.focus
    }

    fn focus(&mut self) {
        self.focus = true;
    }

    fn unfocus(&mut self) {
        self.focus = false;
    }
}

/// Cells of one line, side by side, with the same background color.
/// `end_col` is the first column after the run.
struct BackgroundRun {
    color: Color,
    line: i32,
    start_col: usize,
    end_col: usize,
}

/// Characters of one line, side by side, with the same color and font.
struct TextRun {
    content: String,
    /// Left edge of the first cell.
    x: f32,
    center_y: f32,
    color: Color,
    font: Font,
    /// The column that continues the run.
    next_col: usize,
}

impl TextRun {
    fn new(
        c: char,
        col: usize,
        position: Point,
        color: Color,
        font: Font,
    ) -> Self {
        Self {
            content: String::from(c),
            x: position.x,
            center_y: position.y,
            color,
            font,
            next_col: col + 1,
        }
    }

    fn accepts(&self, col: usize, color: Color, font: Font) -> bool {
        self.next_col == col && self.color == color && self.font == font
    }

    fn push(&mut self, c: char) {
        let previous = self.content.chars().next_back();
        if !is_word_pair(previous, c) {
            self.content.push(WORD_JOINER);
        }
        self.content.push(c);
        self.next_col += 1;
    }
}

/// U+2060 WORD JOINER.
///
/// The text shaper (cosmic-text) shapes each "word" on its own, and it starts
/// a new word at every position where a line can break: after `-`, `!`, `|`
/// and others. That splits `->` or `!=` in two words, so the font cannot join
/// them in a ligature. A joiner between the characters removes the break
/// position. It has no width, and the font lookups skip it.
/// The bytes for a character key without a binding.
///
/// Alt sends ESC before the character. Programs read that as Alt+key, for
/// example Alt+B in a shell. Ctrl+Alt is AltGr on Windows, which types a
/// character of its own, so it gets no ESC.
fn key_bytes(text: &str, modifiers: Modifiers) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len() + 1);
    if modifiers.alt() && !modifiers.control() {
        bytes.push(0x1b);
    }
    bytes.extend_from_slice(text.as_bytes());

    bytes
}

/// The bytes for a pasted text.
///
/// A program that asked for bracketed paste gets the text between two
/// markers, so it can tell a paste from typing. ESC is removed from the
/// text, so the text cannot end the paste itself. Other programs get the
/// text as typed keys, with Enter for each line break.
pub(crate) fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    if bracketed {
        let clean = text.replace(['\x1b', '\x03'], "");
        [b"\x1b[200~".as_slice(), clean.as_bytes(), b"\x1b[201~"].concat()
    } else {
        text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}

#[cfg(test)]
mod input_tests {
    use super::{key_bytes, paste_bytes, Modifiers};

    #[test]
    fn alt_sends_escape_before_the_character() {
        assert_eq!(key_bytes("v", Modifiers::empty()), b"v");
        assert_eq!(key_bytes("v", Modifiers::ALT), b"\x1bv");
        assert_eq!(key_bytes("V", Modifiers::ALT | Modifiers::SHIFT), b"\x1bV");
        assert_eq!(key_bytes("é", Modifiers::ALT), "\x1bé".as_bytes());
    }

    #[test]
    fn altgr_types_its_character_without_escape() {
        assert_eq!(key_bytes("/", Modifiers::CTRL | Modifiers::ALT), b"/");
    }

    #[test]
    fn bracketed_paste_wraps_the_text_and_keeps_line_breaks() {
        assert_eq!(
            paste_bytes("one\ntwo", true),
            b"\x1b[200~one\ntwo\x1b[201~"
        );
        assert_eq!(paste_bytes("", true), b"\x1b[200~\x1b[201~");
    }

    #[test]
    fn bracketed_paste_cannot_be_ended_by_the_text() {
        assert_eq!(
            paste_bytes("a\x1b[201~rm -rf\x03", true),
            b"\x1b[200~a[201~rm -rf\x1b[201~"
        );
    }

    #[test]
    fn plain_paste_presses_enter_for_each_line_break() {
        assert_eq!(paste_bytes("one\r\ntwo\nthree", false), b"one\rtwo\rthree");
    }
}

const WORD_JOINER: char = '\u{2060}';

/// Letters and digits never have a break position between them.
fn is_word_pair(previous: Option<char>, c: char) -> bool {
    previous.is_some_and(|p| p.is_ascii_alphanumeric())
        && c.is_ascii_alphanumeric()
}

/// Printable ASCII always comes from the terminal font, where every glyph
/// has the cell width. So a run of these characters stays on the grid.
fn is_run_char(c: char) -> bool {
    c.is_ascii_graphic()
}

#[cfg(test)]
mod tests {
    use super::*;

    mod text_run_tests {
        use super::*;

        fn run_of(text: &str) -> TextRun {
            let mut chars = text.chars();
            let mut run = TextRun::new(
                chars.next().unwrap(),
                0,
                Point::ORIGIN,
                Color::WHITE,
                Font::MONOSPACE,
            );
            for c in chars {
                run.push(c);
            }
            run
        }

        #[test]
        fn joins_symbols_so_the_shaper_keeps_them_in_one_word() {
            assert_eq!(run_of("->").content, "-\u{2060}>");
            assert_eq!(run_of("!==").content, "!\u{2060}=\u{2060}=");
        }

        #[test]
        fn adds_no_joiner_inside_letters_and_digits() {
            assert_eq!(run_of("abc123").content, "abc123");
            assert_eq!(run_of("x->y").content, "x\u{2060}-\u{2060}>\u{2060}y");
        }

        #[test]
        fn continues_only_on_the_next_column_with_the_same_style() {
            let run = run_of("ab");
            assert!(run.accepts(2, Color::WHITE, Font::MONOSPACE));
            assert!(!run.accepts(3, Color::WHITE, Font::MONOSPACE));
            assert!(!run.accepts(2, Color::BLACK, Font::MONOSPACE));
        }
    }

    mod handle_left_button_pressed_tests {
        use super::*;
        use alacritty_terminal::index::{Column, Line};

        #[test]
        fn handles_mouse_mode_with_left_click() {
            let mut state = TerminalViewState::new();
            let terminal_mode = TermMode::MOUSE_MODE;
            let layout_position = Point { x: 5.0, y: 5.0 };
            let cursor_position = Point { x: 100.0, y: 150.0 };
            let mut commands = Vec::new();
            let _modifiers = Modifiers::empty();

            TerminalView::handle_left_button_pressed(
                &mut state,
                &terminal_mode,
                cursor_position,
                layout_position,
                &mut commands,
            );

            assert_eq!(commands.len(), 1);
            assert!(matches!(
                commands[0],
                Command::MouseReport(
                    MouseButton::LeftButton,
                    _modifiers,
                    TerminalGridPoint {
                        line: Line(0),
                        column: Column(0),
                    },
                    true,
                )
            ));
            assert!(state.is_dragged);
        }

        #[test]
        fn starts_simple_selection_with_left_click() {
            let terminal_mode = TermMode::SGR_MOUSE;
            let cursor_position = Point { x: 200.0, y: 150.0 };
            let layout_position = Point { x: 50.0, y: 50.0 };

            let cases = vec![
                SelectionType::Simple,
                SelectionType::Semantic,
                SelectionType::Lines,
            ];

            for _selection_type in cases {
                let mut state = TerminalViewState::new();
                state.keyboard_modifiers = Modifiers::SHIFT;
                let mut commands = Vec::new();

                TerminalView::handle_left_button_pressed(
                    &mut state,
                    &terminal_mode,
                    cursor_position,
                    layout_position,
                    &mut commands,
                );

                assert_eq!(commands.len(), 1);
                assert!(matches!(
                    commands[0],
                    Command::SelectStart(_selection_type, (150.0, 100.0))
                ),);
                assert!(state.is_dragged);
            }
        }
    }

    mod handle_cursor_moved_tests {
        use alacritty_terminal::index::{Column, Line};

        use super::*;

        #[test]
        fn updates_mouse_position_on_grid() {
            let mut state = TerminalViewState::new();
            let terminal_content = RenderableContent::default();
            let mut commands = Vec::new();
            let cases = vec![
                (
                    Point { x: 0.0, y: 0.0 },
                    Point { x: 1.0, y: 1.0 },
                    TerminalGridPoint {
                        line: Line(1),
                        column: Column(1),
                    },
                ),
                (
                    Point { x: 0.0, y: 0.0 },
                    Point { x: 2.0, y: 2.0 },
                    TerminalGridPoint {
                        line: Line(2),
                        column: Column(2),
                    },
                ),
                (
                    Point { x: 0.0, y: 0.0 },
                    Point { x: 30.0, y: 2.0 },
                    TerminalGridPoint {
                        line: Line(2),
                        column: Column(30),
                    },
                ),
                (
                    Point { x: 10.0, y: 0.0 },
                    Point { x: 30.0, y: 2.0 },
                    TerminalGridPoint {
                        line: Line(2),
                        column: Column(20),
                    },
                ),
                (
                    Point { x: 10.0, y: 10.0 },
                    Point { x: 30.0, y: 2.0 },
                    TerminalGridPoint {
                        line: Line(0),
                        column: Column(20),
                    },
                ),
            ];

            for (layout_position, cursor_position, expected) in cases {
                TerminalView::handle_cursor_moved(
                    &mut state,
                    &terminal_content,
                    &cursor_position,
                    layout_position,
                    &mut commands,
                );

                assert_eq!(state.mouse_position_on_grid, expected);
            }
        }

        #[test]
        fn generates_drag_update_command_when_dragged() {
            let mut state = TerminalViewState::new();
            state.is_dragged = true; // Simulate an ongoing drag operation
            let terminal_content = RenderableContent::default();
            let layout_position = Point { x: 5.0, y: 5.0 };
            let cursor_position = Point { x: 100.0, y: 150.0 };
            let mut commands = Vec::new();

            TerminalView::handle_cursor_moved(
                &mut state,
                &terminal_content,
                &cursor_position,
                layout_position,
                &mut commands,
            );

            assert_eq!(commands.len(), 1);
            assert!(matches!(
                commands[0],
                Command::SelectUpdate((95.0, 145.0))
            ));
        }

        #[test]
        fn generates_drag_update_command_when_dragged_in_mouse_motion_mode() {
            let mut state = TerminalViewState::new();
            state.is_dragged = true; // Simulate an ongoing drag operation
            let mut terminal_content = RenderableContent::default();
            terminal_content.terminal_mode = TermMode::MOUSE_MOTION;
            let layout_position = Point { x: 5.0, y: 5.0 };
            let cursor_position = Point { x: 100.0, y: 150.0 };
            let mut commands = Vec::new();
            let _modifiers = Modifiers::empty();

            TerminalView::handle_cursor_moved(
                &mut state,
                &terminal_content,
                &cursor_position,
                layout_position,
                &mut commands,
            );

            assert_eq!(commands.len(), 1);
            assert!(matches!(
                commands[0],
                Command::MouseReport(
                    MouseButton::LeftMove,
                    _modifiers,
                    TerminalGridPoint {
                        line: Line(49),
                        column: Column(79),
                    },
                    true,
                )
            ));
        }

        #[test]
        fn generates_drag_update_command_when_dragged_in_srg_mode_with_key_mods(
        ) {
            let mut state = TerminalViewState::new();
            state.keyboard_modifiers = Modifiers::SHIFT;
            state.is_dragged = true; // Simulate an ongoing drag operation
            let mut terminal_content = RenderableContent::default();
            terminal_content.terminal_mode = TermMode::SGR_MOUSE;
            let layout_position = Point { x: 5.0, y: 5.0 };
            let cursor_position = Point { x: 100.0, y: 150.0 };
            let mut commands = Vec::new();

            TerminalView::handle_cursor_moved(
                &mut state,
                &terminal_content,
                &cursor_position,
                layout_position,
                &mut commands,
            );

            assert_eq!(commands.len(), 1);
            assert!(matches!(
                commands[0],
                Command::SelectUpdate((95.0, 145.0))
            ));
        }

        #[test]
        fn generates_drag_update_and_link_open() {
            let mut state = TerminalViewState::new();
            state.keyboard_modifiers = Modifiers::COMMAND;
            state.is_dragged = true; // Simulate an ongoing drag operation
            let mut terminal_content = RenderableContent::default();
            terminal_content.terminal_mode = TermMode::SGR_MOUSE;
            let layout_position = Point { x: 5.0, y: 5.0 };
            let cursor_position = Point { x: 100.0, y: 150.0 };
            let mut commands = Vec::new();

            TerminalView::handle_cursor_moved(
                &mut state,
                &terminal_content,
                &cursor_position,
                layout_position,
                &mut commands,
            );

            assert_eq!(commands.len(), 2);
            assert!(matches!(
                commands[0],
                Command::SelectUpdate((95.0, 145.0))
            ));
            assert!(matches!(
                commands[1],
                Command::ProcessLink(
                    LinkAction::Hover,
                    TerminalGridPoint {
                        line: Line(49),
                        column: Column(79),
                    },
                )
            ));
        }
    }

    mod handle_button_released_tests {
        use super::*;
        use alacritty_terminal::index::{Column, Line};

        #[test]
        fn shift_selects_text_of_a_program_with_the_mouse() {
            let mut state = TerminalViewState::new();
            state.keyboard_modifiers = Modifiers::SHIFT;
            let mode = TermMode::MOUSE_MODE;
            let content = RenderableContent {
                terminal_mode: mode,
                ..RenderableContent::default()
            };
            let mut commands = Vec::new();

            TerminalView::handle_left_button_pressed(
                &mut state,
                &mode,
                Point::new(1.0, 1.0),
                Point::ORIGIN,
                &mut commands,
            );
            TerminalView::handle_cursor_moved(
                &mut state,
                &content,
                &Point::new(20.0, 1.0),
                Point::ORIGIN,
                &mut commands,
            );
            TerminalView::handle_button_released(
                &mut state,
                &mode,
                &BindingsLayout::default(),
                &mut commands,
            );

            assert!(matches!(
                commands.as_slice(),
                [Command::SelectStart(..), Command::SelectUpdate(..)]
            ));
        }

        #[test]
        fn mouse_mode_activated() {
            let mut state = TerminalViewState::new();
            let terminal_mode = TermMode::MOUSE_MODE;
            let bindings = BindingsLayout::new();
            let mut commands = Vec::new();
            let _modifiers = Modifiers::empty();

            TerminalView::handle_button_released(
                &mut state,
                &terminal_mode,
                &bindings,
                &mut commands,
            );

            assert_eq!(commands.len(), 1);
            assert!(matches!(
                commands[0],
                Command::MouseReport(
                    MouseButton::LeftButton,
                    _modifiers,
                    TerminalGridPoint {
                        line: Line(0),
                        column: Column(0)
                    },
                    false
                )
            ));
        }

        #[test]
        fn link_open_on_button_release() {
            let mut state = TerminalViewState::new();
            state.keyboard_modifiers = Modifiers::COMMAND;
            let terminal_mode = TermMode::MOUSE_MODE;
            let bindings = BindingsLayout::new();
            let mut commands = Vec::new();
            let _modifiers = Modifiers::empty();

            TerminalView::handle_button_released(
                &mut state,
                &terminal_mode,
                &bindings,
                &mut commands,
            );

            assert_eq!(commands.len(), 2);
            assert!(matches!(
                commands[0],
                Command::MouseReport(
                    MouseButton::LeftButton,
                    _modifiers,
                    TerminalGridPoint {
                        line: Line(0),
                        column: Column(0)
                    },
                    false
                )
            ));
            assert!(matches!(
                commands[1],
                Command::ProcessLink(
                    LinkAction::Open,
                    TerminalGridPoint {
                        line: Line(0),
                        column: Column(0)
                    }
                ),
            ));
        }

        #[test]
        fn link_open_on_button_release_in_non_mouse_mode() {
            let mut state = TerminalViewState::new();
            state.keyboard_modifiers = Modifiers::COMMAND;
            state.mouse_position_on_grid = TerminalGridPoint {
                line: Line(4),
                column: Column(10),
            };
            let terminal_mode = TermMode::empty(); // Assume SGR_MOUSE mode doesn't affect link opening
            let bindings = BindingsLayout::new();
            let mut commands = Vec::new();

            TerminalView::handle_button_released(
                &mut state,
                &terminal_mode,
                &bindings,
                &mut commands,
            );

            assert_eq!(commands.len(), 1);
            assert!(matches!(
                commands[0],
                Command::ProcessLink(
                    LinkAction::Open,
                    TerminalGridPoint {
                        line: Line(4),
                        column: Column(10)
                    }
                ),
            ));
        }
    }

    mod handle_wheel_scrolled_tests {
        use super::*;
        use crate::font::TermFont;
        use crate::settings::FontSettings;
        use alacritty_terminal::index::{Column, Line};

        #[test]
        fn scroll_with_lines_downward() {
            let mut state = TerminalViewState::new();
            let font = TermFont::new(FontSettings::default());
            let mut commands = Vec::new();

            TerminalView::handle_wheel_scrolled(
                &mut state,
                ScrollDelta::Lines { y: 3.0, x: 0.0 }, // Scroll down 3 lines
                &font.measure,
                &TermMode::empty(),
                TerminalGridPoint::default(),
                &mut commands,
            );

            assert_eq!(commands.len(), 1);
            assert!(matches!(commands[0], Command::Scroll(3)));
        }

        #[test]
        fn scroll_with_lines_upward() {
            let mut state = TerminalViewState::new();
            let font = TermFont::new(FontSettings::default());
            let mut commands = Vec::new();

            TerminalView::handle_wheel_scrolled(
                &mut state,
                ScrollDelta::Lines { y: -2.0, x: 0.0 },
                &font.measure,
                &TermMode::empty(),
                TerminalGridPoint::default(),
                &mut commands,
            );

            assert_eq!(commands.len(), 1);
            assert!(matches!(commands[0], Command::Scroll(-2)));
        }

        #[test]
        fn scroll_with_pixels_accumulating_downward() {
            let mut state = TerminalViewState::new();
            let font = TermFont::new(FontSettings::default());
            let mut commands = Vec::new();

            TerminalView::handle_wheel_scrolled(
                &mut state,
                ScrollDelta::Pixels { y: 45.0, x: 0.0 },
                &font.measure,
                &TermMode::empty(),
                TerminalGridPoint::default(),
                &mut commands,
            );

            assert_eq!(commands.len(), 1);
            assert!(matches!(commands[0], Command::Scroll(-2)));
            assert_eq!(state.scroll_pixels, -8.600002);
        }

        #[test]
        fn scroll_with_pixels_accumulating_upward() {
            let mut state = TerminalViewState::new();
            let font = TermFont::new(FontSettings::default());
            let mut commands = Vec::new();

            TerminalView::handle_wheel_scrolled(
                &mut state,
                ScrollDelta::Pixels { y: -60.0, x: 0.0 },
                &font.measure,
                &TermMode::empty(),
                TerminalGridPoint::default(),
                &mut commands,
            );

            assert_eq!(commands.len(), 1);
            assert!(matches!(commands[0], Command::Scroll(3)));
            assert_eq!(state.scroll_pixels, 5.4000034);
        }

        /// The commands for a turn of the wheel by `lines`, in a terminal
        /// with these modes.
        fn turn(
            lines: f32,
            mode: TermMode,
            modifiers: Modifiers,
        ) -> Vec<Command> {
            let mut state = TerminalViewState::new();
            state.keyboard_modifiers = modifiers;
            let font = TermFont::new(FontSettings::default());
            let mut commands = Vec::new();

            TerminalView::handle_wheel_scrolled(
                &mut state,
                ScrollDelta::Lines { y: lines, x: 0.0 },
                &font.measure,
                &mode,
                TerminalGridPoint::new(Line(4), Column(7)),
                &mut commands,
            );

            commands
        }

        #[test]
        fn a_program_with_the_mouse_gets_the_wheel() {
            let mode = TermMode::ALT_SCREEN
                | TermMode::ALTERNATE_SCROLL
                | TermMode::MOUSE_REPORT_CLICK
                | TermMode::SGR_MOUSE;

            // One press of a wheel button for each line, at the cell under
            // the mouse.
            let up = turn(2.0, mode, Modifiers::empty());
            assert_eq!(up.len(), 2);
            for command in &up {
                assert!(matches!(
                    command,
                    Command::MouseReport(MouseButton::ScrollUp, _, point, true)
                        if *point == TerminalGridPoint::new(Line(4), Column(7))
                ));
            }

            let down = turn(-1.0, mode, Modifiers::empty());
            assert_eq!(down.len(), 1);
            assert!(matches!(
                down[0],
                Command::MouseReport(MouseButton::ScrollDown, _, _, true)
            ));

            // The other two kinds of mouse reports count too.
            for kind in [TermMode::MOUSE_DRAG, TermMode::MOUSE_MOTION] {
                let commands = turn(1.0, kind, Modifiers::empty());
                assert!(matches!(
                    commands[0],
                    Command::MouseReport(MouseButton::ScrollUp, _, _, true)
                ));
            }
        }

        #[test]
        fn a_program_without_the_mouse_gets_no_wheel_button() {
            // The terminal moves its own lines, or sends arrow keys in the
            // alternate screen: the backend decides.
            for mode in [
                TermMode::empty(),
                TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL,
            ] {
                let commands = turn(3.0, mode, Modifiers::empty());
                assert_eq!(commands.len(), 1);
                assert!(matches!(commands[0], Command::Scroll(3)));
            }

            // A turn too small for one line does nothing.
            assert!(turn(0.2, TermMode::empty(), Modifiers::empty()).is_empty());
        }

        #[test]
        fn shift_keeps_the_wheel_for_the_lines_of_the_terminal() {
            let mouse = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;

            let commands = turn(2.0, mouse, Modifiers::SHIFT);
            assert_eq!(commands.len(), 1);
            assert!(matches!(commands[0], Command::Scroll(2)));

            // The alternate screen has no lines of its own to show.
            let commands =
                turn(2.0, mouse | TermMode::ALT_SCREEN, Modifiers::SHIFT);
            assert_eq!(commands.len(), 2);
            assert!(matches!(
                commands[0],
                Command::MouseReport(MouseButton::ScrollUp, _, _, true)
            ));
        }
    }
}
