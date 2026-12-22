//! A window without a screen, and what a user does with it.

use super::*;

/// The size of the window at the start of a test.
pub(super) const WINDOW: Size = Size::new(1000.0, 600.0);

/// A window that is still has nothing more to say after this many frames.
pub(super) const FRAMES: usize = 20;

/// The space above and below the title in a line of the tree.
pub(super) const LINE_PADDING: f32 = 5.0;

/// Who gets a key that the user presses.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Keys {
    /// The terminal of this tab.
    Terminal(NodeId),
    /// The field for the title of a tab.
    Field,
}

/// A window with tabs that run `sh`. The tabs have a title each, and the
/// tests find a tab by it.
pub(super) struct Window {
    pub(super) app: App,
    pub(super) size: Size,
    pub(super) renderer: iced::Renderer,
    /// What the widgets keep between two steps.
    pub(super) cache: Option<Cache>,
    pub(super) cursor: mouse::Cursor,
    /// The last size that the terminal of each tab reported.
    pub(super) sizes: HashMap<NodeId, Size>,
}

impl Window {
    /// A window with these tabs at the top level. The first one is on
    /// screen.
    pub(super) fn with_tabs(titles: &[&str]) -> Self {
        // The software renderer needs no graphics card.
        let renderer = block_on(<iced::Renderer as Headless>::new(
            Font::DEFAULT,
            Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("a renderer without a screen");

        let mut window = Self {
            app: App {
                tree: Tree::default(),
                tabs: HashMap::new(),
                active: None,
                layout: None,
                profiles: vec![Profile::native("sh", "/bin/sh")],
                prefs: Prefs::default(),
                sidebar_drag: None,
                menu: None,
                settings: Settings::new(None),
                splits: Splits::default(),
                rename: None,
                moving: None,
                drag: None,
                workspace: None,
                naming: None,
                store: None,
                workspace_names: Vec::new(),
                accounts: std::collections::BTreeMap::new(),
                focused: true,
                notified: std::collections::BTreeSet::new(),
                search: None,
                palette: None,
                closed: Vec::new(),
            },
            size: WINDOW,
            renderer,
            cache: None,
            cursor: mouse::Cursor::Unavailable,
            sizes: HashMap::new(),
        };
        for title in titles {
            window.open(None, title);
        }
        if let Some(&(first, _)) = window.app.tree.flatten().first() {
            window.give(Message::Select(first));
        }
        window.settle();

        window
    }

    /// Opens a tab below `parent`, in the background.
    pub(super) fn open(&mut self, parent: Option<NodeId>, title: &str) -> NodeId {
        let launch = Launch::command(&["/bin/sh".to_string()], None).unwrap();

        self.app
            .open(parent, 0, launch, Some(title.to_string()), false)
            .unwrap()
    }

    /// Makes the widgets of the window from the state of the application,
    /// with what they kept from the step before, and lets `act` use them.
    pub(super) fn ui<T>(
        &mut self,
        act: impl FnOnce(
            &mut UserInterface<'_, Message, Theme, iced::Renderer>,
            &mut iced::Renderer,
        ) -> T,
    ) -> T {
        let cache = self.cache.take().unwrap_or_default();
        let mut ui = UserInterface::build(self.app.view(), self.size, cache, &mut self.renderer);
        let result = act(&mut ui, &mut self.renderer);
        self.cache = Some(ui.into_cache());

        result
    }

    /// Gives events to the widgets. Returns what they ask of the
    /// application.
    pub(super) fn send(&mut self, events: Vec<Event>) -> Vec<Message> {
        let cursor = self.cursor;
        let mut messages = Vec::new();
        self.ui(|ui, renderer| {
            let _ = ui.update(
                &events,
                cursor,
                renderer,
                &mut clipboard::Null,
                &mut messages,
            );
        });

        messages
    }

    /// Gives a message to the application and runs the task that comes
    /// back.
    pub(super) fn give(&mut self, message: Message) {
        if let Message::Terminal(iced_term::Event::BackendCall(id, command)) = &message
            && let iced_term::BackendCommand::Resize(Some(size), _) = command
        {
            self.sizes.insert(*id, *size);
        }
        let task = self.app.update(message);
        self.run(task);
    }

    /// Runs a task of the application: what it asks of the widgets and the
    /// messages that it makes. A task that waits for something else stops
    /// there.
    pub(super) fn run(&mut self, task: Task<Message>) {
        let Some(mut actions) = into_stream(task) else {
            return;
        };
        let waker = noop_waker();
        let mut context = Context::from_waker(&waker);

        while let Poll::Ready(Some(action)) = actions.poll_next_unpin(&mut context) {
            match action {
                Action::Widget(operation) => self.operate(operation),
                Action::Output(message) => self.give(message),
                _ => {}
            }
        }
    }

    pub(super) fn operate(&mut self, operation: Box<dyn Operation>) {
        let mut next = Some(operation);
        while let Some(mut operation) = next.take() {
            self.ui(|ui, renderer| ui.operate(renderer, operation.as_mut()));
            if let Outcome::Chain(chained) = operation.finish() {
                next = Some(chained);
            }
        }
    }

    /// Draws frames until the window has nothing more to say. A window
    /// that never gets there has two parts that answer each other without
    /// an end.
    pub(super) fn settle(&mut self) {
        for _ in 0..FRAMES {
            let frame = Event::Window(window::Event::RedrawRequested(Instant::now()));
            let messages = self.send(vec![frame]);
            if messages.is_empty() {
                return;
            }
            for message in messages {
                self.give(message);
            }
        }

        panic!("the window is not still after {FRAMES} frames");
    }

    /// What the user does in one step: the events, then what follows.
    pub(super) fn step(&mut self, events: Vec<Event>) {
        for message in self.send(events) {
            self.give(message);
        }
        self.settle();
    }

    /// Does what a message asks, as a shortcut or the `lk` command does.
    pub(super) fn ask(&mut self, message: Message) {
        self.give(message);
        self.settle();
    }

    /// Moves the mouse to a point of the window.
    pub(super) fn point_at(&mut self, point: Point) {
        self.cursor = mouse::Cursor::Available(point);
        self.step(vec![Event::Mouse(mouse::Event::CursorMoved {
            position: point,
        })]);
    }

    /// Presses a button of the mouse at a point of the window, and lets it
    /// go.
    pub(super) fn press_at(&mut self, point: Point, button: mouse::Button) {
        self.point_at(point);
        self.step(vec![Event::Mouse(mouse::Event::ButtonPressed(button))]);
        self.step(vec![Event::Mouse(mouse::Event::ButtonReleased(button))]);
    }

    /// Presses the left button on a text of the window.
    pub(super) fn click(&mut self, text: &str) {
        let point = self.place_of(text);
        self.press_at(point, mouse::Button::Left);
    }

    /// Presses the right button on a text of the window.
    pub(super) fn right_click(&mut self, text: &str) {
        let point = self.place_of(text);
        self.press_at(point, mouse::Button::Right);
    }

    /// A point of the line of a tab in the tree. `part` goes from 0 at the
    /// top of the line to 1 at its bottom.
    pub(super) fn in_line(&mut self, title: &str, part: f32) -> Point {
        let text = self
            .find(title)
            .unwrap_or_else(|| panic!("'{title}' is not on screen"))
            .bounds();
        let top = text.y - LINE_PADDING;
        let height = text.height + 2.0 * LINE_PADDING;

        Point::new(text.center_x(), top + height * part)
    }

    /// Presses on the line of a tab and moves the mouse until a drag
    /// starts.
    pub(super) fn grab(&mut self, title: &str) {
        let start = self.place_of(title);
        self.point_at(start);
        self.step(vec![Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))]);
        self.point_at(Point::new(start.x, start.y + 4.0));
        self.point_at(Point::new(start.x, start.y + 10.0));
    }

    /// Lets the left button go.
    pub(super) fn let_go(&mut self) {
        self.step(vec![Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        ))]);
    }

    /// Drags the line of a tab to a part of the line of another tab, and
    /// lets go there.
    pub(super) fn drag(&mut self, title: &str, onto: &str, part: f32) {
        self.grab(title);
        let place = self.in_line(onto, part);
        self.point_at(place);
        self.let_go();
    }

    /// A point of the tree below its last line.
    pub(super) fn below_the_tabs(&self) -> Point {
        Point::new(self.app.prefs.sidebar_width / 2.0, self.size.height * 0.6)
    }

    /// Where the dragged tab goes when the user lets go now.
    pub(super) fn drop_place(&self) -> Option<Landing> {
        self.app.landing()
    }

    /// The place of a tab on screen, in the window.
    pub(super) fn pane_of(&self, id: NodeId) -> Rectangle {
        let left = self.app.prefs.sidebar_width + sidebar::EDGE;
        let area = Size::new(self.size.width - left, self.size.height);
        let group = self
            .app
            .active
            .and_then(|active| self.app.splits.group_of(active));
        let place = match group {
            Some(group) => group
                .places(PANE_GAP, PANE_MIN, area)
                .into_iter()
                .find(|&(tab, _)| tab == id)
                .map(|(_, place)| place)
                .unwrap_or_else(|| panic!("tab {id} is not on screen")),
            None => Rectangle::with_size(area),
        };

        place + iced::Vector::new(left, 0.0)
    }

    /// A point of the place of a tab on screen. `across` and `down` go
    /// from 0 to 1 in it.
    pub(super) fn in_pane(&self, id: NodeId, across: f32, down: f32) -> Point {
        let pane = self.pane_of(id);

        Point::new(pane.x + pane.width * across, pane.y + pane.height * down)
    }

    /// Drags the line of a tab to a point of the place of a tab on screen,
    /// and lets go there.
    pub(super) fn drag_to_screen(&mut self, title: &str, onto: NodeId, across: f32, down: f32) {
        self.grab(title);
        self.point_at(self.in_pane(onto, across, down));
        self.let_go();
    }

    /// Presses a key and lets it go.
    pub(super) fn tap(&mut self, key: Named) {
        self.step(simulator::tap_key(key, None).collect());
    }

    pub(super) fn find<S>(&mut self, selector: S) -> Option<S::Output>
    where
        S: Selector + Send,
        S::Output: Clone + Send,
    {
        let mut search = selector.find();
        self.ui(|ui, renderer| ui.operate(renderer, &mut operation::black_box(&mut search)));

        match search.finish() {
            Outcome::Some(found) => found,
            _ => None,
        }
    }

    /// The middle of a text of the window.
    pub(super) fn place_of(&mut self, text: &str) -> Point {
        let found = self
            .find(text)
            .unwrap_or_else(|| panic!("'{text}' is not on screen"));

        found.bounds().center()
    }

    pub(super) fn shows(&mut self, text: &str) -> bool {
        self.find(text).is_some()
    }

    /// A point of the terminal area. `x` and `y` go from 0 to 1 in it.
    pub(super) fn in_terminal(&self, x: f32, y: f32) -> Point {
        let left = self.app.prefs.sidebar_width + sidebar::EDGE;

        Point::new(left + (self.size.width - left) * x, self.size.height * y)
    }

    /// True when the widget with this name has the keys.
    pub(super) fn has_focus(&mut self, target: iced::widget::Id) -> bool {
        let mut search = operation::focusable::is_focused(target);
        self.ui(|ui, renderer| ui.operate(renderer, &mut operation::black_box(&mut search)));

        matches!(search.finish(), Outcome::Some(true))
    }

    /// Tells who gets a key. For the terminals it types a letter, which
    /// does not get to a program. A letter changes what the field for a
    /// title keeps, so the field tells if it has the keys.
    pub(super) fn keys(&mut self) -> Vec<Keys> {
        if self.has_focus(sidebar::rename_field()) {
            return vec![Keys::Field];
        }

        let mut keys: Vec<Keys> = self
            .send(simulator::typewrite("x").collect())
            .into_iter()
            .filter_map(|message| match message {
                Message::Terminal(iced_term::Event::BackendCall(
                    id,
                    iced_term::BackendCommand::Write(_),
                )) => Some(Keys::Terminal(id)),
                _ => None,
            })
            .collect();
        keys.sort();
        keys.dedup();

        keys
    }

    /// True when the terminal of each of these tabs reported this size.
    /// Two panes that share a line can differ by one point.
    pub(super) fn have_size(&self, tabs: &[NodeId], size: Size) -> bool {
        tabs.iter().all(|id| {
            let reported = self.sizes[id];

            (reported.width - size.width).abs() <= 1.0
                && (reported.height - size.height).abs() <= 1.0
        })
    }

    /// The tabs in the order of the tree, each with its depth.
    pub(super) fn tree(&self) -> Vec<(NodeId, usize)> {
        self.app.tree.flatten()
    }

    pub(super) fn title(&self, id: NodeId) -> &str {
        self.app.tabs[&id].title()
    }

    /// The tabs on screen, in the order of their panes.
    pub(super) fn on_screen(&self) -> Vec<NodeId> {
        self.app
            .active
            .map(|id| self.app.splits.shown_with(id))
            .unwrap_or_default()
    }

    /// Saves a picture of the window, when the user asked for pictures.
    /// The picture has new widgets: it does not show who has the keys. It
    /// shows what is under the mouse.
    pub(super) fn picture(&self, name: &str) {
        let Some(directory) = std::env::var_os("LKTERM_SHOTS") else {
            return;
        };
        let path = std::path::Path::new(&directory).join(name);
        let _ = std::fs::remove_file(path.with_extension("png"));

        let mut ui = Simulator::with_size(Default::default(), self.size, self.app.view());
        if let Some(mouse) = self.cursor.position() {
            ui.point_at(mouse);
        }
        let snapshot = ui.snapshot(&self.app.theme()).unwrap();
        snapshot.matches_image(path).unwrap();
    }
}
