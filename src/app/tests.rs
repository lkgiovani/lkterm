//! The window, used the way a user uses it: these tests show it without a
//! screen, press on what it shows, and type.
//!
//! The widgets keep their state between two steps, as in the real window:
//! which one has the keys, the size that a terminal reported. The tasks of
//! the application run too, so a request for the keys has its effect.
//!
//! Set `LKTERM_SHOTS` to a directory to get a picture of some steps.

use std::task::{Context, Poll};
use std::time::Instant;

use iced::advanced::clipboard;
use iced::advanced::renderer::Headless;
use iced::advanced::widget::Operation;
use iced::advanced::widget::operation::{self, Outcome};
use iced::futures::StreamExt;
use iced::futures::executor::block_on;
use iced::futures::task::noop_waker;
use iced::{Event, Font, Pixels, Point, Rectangle, Size, mouse};
use iced_test::runtime::task::into_stream;
use iced_test::runtime::user_interface::{Cache, UserInterface};
use iced_test::runtime::{Action, Task};
use iced_test::selector::Selector;
use iced_test::{Simulator, simulator};

use lkterm_ipc::{Position, Request, Response};

use super::*;
use crate::data::launch::Launch;
use crate::view::menu::Page;

/// The size of the window at the start of a test.
const WINDOW: Size = Size::new(1000.0, 600.0);
/// A window that is still has nothing more to say after this many frames.
const FRAMES: usize = 20;
/// The space above and below the title in a line of the tree.
const LINE_PADDING: f32 = 5.0;

/// Who gets a key that the user presses.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Keys {
    /// The terminal of this tab.
    Terminal(NodeId),
    /// The field for the title of a tab.
    Field,
}

/// A window with tabs that run `sh`. The tabs have a title each, and the
/// tests find a tab by it.
struct Window {
    app: App,
    size: Size,
    renderer: iced::Renderer,
    /// What the widgets keep between two steps.
    cache: Option<Cache>,
    cursor: mouse::Cursor,
    /// The last size that the terminal of each tab reported.
    sizes: HashMap<NodeId, Size>,
}

impl Window {
    /// A window with these tabs at the top level. The first one is on
    /// screen.
    fn with_tabs(titles: &[&str]) -> Self {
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
    fn open(&mut self, parent: Option<NodeId>, title: &str) -> NodeId {
        let launch = Launch::command(&["/bin/sh".to_string()], None).unwrap();

        self.app
            .open(parent, 0, launch, Some(title.to_string()), false)
            .unwrap()
    }

    /// Makes the widgets of the window from the state of the application,
    /// with what they kept from the step before, and lets `act` use them.
    fn ui<T>(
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
    fn send(&mut self, events: Vec<Event>) -> Vec<Message> {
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
    fn give(&mut self, message: Message) {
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
    fn run(&mut self, task: Task<Message>) {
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

    fn operate(&mut self, operation: Box<dyn Operation>) {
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
    fn settle(&mut self) {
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
    fn step(&mut self, events: Vec<Event>) {
        for message in self.send(events) {
            self.give(message);
        }
        self.settle();
    }

    /// Does what a message asks, as a shortcut or the `lk` command does.
    fn ask(&mut self, message: Message) {
        self.give(message);
        self.settle();
    }

    /// Moves the mouse to a point of the window.
    fn point_at(&mut self, point: Point) {
        self.cursor = mouse::Cursor::Available(point);
        self.step(vec![Event::Mouse(mouse::Event::CursorMoved {
            position: point,
        })]);
    }

    /// Presses a button of the mouse at a point of the window, and lets it
    /// go.
    fn press_at(&mut self, point: Point, button: mouse::Button) {
        self.point_at(point);
        self.step(vec![Event::Mouse(mouse::Event::ButtonPressed(button))]);
        self.step(vec![Event::Mouse(mouse::Event::ButtonReleased(button))]);
    }

    /// Presses the left button on a text of the window.
    fn click(&mut self, text: &str) {
        let point = self.place_of(text);
        self.press_at(point, mouse::Button::Left);
    }

    /// Presses the right button on a text of the window.
    fn right_click(&mut self, text: &str) {
        let point = self.place_of(text);
        self.press_at(point, mouse::Button::Right);
    }

    /// A point of the line of a tab in the tree. `part` goes from 0 at the
    /// top of the line to 1 at its bottom.
    fn in_line(&mut self, title: &str, part: f32) -> Point {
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
    fn grab(&mut self, title: &str) {
        let start = self.place_of(title);
        self.point_at(start);
        self.step(vec![Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))]);
        self.point_at(Point::new(start.x, start.y + 4.0));
        self.point_at(Point::new(start.x, start.y + 10.0));
    }

    /// Lets the left button go.
    fn let_go(&mut self) {
        self.step(vec![Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        ))]);
    }

    /// Drags the line of a tab to a part of the line of another tab, and
    /// lets go there.
    fn drag(&mut self, title: &str, onto: &str, part: f32) {
        self.grab(title);
        let place = self.in_line(onto, part);
        self.point_at(place);
        self.let_go();
    }

    /// A point of the tree below its last line.
    fn below_the_tabs(&self) -> Point {
        Point::new(self.app.prefs.sidebar_width / 2.0, self.size.height * 0.6)
    }

    /// Where the dragged tab goes when the user lets go now.
    fn drop_place(&self) -> Option<Landing> {
        self.app.landing()
    }

    /// The place of a tab on screen, in the window.
    fn pane_of(&self, id: NodeId) -> Rectangle {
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
    fn in_pane(&self, id: NodeId, across: f32, down: f32) -> Point {
        let pane = self.pane_of(id);

        Point::new(pane.x + pane.width * across, pane.y + pane.height * down)
    }

    /// Drags the line of a tab to a point of the place of a tab on screen,
    /// and lets go there.
    fn drag_to_screen(&mut self, title: &str, onto: NodeId, across: f32, down: f32) {
        self.grab(title);
        self.point_at(self.in_pane(onto, across, down));
        self.let_go();
    }

    /// Presses a key and lets it go.
    fn tap(&mut self, key: Named) {
        self.step(simulator::tap_key(key, None).collect());
    }

    fn find<S>(&mut self, selector: S) -> Option<S::Output>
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
    fn place_of(&mut self, text: &str) -> Point {
        let found = self
            .find(text)
            .unwrap_or_else(|| panic!("'{text}' is not on screen"));

        found.bounds().center()
    }

    fn shows(&mut self, text: &str) -> bool {
        self.find(text).is_some()
    }

    /// A point of the terminal area. `x` and `y` go from 0 to 1 in it.
    fn in_terminal(&self, x: f32, y: f32) -> Point {
        let left = self.app.prefs.sidebar_width + sidebar::EDGE;

        Point::new(left + (self.size.width - left) * x, self.size.height * y)
    }

    /// True when the widget with this name has the keys.
    fn has_focus(&mut self, target: iced::widget::Id) -> bool {
        let mut search = operation::focusable::is_focused(target);
        self.ui(|ui, renderer| ui.operate(renderer, &mut operation::black_box(&mut search)));

        matches!(search.finish(), Outcome::Some(true))
    }

    /// Tells who gets a key. For the terminals it types a letter, which
    /// does not get to a program. A letter changes what the field for a
    /// title keeps, so the field tells if it has the keys.
    fn keys(&mut self) -> Vec<Keys> {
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
    fn have_size(&self, tabs: &[NodeId], size: Size) -> bool {
        tabs.iter().all(|id| {
            let reported = self.sizes[id];

            (reported.width - size.width).abs() <= 1.0
                && (reported.height - size.height).abs() <= 1.0
        })
    }

    /// The tabs in the order of the tree, each with its depth.
    fn tree(&self) -> Vec<(NodeId, usize)> {
        self.app.tree.flatten()
    }

    fn title(&self, id: NodeId) -> &str {
        self.app.tabs[&id].title()
    }

    /// The tabs on screen, in the order of their panes.
    fn on_screen(&self) -> Vec<NodeId> {
        self.app
            .active
            .map(|id| self.app.splits.shown_with(id))
            .unwrap_or_default()
    }

    /// Saves a picture of the window, when the user asked for pictures.
    /// The picture has new widgets: it does not show who has the keys. It
    /// shows what is under the mouse.
    fn picture(&self, name: &str) {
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

#[test]
fn the_menu_of_a_tab_renames_it() {
    let mut window = Window::with_tabs(&["um", "dois"]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    window.right_click("dois");
    assert!(matches!(
        window.app.menu,
        Some(Menu {
            target: Target::Tab { id: 2, .. },
            ..
        })
    ));
    window.click("Renomear aba");

    // The field has the title of the tab, and the keys. The menu is closed.
    assert!(window.app.menu.is_none());
    let rename = window.app.rename.as_ref().unwrap();
    assert_eq!((rename.id, rename.title.as_str()), (2, "dois"));
    assert_eq!(window.keys(), [Keys::Field]);
    window.picture("rename");

    // The old title is selected, so the first key takes its place. The tab
    // keeps its title until the user accepts the new one.
    window.step(simulator::typewrite("api").collect());
    assert_eq!(window.app.rename.as_ref().unwrap().title, "api");
    assert_eq!(window.title(2), "dois");

    window.tap(Named::Enter);

    assert!(window.app.rename.is_none());
    assert_eq!(window.title(2), "api");
    assert!(window.shows("api") && !window.shows("dois"));
    // The terminal on screen has the keys again.
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn spaces_around_a_title_are_not_part_of_it() {
    let mut window = Window::with_tabs(&["um"]);
    window.ask(Message::Rename(None));
    window.ask(Message::RenameInput("  servidor ".to_string()));

    window.tap(Named::Enter);

    assert_eq!(window.title(1), "servidor");
}

#[test]
fn an_empty_title_gives_the_tab_its_first_title_again() {
    let mut window = Window::with_tabs(&["um"]);

    window.ask(Message::Rename(Some(1)));
    window.ask(Message::RenameInput(String::new()));
    window.ask(Message::RenameSubmit);

    assert_eq!(window.title(1), "sh");
}

#[test]
fn another_action_leaves_the_rename_without_a_change() {
    let mut window = Window::with_tabs(&["um", "dois"]);
    window.ask(Message::Rename(Some(1)));
    window.ask(Message::RenameInput("outro".to_string()));

    window.click("dois");

    assert!(window.app.rename.is_none());
    assert_eq!(window.title(1), "um");
    assert_eq!(window.app.active, Some(2));
    assert_eq!(window.keys(), [Keys::Terminal(2)]);

    // A press on the terminal does the same.
    window.ask(Message::Rename(Some(1)));
    assert_eq!(window.keys(), [Keys::Field]);
    window.press_at(window.in_terminal(0.5, 0.5), mouse::Button::Left);
    assert!(window.app.rename.is_none());
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
}

#[test]
fn the_output_of_a_program_does_not_end_the_rename() {
    let mut window = Window::with_tabs(&["um"]);
    window.ask(Message::Rename(Some(1)));

    let wakeup =
        iced_term::BackendCommand::ProcessAlacrittyEvent(iced_term::AlacrittyEvent::Wakeup);
    window.ask(Message::Terminal(iced_term::Event::BackendCall(1, wakeup)));

    assert!(window.app.rename.is_some());
    assert_eq!(window.keys(), [Keys::Field]);
}

#[test]
fn a_press_on_another_tab_makes_it_the_parent() {
    let mut window = Window::with_tabs(&["um", "dois", "três"]);

    window.right_click("três");
    window.click("Mover para outra aba…");

    assert_eq!(window.app.moving, Some(3));
    assert!(window.shows("Mover a aba 3"));
    // No program gets a key while the user chooses.
    assert_eq!(window.keys(), []);
    window.picture("move");

    window.click("dois");

    // The press named the parent. It did not select that tab.
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 1)]);
    assert_eq!(window.app.moving, None);
    assert_eq!(window.app.active, Some(1));
    assert!(!window.shows("Mover a aba 3"));
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn a_parent_goes_below_its_own_child() {
    let mut window = Window::with_tabs(&["um"]);
    window.open(Some(1), "dois");
    window.open(Some(1), "três");

    window.right_click("um");
    window.click("Mover para outra aba…");
    window.click("dois");

    // The child takes the place of the parent. The other child stays with
    // the tab that moved.
    assert_eq!(window.tree(), [(2, 0), (1, 1), (3, 2)]);
}

#[test]
fn the_move_has_three_ways_out() {
    let mut window = Window::with_tabs(&["um"]);
    window.open(Some(1), "dois");

    window.ask(Message::Move(Some(2)));
    window.click("cancelar");
    assert_eq!(window.app.moving, None);
    assert_eq!(window.tree(), [(1, 0), (2, 1)]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    // A press beside the tree.
    window.ask(Message::Move(Some(2)));
    window.press_at(window.in_terminal(0.5, 0.5), mouse::Button::Left);
    assert_eq!(window.app.moving, None);
    assert_eq!(window.tree(), [(1, 0), (2, 1)]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    window.ask(Message::Move(Some(2)));
    window.click("aba principal");
    assert_eq!(window.app.moving, None);
    assert_eq!(window.tree(), [(1, 0), (2, 0)]);
}

#[test]
fn the_menu_makes_a_child_a_tab_of_the_top_level() {
    let mut window = Window::with_tabs(&["um"]);
    window.open(Some(1), "dois");
    window.open(Some(2), "três");

    window.right_click("dois");
    window.click("Tornar aba principal");

    // The tab below it goes with it.
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 1)]);
}

#[test]
fn the_menu_of_the_terminal_splits_the_screen_with_a_new_child() {
    let mut window = Window::with_tabs(&["um"]);

    window.press_at(window.in_terminal(0.5, 0.5), mouse::Button::Right);
    assert!(matches!(
        window.app.menu,
        Some(Menu {
            target: Target::Terminal {
                in_split: false,
                ..
            },
            ..
        })
    ));
    window.click("Dividir à direita");

    // The new tab is a child, it is beside its parent, and it has the keys.
    assert_eq!(window.tree(), [(1, 0), (2, 1)]);
    assert_eq!(window.on_screen(), [1, 2]);
    assert_eq!(window.app.active, Some(2));
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
    window.picture("split-right");

    // A press on the other pane gives it the keys.
    window.press_at(window.in_terminal(0.25, 0.5), mouse::Button::Left);
    assert_eq!(window.app.active, Some(1));
    assert_eq!(window.on_screen(), [1, 2]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    // The pane on the left gets a pane below it.
    window.ask(Message::Split {
        tab: None,
        side: Side::Below,
    });
    assert_eq!(window.tree(), [(1, 0), (2, 1), (3, 1)]);
    assert_eq!(window.on_screen(), [1, 2, 3]);
    assert_eq!(window.keys(), [Keys::Terminal(3)]);
    window.picture("split-three");

    // The menu of a pane is for that pane, also when another one had the keys.
    window.press_at(window.in_terminal(0.75, 0.5), mouse::Button::Right);
    assert_eq!(window.app.active, Some(2));
    window.click("Tirar da divisão");
    // That tab leaves the screen. The other two stay there together.
    assert_eq!(window.on_screen(), [1, 3]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    window.ask(Message::Select(2));
    assert_eq!(window.on_screen(), [2]);
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
}

#[test]
fn a_tab_that_exists_joins_the_tab_on_screen() {
    let mut window = Window::with_tabs(&["um", "dois"]);

    window.right_click("dois");
    window.click("Mostrar abaixo da aba atual");

    assert_eq!(window.on_screen(), [1, 2]);
    assert_eq!(window.app.active, Some(2));
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
    // The tree did not change: a split is not a place in the tree.
    assert_eq!(window.tree(), [(1, 0), (2, 0)]);
    window.picture("split-below");
}

#[test]
fn a_split_and_a_tab_alone_take_turns_on_screen() {
    let mut window = Window::with_tabs(&["um", "outra"]);
    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });

    for _ in 0..2 {
        window.click("outra");
        assert_eq!(window.on_screen(), [2]);
        assert_eq!(window.keys(), [Keys::Terminal(2)]);

        window.click("um");
        assert_eq!(window.on_screen(), [1, 3]);
        assert_eq!(window.keys(), [Keys::Terminal(1)]);
    }

    // The same with the settings page between them.
    window.ask(Message::Settings(settings::Message::Toggle));
    window.click("um");
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn each_tab_has_the_size_of_its_place_on_screen() {
    let mut window = Window::with_tabs(&["um", "outra"]);
    let full = window.sizes[&1];
    // A tab that is alone on screen gives its size to the tabs to come.
    assert_eq!(window.app.layout, Some(full));

    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });
    let pane = window.sizes[&1];
    assert!(window.have_size(&[3], pane));
    assert!(pane.width < full.width / 2.0 && pane.height < full.height);
    // The size of a pane is not the size of the tabs to come.
    assert_eq!(window.app.layout, Some(full));

    window.click("outra");
    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });
    assert!(window.have_size(&[2, 4], pane));

    // The window gets smaller while the second split is on screen. The
    // first split gets the new size when it comes back.
    window.size = Size::new(800.0, 500.0);
    window.settle();
    let smaller = window.sizes[&2];
    assert!(smaller.width < pane.width - 50.0 && smaller.height < pane.height - 50.0);
    assert!(window.have_size(&[1, 3], pane));

    window.click("um");
    assert!(window.have_size(&[1, 3], smaller));
}

#[test]
fn a_tab_that_leaves_a_split_gets_the_size_of_the_full_area() {
    let mut window = Window::with_tabs(&["um", "outra"]);
    let full = window.sizes[&1];
    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });
    assert!(window.sizes[&1].width < full.width / 2.0);

    // The other tab of the split goes away while another tab is on screen.
    window.click("outra");
    window.ask(Message::Close(3));
    assert!(window.app.splits.group_of(1).is_none());

    window.click("um");
    assert_eq!(window.sizes[&1], full);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn the_line_between_two_panes_moves_with_the_mouse() {
    let mut window = Window::with_tabs(&["um"]);
    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });
    let ratio = |window: &Window| match window.app.splits.group_of(1).unwrap().panes.layout() {
        pane_grid::Node::Split { ratio, .. } => *ratio,
        pane_grid::Node::Pane(_) => panic!("a split has a line"),
    };
    assert_eq!(ratio(&window), 0.5);
    let before = window.sizes[&1];

    window.point_at(window.in_terminal(0.5, 0.5));
    window.step(vec![Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    window.point_at(window.in_terminal(0.4, 0.5));
    window.point_at(window.in_terminal(0.3, 0.5));
    window.step(vec![Event::Mouse(mouse::Event::ButtonReleased(
        mouse::Button::Left,
    ))]);

    assert!(
        (ratio(&window) - 0.3).abs() < 0.02,
        "ratio: {}",
        ratio(&window)
    );
    assert!(window.sizes[&1].width < before.width && window.sizes[&2].width > before.width);
    // The press on the line gave the keys to no other pane.
    assert_eq!(window.app.active, Some(2));
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
}

#[test]
fn a_closed_tab_leaves_its_split() {
    let mut window = Window::with_tabs(&["um"]);
    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });
    window.ask(Message::Split {
        tab: None,
        side: Side::Below,
    });
    assert_eq!(window.tree(), [(1, 0), (2, 1), (3, 2)]);
    assert_eq!(window.on_screen(), [1, 2, 3]);

    // A tab without the keys goes away. The keys stay where they were.
    window.ask(Message::Select(2));
    window.ask(Message::Close(3));
    assert_eq!(window.on_screen(), [1, 2]);
    assert_eq!(window.keys(), [Keys::Terminal(2)]);

    // The tab that goes away is the one with the keys. The other one stays
    // on screen, alone, with the keys.
    window.ask(Message::CloseActive);
    assert_eq!(window.app.active, Some(1));
    assert_eq!(window.on_screen(), [1]);
    assert!(window.app.splits.group_of(1).is_none());
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn a_tab_in_a_split_is_seen_when_the_split_is_on_screen() {
    let mut window = Window::with_tabs(&["um", "outra"]);
    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });
    let output = |window: &mut Window, id| {
        let wakeup =
            iced_term::BackendCommand::ProcessAlacrittyEvent(iced_term::AlacrittyEvent::Wakeup);
        window.ask(Message::Terminal(iced_term::Event::BackendCall(id, wakeup)));
    };

    // Tab 3 has the keys. Tab 1 is beside it, so its output is seen.
    output(&mut window, 1);
    assert!(!window.app.tabs[&1].unread);

    window.ask(Message::Select(2));
    output(&mut window, 1);
    output(&mut window, 3);
    assert!(window.app.tabs[&1].unread && window.app.tabs[&3].unread);

    // The split comes back on screen: both are seen.
    window.ask(Message::Select(1));
    assert!(!window.app.tabs[&1].unread && !window.app.tabs[&3].unread);
}

#[test]
fn a_tab_from_the_lk_command_joins_its_parent_and_takes_no_keys() {
    let mut window = Window::with_tabs(&["um"]);
    let child = window.open(Some(1), "filha");
    window.app.splits.dock(child, 1, Side::Below);
    let task = window.app.focus_active();
    window.run(task);
    window.settle();

    assert_eq!(window.on_screen(), [1, 2]);
    assert_eq!(window.app.active, Some(1));
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn escape_leaves_the_rename_and_the_move() {
    let escape = Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(Named::Escape),
        modified_key: Key::Named(Named::Escape),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    });
    let message = cancel_events(escape, event::Status::Ignored, window::Id::unique());
    assert!(matches!(message, Some(Message::Cancel)));

    let mut window = Window::with_tabs(&["um", "dois"]);
    window.ask(Message::Move(Some(2)));
    window.ask(Message::Cancel);
    assert_eq!(window.app.moving, None);
    assert_eq!(window.tree(), [(1, 0), (2, 0)]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    window.ask(Message::Rename(None));
    window.ask(Message::RenameInput("outro".to_string()));
    window.ask(Message::Cancel);
    assert_eq!(window.title(1), "um");
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn a_dragged_tab_goes_where_the_user_lets_go() {
    let mut window = Window::with_tabs(&["um", "dois", "três"]);

    // The middle of a tab: the dragged tab becomes its last child.
    window.drag("três", "um", 0.5);
    assert_eq!(window.tree(), [(1, 0), (3, 1), (2, 0)]);
    // The drag selected no tab, and the keys are back in the terminal.
    assert!(window.app.drag.is_none());
    assert_eq!(window.app.active, Some(1));
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    // The top edge: right before that tab.
    window.drag("dois", "um", 0.1);
    assert_eq!(window.tree(), [(2, 0), (1, 0), (3, 1)]);

    // The bottom edge of a tab without children: right after it.
    window.drag("dois", "três", 0.9);
    assert_eq!(window.tree(), [(1, 0), (3, 1), (2, 1)]);

    // The bottom edge of a tab with children: its first child.
    window.drag("dois", "um", 0.9);
    assert_eq!(window.tree(), [(1, 0), (2, 1), (3, 1)]);

    // A child goes to the top level beside a tab of the top level.
    window.drag("três", "um", 0.1);
    assert_eq!(window.tree(), [(3, 0), (1, 0), (2, 1)]);
}

#[test]
fn the_tree_follows_the_mouse_during_a_drag() {
    let mut window = Window::with_tabs(&["um", "dois", "três"]);

    window.grab("três");
    assert_eq!(window.app.drag.as_ref().map(|drag| drag.tab), Some(3));
    // The dragged tab is not a place for itself.
    assert_eq!(window.drop_place(), None);
    // No program gets a key during a drag.
    assert_eq!(window.keys(), []);

    let middle = window.in_line("um", 0.5);
    window.point_at(middle);
    assert_eq!(window.drop_place(), Some(Landing::Line(1, Zone::Inside)));
    window.picture("drag-inside");

    // From a tab to the tab above it, and to the tab below it.
    let edge = window.in_line("dois", 0.1);
    window.point_at(edge);
    assert_eq!(window.drop_place(), Some(Landing::Line(2, Zone::Above)));
    window.picture("drag-above");
    let edge = window.in_line("um", 0.9);
    window.point_at(edge);
    assert_eq!(window.drop_place(), Some(Landing::Line(1, Zone::Below)));

    // Below the last line: the end of the top level.
    window.point_at(window.below_the_tabs());
    assert_eq!(window.drop_place(), Some(Landing::End));
    window.picture("drag-end");
    // Back on the dragged tab itself: no place.
    let own = window.in_line("três", 0.5);
    window.point_at(own);
    assert_eq!(window.drop_place(), None);

    // The mouse leaves the tree for the tab on screen: a place there.
    window.point_at(window.in_terminal(0.5, 0.9));
    assert_eq!(window.drop_place(), Some(Landing::Screen(1, Edge::Bottom)));

    // The title above the tree is no place. A drop there moves nothing.
    let title = window.place_of("abas");
    window.point_at(title);
    assert_eq!(window.drop_place(), None);
    window.let_go();
    assert!(window.app.drag.is_none());
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 0)]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn a_tab_dropped_below_the_tabs_goes_to_the_end_of_the_top_level() {
    let mut window = Window::with_tabs(&["um", "outra"]);
    let child = window.open(Some(1), "dois");
    window.open(Some(child), "três");
    assert_eq!(window.tree(), [(1, 0), (3, 1), (4, 2), (2, 0)]);

    // A child leaves its parent. The tab below it goes with it.
    window.grab("dois");
    window.point_at(window.below_the_tabs());
    window.let_go();
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 0), (4, 1)]);
    assert!(window.app.drag.is_none());
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    // A tab of the top level goes after the other ones.
    window.grab("um");
    window.point_at(window.below_the_tabs());
    window.let_go();
    assert_eq!(window.tree(), [(2, 0), (3, 0), (4, 1), (1, 0)]);

    // The last tab of the top level is there already.
    window.grab("um");
    window.point_at(window.below_the_tabs());
    window.let_go();
    assert_eq!(window.tree(), [(2, 0), (3, 0), (4, 1), (1, 0)]);
}

#[test]
fn a_tab_dropped_on_a_side_of_the_screen_shares_the_screen() {
    // The point of the drop in the tab on screen, the side that the tree
    // shows for it, and where the middle of the new tab then is: at the
    // left of the middle of the other one, or above it.
    for (across, down, edge, left, above) in [
        (0.9, 0.5, Edge::Right, false, false),
        (0.1, 0.5, Edge::Left, true, false),
        (0.5, 0.9, Edge::Bottom, false, false),
        (0.5, 0.1, Edge::Top, false, true),
    ] {
        let mut window = Window::with_tabs(&["um", "dois"]);
        let full = window.sizes[&1];

        window.grab("dois");
        window.point_at(window.in_pane(1, across, down));
        assert_eq!(window.drop_place(), Some(Landing::Screen(1, edge)));
        window.picture(&format!("drop-screen-{edge:?}").to_lowercase());
        window.let_go();

        assert!(window.app.drag.is_none());
        assert_eq!(window.on_screen(), [1, 2], "{edge:?}");
        // The tab that came on screen has the keys.
        assert_eq!(window.app.active, Some(2));
        assert_eq!(window.keys(), [Keys::Terminal(2)], "{edge:?}");
        // The tree did not change: a split is not a place in the tree.
        assert_eq!(window.tree(), [(1, 0), (2, 0)]);

        let (new, other) = (window.pane_of(2).center(), window.pane_of(1).center());
        assert_eq!(
            (new.x < other.x, new.y < other.y),
            (left, above),
            "{edge:?}"
        );
        // Each terminal has the size of its half.
        let half = window.sizes[&1];
        assert!(window.have_size(&[2], half), "{edge:?}");
        assert!(half.width < full.width || half.height < full.height);
        assert!(half.width * half.height < full.width * full.height * 0.55);
    }
}

#[test]
fn a_tab_goes_to_any_side_of_any_tab_of_a_split() {
    let mut window = Window::with_tabs(&["um", "dois", "três", "quatro"]);

    // Tab 2 at the right of tab 1, then tab 3 below tab 2.
    window.drag_to_screen("dois", 1, 0.9, 0.5);
    window.drag_to_screen("três", 2, 0.5, 0.9);
    assert_eq!(window.on_screen(), [1, 2, 3]);
    assert_eq!(window.keys(), [Keys::Terminal(3)]);
    let (one, two, three) = (window.pane_of(1), window.pane_of(2), window.pane_of(3));
    assert!(two.x > one.center_x() && three.x > one.center_x());
    assert!(three.y > two.center_y());
    window.picture("drop-screen-three");

    // A tab of the split goes to another place of the same split: tab 1
    // leaves the left side and goes below tab 3.
    window.drag_to_screen("um", 3, 0.5, 0.9);
    assert_eq!(window.on_screen(), [2, 3, 1]);
    assert_eq!(window.app.active, Some(1));
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
    let (one, two, three) = (window.pane_of(1), window.pane_of(2), window.pane_of(3));
    assert!(two.y < three.y && three.y < one.y);
    assert!(one.x == two.x && two.x == three.x);
    // Each terminal has the width of the full area again.
    let width = window.sizes[&1].width;
    assert!(width > 700.0);
    assert!((window.sizes[&2].width - width).abs() <= 1.0);
    assert!((window.sizes[&3].width - width).abs() <= 1.0);

    // The tabs of that split go to another one, one after the other. The
    // tab that stays alone gets the size of the full area.
    window.click("quatro");
    assert_eq!(window.on_screen(), [4]);
    let full = window.sizes[&4];
    window.drag_to_screen("dois", 4, 0.1, 0.5);
    assert_eq!(window.on_screen(), [4, 2]);
    assert!(window.pane_of(2).x < window.pane_of(4).x);
    window.drag_to_screen("três", 2, 0.5, 0.1);
    assert_eq!(window.on_screen(), [4, 2, 3]);
    assert!(window.pane_of(3).y < window.pane_of(2).y);
    assert_eq!(window.keys(), [Keys::Terminal(3)]);

    window.click("um");
    assert_eq!(window.on_screen(), [1]);
    assert!(window.have_size(&[1], full));
}

#[test]
fn a_tab_taken_out_of_a_split_leaves_the_screen() {
    let mut window = Window::with_tabs(&["um", "dois", "três"]);
    let full = window.sizes[&1];
    // Tab 1 at the left. At the right, tab 2 above tab 3.
    window.drag_to_screen("dois", 1, 0.9, 0.5);
    window.drag_to_screen("três", 2, 0.5, 0.9);
    assert_eq!(window.on_screen(), [1, 2, 3]);
    assert_eq!(window.app.active, Some(3));

    // The tab with the keys leaves. The rest of the split stays on screen,
    // and the tab that got its place takes the keys.
    window.ask(Message::Unsplit(None));
    assert_eq!(window.on_screen(), [1, 2]);
    assert_eq!(window.app.active, Some(2));
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
    let half = window.sizes[&1];
    assert!(window.have_size(&[2], half));
    // The tab that left is still open, and it is alone.
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 0)]);
    assert!(window.app.splits.group_of(3).is_none());

    // Another tab of the split leaves, from the menu of the tree. The tab
    // with the keys keeps them, and it has all of the screen now.
    window.right_click("um");
    window.click("Tirar da divisão");
    assert_eq!(window.on_screen(), [2]);
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
    assert!(window.have_size(&[2], full));

    // A split of two: the tab that stays is the one on screen.
    window.drag_to_screen("um", 2, 0.1, 0.5);
    assert_eq!(window.app.active, Some(1));
    window.ask(Message::Unsplit(None));
    assert_eq!(window.on_screen(), [2]);
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
    assert!(window.have_size(&[2], full));

    // A press on a tab that left shows it alone, with all of the screen.
    for (title, id) in [("um", 1), ("três", 3)] {
        window.click(title);
        assert_eq!(window.on_screen(), [id]);
        assert_eq!(window.keys(), [Keys::Terminal(id)]);
        assert!(window.have_size(&[id], full));
    }
}

#[test]
fn a_tab_of_a_split_has_a_mark_in_the_tree() {
    let mut window = Window::with_tabs(&["um", "dois", "três", "quatro"]);
    let marked = |window: &mut Window| -> Vec<NodeId> {
        (1..=4)
            .filter(|&id| window.find(sidebar::split_mark(id)).is_some())
            .collect()
    };
    assert!(marked(&mut window).is_empty());

    window.drag_to_screen("dois", 1, 0.9, 0.5);
    assert_eq!(marked(&mut window), [1, 2]);

    // Another tab is on screen. The split is not, and its marks stay: this
    // is how the user knows that those tabs have a split.
    window.click("quatro");
    assert_eq!(window.on_screen(), [4]);
    assert_eq!(marked(&mut window), [1, 2]);

    // The mark is at the end of the line, after the title. A press on it
    // selects the tab, as a press on the rest of the line does.
    let title = window.find("um").unwrap().bounds();
    let mark = window.find(sidebar::split_mark(1)).unwrap().bounds();
    assert!(mark.x > title.x + title.width);
    assert!(mark.x + mark.width < window.app.prefs.sidebar_width);
    assert!((mark.center_y() - title.center_y()).abs() < 1.5);
    window.point_at(mark.center());
    window.picture("split-mark");
    window.press_at(mark.center(), mouse::Button::Left);
    assert_eq!(window.on_screen(), [1, 2]);

    // A third tab comes to the split, and one leaves it.
    window.drag_to_screen("três", 2, 0.5, 0.9);
    assert_eq!(marked(&mut window), [1, 2, 3]);
    window.ask(Message::Unsplit(Some(1)));
    assert_eq!(marked(&mut window), [2, 3]);

    // One tab alone is not a split.
    window.ask(Message::Unsplit(Some(3)));
    assert!(marked(&mut window).is_empty());
}

#[test]
fn a_long_title_does_not_hide_the_mark_of_a_split() {
    let mut window = Window::with_tabs(&["um", "dois"]);
    window.drag_to_screen("dois", 1, 0.9, 0.5);
    let width = window.app.prefs.sidebar_width;
    let before = window.find(sidebar::split_mark(1)).unwrap().bounds();

    window.ask(Message::Rename(Some(1)));
    window.ask(Message::RenameInput(
        "um título muito comprido, bem maior que a largura da barra".to_string(),
    ));
    window.ask(Message::RenameSubmit);
    window.settle();

    let after = window.find(sidebar::split_mark(1)).unwrap().bounds();
    assert_eq!(after, before);
    assert!(after.x + after.width < width);
    window.picture("split-mark-long-title");
}

#[test]
fn a_tab_does_not_share_the_screen_with_itself() {
    let mut window = Window::with_tabs(&["um", "dois"]);

    // The tab on screen is alone there: the screen has no place for it.
    window.grab("um");
    window.point_at(window.in_pane(1, 0.9, 0.5));
    assert_eq!(window.drop_place(), None);
    window.let_go();
    assert_eq!(window.on_screen(), [1]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    // In a split, the place of the dragged tab is no place for it. The
    // places of the other tabs are.
    window.drag_to_screen("dois", 1, 0.9, 0.5);
    window.grab("dois");
    window.point_at(window.in_pane(2, 0.5, 0.5));
    assert_eq!(window.drop_place(), None);
    window.point_at(window.in_pane(1, 0.5, 0.1));
    assert_eq!(window.drop_place(), Some(Landing::Screen(1, Edge::Top)));

    // Back over the tree, the place on screen is forgotten.
    let line = window.in_line("um", 0.5);
    window.point_at(line);
    assert_eq!(window.drop_place(), Some(Landing::Line(1, Zone::Inside)));
    window.point_at(window.in_pane(1, 0.5, 0.1));
    window.ask(Message::Cancel);
    assert!(window.app.drag.is_none());
    assert_eq!(window.on_screen(), [1, 2]);
    assert!(window.pane_of(2).x > window.pane_of(1).x);
}

#[test]
fn a_tab_is_not_dragged_into_its_own_branch() {
    let mut window = Window::with_tabs(&["um", "outra"]);
    let child = window.open(Some(1), "dois");
    window.open(Some(child), "três");

    for part in [0.1, 0.5, 0.9] {
        window.grab("um");
        let place = window.in_line("três", part);
        window.point_at(place);
        assert_eq!(window.drop_place(), None);
        window.let_go();
    }

    assert_eq!(window.tree(), [(1, 0), (3, 1), (4, 2), (2, 0)]);
}

#[test]
fn a_short_move_of_the_mouse_is_a_click() {
    let mut window = Window::with_tabs(&["um", "dois"]);

    let start = window.place_of("dois");
    window.point_at(start);
    window.step(vec![Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    window.point_at(Point::new(start.x + 2.0, start.y + 3.0));
    assert!(window.app.drag.is_none());
    window.let_go();

    assert_eq!(window.app.active, Some(2));
    assert_eq!(window.tree(), [(1, 0), (2, 0)]);
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
}

#[test]
fn escape_ends_a_drag() {
    let escape = Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(Named::Escape),
        modified_key: Key::Named(Named::Escape),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    });
    let message = drag_events(escape, event::Status::Ignored, window::Id::unique());
    assert!(matches!(message, Some(Message::Cancel)));
    // The same when the user goes to another window with the button down.
    let unfocused = Event::Window(window::Event::Unfocused);
    let message = drag_events(unfocused, event::Status::Ignored, window::Id::unique());
    assert!(matches!(message, Some(Message::Cancel)));

    let mut window = Window::with_tabs(&["um", "dois"]);
    window.grab("dois");
    let place = window.in_line("um", 0.5);
    window.point_at(place);
    assert_eq!(window.drop_place(), Some(Landing::Line(1, Zone::Inside)));

    window.ask(Message::Cancel);
    assert!(window.app.drag.is_none());
    window.let_go();

    assert_eq!(window.tree(), [(1, 0), (2, 0)]);
    assert_eq!(window.app.active, Some(1));
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn a_tab_goes_up_and_down_among_its_siblings() {
    let mut window = Window::with_tabs(&["um", "dois", "três"]);

    window.right_click("três");
    window.click("Mover para cima");
    assert_eq!(window.tree(), [(1, 0), (3, 0), (2, 0)]);

    // The shortcut is for the tab on screen.
    window.ask(Message::Shift { tab: None, step: 1 });
    assert_eq!(window.tree(), [(3, 0), (1, 0), (2, 0)]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    // The first tab does not go up: the item is there, but it does nothing.
    window.right_click("três");
    window.click("Mover para cima");
    assert_eq!(window.tree(), [(3, 0), (1, 0), (2, 0)]);
}

/// A window with one tab and two profiles: "sh" and "outro".
fn with_two_profiles() -> Window {
    let mut window = Window::with_tabs(&["um"]);
    window
        .app
        .profiles
        .push(Profile::native("outro", "/bin/sh"));
    window.settle();

    window
}

#[test]
fn the_settings_page_sets_the_terminal_of_a_new_tab() {
    let mut window = with_two_profiles();
    let profile_of = |window: &Window, id: NodeId| window.app.tabs[&id].profile;
    assert_eq!(window.app.default_profile(), 0);

    // The list of profiles for a new tab is not in the tree any more.
    assert!(!window.shows("nova aba"));

    window.ask(Message::Settings(settings::Message::Toggle));
    assert!(window.shows("terminal padrão"));
    window.click("outro");
    assert_eq!(window.app.prefs.default_profile.as_deref(), Some("outro"));
    assert_eq!(window.app.default_profile(), 1);
    // The page stays open: the user can change more.
    assert!(window.app.settings.open);
    window.picture("settings-terminal");

    // The button of the tree and the shortcut open a tab with that one.
    window.click("+");
    assert_eq!(window.tree(), [(1, 0), (2, 0)]);
    assert_eq!(profile_of(&window, 2), 1);
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
    window.ask(Message::New {
        profile: None,
        child: false,
    });
    assert_eq!(profile_of(&window, 3), 1);

    // A child has the profile of its parent, not the default one.
    window.click("um");
    window.ask(Message::New {
        profile: None,
        child: true,
    });
    assert_eq!(window.app.tree.parent(4), Some(1));
    assert_eq!(profile_of(&window, 4), 0);

    // A tab from `lk` without a parent gets the default one too.
    let (response, _) = window.app.answer(Request::Spawn(lkterm_ipc::Spawn {
        parent: None,
        profile: None,
        title: None,
        cwd: None,
        command: vec![],
        focus: false,
        env: Default::default(),
        split: None,
    }));
    assert!(matches!(response, Response::Spawned { id: 5 }));
    assert_eq!(profile_of(&window, 5), 1);

    // A profile that is gone gives the first one.
    window.app.prefs.default_profile = Some("removido".to_string());
    assert_eq!(window.app.default_profile(), 0);
}

#[test]
fn the_menu_has_a_page_to_choose_the_terminal() {
    let mut window = with_two_profiles();
    window.open(None, "dois");
    window.settle();

    window.right_click("dois");
    assert!(window.shows("Nova aba") && window.shows("Nova filha"));
    assert!(!window.shows("Nova aba outro"));

    // The item shows the other page of the same menu, at the same place.
    let position = window.app.menu.map(|menu| menu.position);
    window.click("Escolher terminal…");
    assert_eq!(window.app.menu.map(|menu| menu.page), Some(Page::Profiles));
    assert_eq!(window.app.menu.map(|menu| menu.position), position);
    assert!(window.shows("Nova aba sh") && window.shows("Nova filha outro"));
    window.picture("menu-profiles");

    // And back.
    window.click("‹ Voltar");
    assert_eq!(window.app.menu.map(|menu| menu.page), Some(Page::Main));
    assert!(window.shows("Escolher terminal…"));

    // A child of the tab of the menu, with the chosen profile.
    window.click("Escolher terminal…");
    window.click("Nova filha outro");
    assert!(window.app.menu.is_none());
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 1)]);
    assert_eq!(window.app.tabs[&3].profile, 1);
    assert_eq!(window.keys(), [Keys::Terminal(3)]);

    // A tab at the top level with the chosen profile, from the free part
    // of the tree.
    window.press_at(window.below_the_tabs(), mouse::Button::Right);
    window.click("Escolher terminal…");
    window.click("Nova aba outro");
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 1), (4, 0)]);
    assert_eq!(window.app.tabs[&4].profile, 1);

    // "Nova filha" alone: the profile of the parent.
    window.right_click("dois");
    window.click("Nova filha");
    assert_eq!(window.app.tree.parent(5), Some(2));
    assert_eq!(window.app.tabs[&5].profile, 0);

    // Escape closes the menu on the page of profiles too.
    window.right_click("dois");
    window.click("Escolher terminal…");
    window.ask(Message::MenuClose);
    assert!(window.app.menu.is_none());
}

#[test]
fn the_lk_command_puts_a_tab_at_a_place_of_the_tree() {
    let mut window = Window::with_tabs(&["um", "dois", "três"]);
    let put = |window: &mut Window, id, to| {
        let (response, task) = window.app.answer(Request::Move { id, to });
        window.run(task);
        window.settle();

        response
    };

    assert_eq!(put(&mut window, 3, Position::Before(1)), Response::Done);
    assert_eq!(window.tree(), [(3, 0), (1, 0), (2, 0)]);
    assert_eq!(put(&mut window, 3, Position::After(1)), Response::Done);
    assert_eq!(window.tree(), [(1, 0), (3, 0), (2, 0)]);
    assert_eq!(put(&mut window, 3, Position::Parent(1)), Response::Done);
    assert_eq!(window.tree(), [(1, 0), (3, 1), (2, 0)]);
    assert_eq!(put(&mut window, 2, Position::Before(3)), Response::Done);
    assert_eq!(window.tree(), [(1, 0), (2, 1), (3, 1)]);
    assert_eq!(put(&mut window, 3, Position::Root), Response::Done);
    assert_eq!(window.tree(), [(1, 0), (2, 1), (3, 0)]);

    // A tab does not go beside itself, or beside a tab below it.
    for to in [Position::Before(1), Position::After(2), Position::Parent(1)] {
        assert!(matches!(put(&mut window, 1, to), Response::Error { .. }));
    }
    assert!(matches!(
        put(&mut window, 1, Position::After(9)),
        Response::Error { .. }
    ));
    assert_eq!(window.tree(), [(1, 0), (2, 1), (3, 0)]);
}

/// A shell that shows how it started, and then runs `sh`. A tab that wakes
/// up starts it in the place of Claude, so no test starts Claude. Each test
/// gives its own name: a shell that one test writes cannot start in
/// another test at the same time.
fn fake_shell(name: &str) -> String {
    use std::os::unix::fs::PermissionsExt;

    let path = std::env::temp_dir().join(format!("lkterm-test-{name}-{}.sh", std::process::id()));
    std::fs::write(
        &path,
        "#!/bin/sh\nprintf 'started:%s\\n' \"$*\"\nexec /bin/sh\n",
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();

    path.to_string_lossy().into_owned()
}

/// A window whose profile is a fake shell, with tab "um" on screen.
fn with_fake_shell(name: &str) -> Window {
    let mut window = Window::with_tabs(&["um"]);
    window.app.profiles = vec![Profile::native("sh", &fake_shell(name))];

    window
}

impl Window {
    /// Opens a tab with the shell of the profile, in the background, and
    /// waits until the shell runs.
    fn open_shell(&mut self, title: &str) -> NodeId {
        let launch = self.app.profiles[0].launch(&[], None);
        let id = self
            .app
            .open(None, 0, launch, Some(title.to_string()), false)
            .unwrap();
        self.settle();
        self.wait_for(id, "started:");

        id
    }

    /// What a hook of the Claude in tab `id` reports.
    fn claude(&mut self, id: NodeId, event: lkterm_ipc::AgentEvent, session: &str) -> Response {
        let report = lkterm_ipc::AgentReport {
            event,
            session: session.to_string(),
            cwd: Some("/tmp".to_string()),
            env: std::collections::BTreeMap::from([(
                "CLAUDE_CONFIG_DIR".to_string(),
                "/home/me/.claude-work".to_string(),
            )]),
        };
        self.lk(Request::Agent { id, report })
    }

    /// Sends a request of the `lk` command.
    fn lk(&mut self, request: Request) -> Response {
        let (response, task) = self.app.answer(request);
        self.run(task);
        self.settle();

        response
    }

    /// Waits until the text of tab `id` has `wanted`.
    fn wait_for(&self, id: NodeId, wanted: &str) {
        let started = Instant::now();
        while started.elapsed() < std::time::Duration::from_secs(5) {
            if self.app.tabs[&id].term.text(None).contains(wanted) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        panic!(
            "tab {id} does not show '{wanted}'. It shows:\n{}",
            self.app.tabs[&id].term.text(None)
        );
    }

    fn state(&self, id: NodeId) -> NodeState {
        self.app.tabs[&id].state
    }
}

#[test]
fn a_tab_of_claude_sleeps_from_its_menu_and_wakes_up_in_the_same_conversation() {
    use lkterm_ipc::AgentEvent::{Done, Started, Working};

    let mut window = with_fake_shell("menu");
    let id = window.open_shell("claude");
    window.ask(Message::Select(id));
    window.lk(Request::Send {
        id,
        text: "echo marca\n".to_string(),
    });
    window.wait_for(id, "marca");

    // Without Claude there is nothing to start again: no sleep.
    window.right_click("claude");
    assert!(!window.shows("Dormir"));
    window.ask(Message::MenuClose);

    // A Claude that works cannot sleep now.
    window.claude(id, Started, "s-1");
    window.claude(id, Working, "s-1");
    window.right_click("claude");
    assert!(window.shows("Dormir"));
    window.click("Dormir");
    assert_eq!(window.state(id), NodeState::Running);
    window.ask(Message::MenuClose);

    // It finished its answer: now it can.
    window.claude(id, Done, "s-1");
    window.right_click("claude");
    window.click("Dormir");
    assert_eq!(window.state(id), NodeState::Sleeping);
    assert_eq!(window.app.tabs[&id].marker(), sidebar::Marker::Sleeping);
    // The tab keeps its text, and says how to wake it up.
    assert!(window.app.tabs[&id].term.text(None).contains("marca"));
    assert!(window.shows("Esta aba está dormindo. O Claude volta na mesma conversa."));

    window.click("Acordar");
    assert_eq!(window.state(id), NodeState::Running);
    window.wait_for(id, "started:-c claude --resume s-1;");
    assert!(!window.shows("Acordar"));
    assert_eq!(window.keys(), [Keys::Terminal(id)]);
    // The new program has the account of the Claude that slept.
    let tab = &window.app.tabs[&id];
    assert_eq!(
        tab.launch.env.get("CLAUDE_CONFIG_DIR").map(String::as_str),
        Some("/home/me/.claude-work")
    );
    assert_eq!(tab.launch.cwd, Some(std::path::PathBuf::from("/tmp")));
    // The woken Claude can sleep again.
    assert_eq!(
        tab.resumable().map(|session| session.id.as_str()),
        Some("s-1")
    );
}

#[test]
fn a_tab_of_claude_sleeps_after_a_time_out_of_sight() {
    use lkterm_ipc::AgentEvent::{Done, Working};

    let mut window = with_fake_shell("idle");
    let shown = window.app.active.unwrap();
    let hidden = window.open_shell("escondida");
    let busy = window.open_shell("ocupada");
    window.claude(shown, Done, "s-1");
    window.claude(hidden, Done, "s-2");
    window.claude(busy, Working, "s-3");

    let now = Instant::now();
    window.app.sleep_idle(now);
    assert_eq!(window.state(hidden), NodeState::Running);

    // Half an hour later: only the tab out of sight with a Claude that
    // waits sleeps.
    window
        .app
        .sleep_idle(now + std::time::Duration::from_secs(31 * 60));
    assert_eq!(window.state(hidden), NodeState::Sleeping);
    assert_eq!(window.state(shown), NodeState::Running);
    assert_eq!(window.state(busy), NodeState::Running);

    // The user opens it: it wakes up.
    window.click("escondida");
    assert_eq!(window.state(hidden), NodeState::Running);
    window.wait_for(hidden, "started:-c claude --resume s-2;");
}

#[test]
fn the_user_chooses_the_time_before_a_tab_sleeps() {
    let mut window = with_fake_shell("never");
    let hidden = window.open_shell("escondida");
    window.claude(hidden, lkterm_ipc::AgentEvent::Done, "s-1");

    window.ask(Message::Settings(settings::Message::Toggle));
    window.click("Nunca");
    assert_eq!(window.app.prefs.sleep_after(), None);
    window
        .app
        .sleep_idle(Instant::now() + std::time::Duration::from_secs(24 * 3600));
    assert_eq!(window.state(hidden), NodeState::Running);

    window.click("10 min");
    window
        .app
        .sleep_idle(Instant::now() + std::time::Duration::from_secs(11 * 60));
    assert_eq!(window.state(hidden), NodeState::Sleeping);
}

#[test]
fn the_lk_command_puts_a_branch_to_sleep_and_wakes_a_tab_up() {
    use lkterm_ipc::AgentEvent::Done;

    let mut window = with_fake_shell("branch");
    let parent = window.open_shell("mãe");
    let child = window
        .app
        .open(
            Some(parent),
            0,
            window.app.profiles[0].launch(&[], None),
            None,
            false,
        )
        .unwrap();
    window.settle();
    window.wait_for(child, "started:");
    window.claude(child, Done, "s-2");

    // The parent has no Claude: only its child sleeps.
    assert!(matches!(
        window.lk(Request::Sleep {
            id: parent,
            branch: false
        }),
        Response::Error { .. }
    ));
    assert_eq!(
        window.lk(Request::Sleep {
            id: parent,
            branch: true
        }),
        Response::Done
    );
    assert_eq!(window.state(child), NodeState::Sleeping);
    assert_eq!(window.state(parent), NodeState::Running);

    // A text for a sleeping tab wakes it up, and asks to send it again.
    let Response::Error { message } = window.lk(Request::Send {
        id: child,
        text: "oi".to_string(),
    }) else {
        panic!("a sleeping tab took a text");
    };
    assert!(message.contains("asleep"), "{message}");
    assert_eq!(window.state(child), NodeState::Running);
    window.wait_for(child, "started:-c claude --resume s-2;");

    assert_eq!(
        window.lk(Request::Sleep {
            id: child,
            branch: false
        }),
        Response::Done
    );
    assert_eq!(window.lk(Request::Wake { id: child }), Response::Done);
    assert_eq!(window.state(child), NodeState::Running);
}

/// A folder of workspaces for one test, empty at the start.
fn workspaces(test: &str) -> crate::data::workspace::Store {
    let dir = std::env::temp_dir().join(format!(
        "lkterm-test-workspaces-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);

    crate::data::workspace::Store::at(dir)
}

#[test]
fn a_workspace_opens_its_shells_and_its_sleeping_claudes_again() {
    use crate::data::split::Side;

    let store = workspaces("restore");
    let mut window = with_fake_shell("ws-save");
    window.app.store = Some(store.clone());
    let first = window.app.active.unwrap();
    let shell = window
        .app
        .open(
            Some(first),
            0,
            window.app.profiles[0].launch(&[], Some("/tmp")),
            Some("api".to_string()),
            false,
        )
        .unwrap();
    window.settle();
    window.wait_for(shell, "started:");
    let claude = window.open_shell("claude");
    window.claude(claude, lkterm_ipc::AgentEvent::Done, "s-9");
    window.app.splits.dock(claude, shell, Side::Right);

    // The window has no workspace: the name in the tree says "abas".
    window.click("abas");
    window.click("Salvar abas como workspace…");
    window.ask(Message::Workspace(workspace::Message::Input(
        "trabalho".to_string(),
    )));
    window.ask(Message::Workspace(workspace::Message::Submit));
    assert_eq!(store.names(), ["trabalho"]);
    assert!(window.shows("trabalho"));
    assert!(window.app.title().contains("trabalho"));

    let saved = store.load("trabalho");
    assert_eq!(window.app.saved(), Some(&saved));
    assert_eq!(saved.tabs.len(), 3);
    assert_eq!(saved.tabs[1].parent, Some(first));
    assert_eq!(saved.tabs[1].cwd.as_deref(), Some("/tmp"));
    assert_eq!(
        saved.tabs[2]
            .claude
            .as_ref()
            .map(|claude| claude.session.as_str()),
        Some("s-9")
    );
    assert_eq!(saved.splits.len(), 1);

    // A change of the tabs writes the file again.
    window.ask(Message::Select(shell));
    assert_eq!(store.load("trabalho").active, Some(shell));

    // Another window opens the same tabs.
    let mut again = with_fake_shell("ws-open");
    again.app.store = Some(store.clone());
    let before = again.app.tabs.len();
    let active = again.app.restore(&store.load("trabalho")).unwrap();
    again.settle();
    assert_eq!(again.app.tabs.len(), before + 3);
    let tree = again.app.tree.flatten();
    let (shell2, _) = tree[2];
    let (claude2, _) = tree[3];
    assert_eq!(active, shell2);
    assert_eq!(again.app.tree.parent(shell2), Some(tree[1].0));
    assert_eq!(again.app.tabs[&shell2].title(), "api");
    assert_eq!(
        again.app.tabs[&shell2].launch.cwd,
        Some(std::path::PathBuf::from("/tmp"))
    );
    again.wait_for(shell2, "started:");
    assert_eq!(again.app.splits.shown_with(shell2), [shell2, claude2]);

    // The Claude sleeps until the user opens it.
    assert_eq!(again.state(claude2), NodeState::Sleeping);
    again.click("claude");
    assert_eq!(again.state(claude2), NodeState::Running);
    again.wait_for(claude2, "started:-c claude --resume s-9;");
    assert_eq!(
        again.app.tabs[&claude2]
            .launch
            .env
            .get("CLAUDE_CONFIG_DIR")
            .map(String::as_str),
        Some("/home/me/.claude-work")
    );
}

#[test]
fn the_account_of_a_workspace_goes_to_its_new_tabs() {
    let store = workspaces("account");
    let mut window = with_fake_shell("ws-account");
    window.app.store = Some(store.clone());
    window.app.accounts = std::collections::BTreeMap::from([(
        "work".to_string(),
        std::collections::BTreeMap::from([(
            "CLAUDE_CONFIG_DIR".to_string(),
            "/home/me/.claude-work".to_string(),
        )]),
    )]);
    window.ask(Message::Workspace(workspace::Message::New));
    window.ask(Message::Workspace(workspace::Message::Input(
        "casa".to_string(),
    )));
    window.ask(Message::Workspace(workspace::Message::Submit));

    window.click("casa");
    window.click("Conta do Claude…");
    window.click("work");
    assert_eq!(store.load("casa").account.as_deref(), Some("work"));

    let id = window.open_shell("nova");
    assert_eq!(
        window.app.tabs[&id]
            .launch
            .env
            .get("CLAUDE_CONFIG_DIR")
            .map(String::as_str),
        Some("/home/me/.claude-work")
    );
}

#[test]
fn a_bad_or_taken_name_makes_no_workspace() {
    let store = workspaces("names");
    store
        .save("Estudos", &crate::data::workspace::Saved::default())
        .unwrap();
    let mut window = with_fake_shell("ws-names");
    window.app.store = Some(store.clone());

    window.ask(Message::Workspace(workspace::Message::New));
    for (name, error) in [
        ("a/b", "Use letras, números, espaços, - e _, até 40."),
        ("estudos", "Já existe um workspace com esse nome."),
    ] {
        window.ask(Message::Workspace(workspace::Message::Input(
            name.to_string(),
        )));
        window.ask(Message::Workspace(workspace::Message::Submit));
        assert!(window.shows(error), "{name}");
    }
    assert!(window.app.workspace.is_none());

    // Escape closes the field.
    window.ask(Message::Cancel);
    assert!(window.app.naming.is_none());
}

#[test]
fn a_claude_that_was_stopped_from_outside_leaves_its_tab_asleep() {
    use lkterm_ipc::AgentEvent::{Done, Ended};

    let mut window = with_fake_shell("crash");
    let crashed = window.open_shell("caiu");
    window.claude(crashed, Done, "s-1");
    window.app.tabs.get_mut(&crashed).unwrap().exit_code = Some(1);
    let task = window.app.on_exit(crashed);
    window.run(task);
    assert_eq!(window.state(crashed), NodeState::Sleeping);

    // A Claude that ended as usual leaves nothing to start again: the shell
    // that the user ends closes its tab.
    let ended = window.open_shell("saiu");
    window.claude(ended, Done, "s-2");
    window.claude(ended, Ended, "s-2");
    window.app.tabs.get_mut(&ended).unwrap().exit_code = Some(1);
    let task = window.app.on_exit(ended);
    window.run(task);
    assert!(!window.app.tabs.contains_key(&ended));

    // Nor does a shell that the user ends with `exit`.
    let typed = window.open_shell("exit");
    window.claude(typed, Done, "s-3");
    window.app.tabs.get_mut(&typed).unwrap().exit_code = Some(0);
    let task = window.app.on_exit(typed);
    window.run(task);
    assert!(!window.app.tabs.contains_key(&typed));
}

#[test]
fn a_dropped_file_gives_its_path_to_the_tab_on_screen() {
    let mut window = Window::with_tabs(&["um"]);
    let id = window.app.active.unwrap();
    window.lk(Request::Send {
        id,
        text: "printf '<%s>' ".to_string(),
    });

    // Explorer gives one event for each file of a drop.
    for path in ["/tmp/a b.txt", "/tmp/it's.png"] {
        let event = Event::Window(window::Event::FileDropped(path.into()));
        let message = file_drops(event, event::Status::Ignored, window::Id::unique());
        window.ask(message.expect("a drop is a message"));
    }
    window.lk(Request::Send {
        id,
        text: "\n".to_string(),
    });

    // The shell reads each path as one word.
    window.wait_for(id, "</tmp/a b.txt></tmp/it's.png>");

    // The settings page hides the tab: a drop then does nothing.
    window.app.settings.open = true;
    window.ask(Message::FileDropped("/tmp/nada".into()));
    window.ask(Message::Settings(settings::Message::Close));
    window.lk(Request::Send {
        id,
        text: "echo fim\n".to_string(),
    });
    window.wait_for(id, "fim\nfim");
    assert!(!window.app.tabs[&id].term.text(None).contains("nada"));
}

/// What the listeners of the window make of a key that nothing used.
fn named(key: Named, modifiers: keyboard::Modifiers) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(key),
        modified_key: Key::Named(key),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: None,
        repeat: false,
    })
}

#[test]
fn a_claude_that_needs_the_user_has_a_mark_and_a_shortcut() {
    use attention::Attention::{Asking, Finished};
    use lkterm_ipc::AgentEvent::{Done, Waiting, Working};
    use sidebar::Marker;

    let mut window = with_fake_shell("attention");
    let first = window.app.active.unwrap();
    let done = window.open_shell("pronto");
    let asks = window.open_shell("pergunta");
    let of = |window: &Window, id| window.app.tabs[&id].attention;

    // The user looks at the tab: nothing to tell.
    window.claude(first, Working, "s-0");
    window.claude(first, Done, "s-0");
    assert_eq!(of(&window, first), None);

    window.claude(done, Working, "s-1");
    window.claude(done, Done, "s-1");
    window.claude(asks, Working, "s-2");
    window.claude(asks, Waiting, "s-2");
    assert_eq!(window.app.tabs[&done].marker(), Marker::Finished);
    assert_eq!(window.app.tabs[&asks].marker(), Marker::Asking);
    assert!(window.shows("◆") && window.shows("!"));
    window.picture("attention");

    // The one that asks goes first. A look is not an answer: a key is.
    window.ask(Message::NextAttention);
    assert_eq!(window.app.active, Some(asks));
    assert_eq!(of(&window, asks), Some(Asking));
    window.step(simulator::typewrite("y").collect());
    assert_eq!(of(&window, asks), None);
    window.ask(Message::NextAttention);
    assert_eq!(window.app.active, Some(done));
    assert_eq!(of(&window, done), None);
    window.ask(Message::NextAttention);
    assert_eq!(window.app.active, Some(done));

    // In another program, the user does not see the tab on screen.
    window.ask(Message::WindowFocus(false));
    window.claude(done, Working, "s-1");
    window.claude(done, Done, "s-1");
    assert_eq!(of(&window, done), Some(Finished));
    let notice = window.app.notice(done).unwrap();
    assert_eq!(
        (notice.title.as_str(), notice.text),
        ("pronto", "O Claude terminou.")
    );
    window.claude(asks, Waiting, "s-2");
    let notified = |window: &Window| window.app.notified.iter().copied().collect::<Vec<_>>();
    assert_eq!(notified(&window), [done, asks]);

    // The notification goes away with the reason for it.
    window.ask(Message::WindowFocus(true));
    assert_eq!(of(&window, done), None);
    assert_eq!(notified(&window), [asks]);
    window.ask(Message::OpenNotified(asks));
    assert_eq!(window.app.active, Some(asks));
    window.ask(Message::Close(asks));
    assert!(notified(&window).is_empty());

    // The notification of a tab that closed does no harm.
    window.ask(Message::OpenNotified(asks));

    window.app.prefs.notifications = false;
    window.ask(Message::WindowFocus(false));
    window.claude(done, Waiting, "s-1");
    assert!(notified(&window).is_empty());
}

#[test]
fn an_answer_that_lk_reads_or_that_sleeps_keeps_the_right_mark() {
    use attention::Attention::Finished;
    use lkterm_ipc::AgentEvent::Done;

    let mut window = with_fake_shell("attention-lk");
    let id = window.open_shell("filha");
    window.claude(id, Done, "s-1");
    assert_eq!(window.app.tabs[&id].attention, Some(Finished));

    // The tab falls asleep by itself: the answer is still not seen.
    window
        .app
        .sleep_idle(Instant::now() + std::time::Duration::from_secs(3600));
    assert_eq!(window.state(id), NodeState::Sleeping);
    assert_eq!(window.app.tabs[&id].attention, Some(Finished));

    // Another Claude reads it.
    window.lk(Request::Read { id, lines: None });
    assert_eq!(window.app.tabs[&id].attention, None);
}

#[test]
fn the_search_marks_the_text_and_goes_through_it() {
    use iced_term::{Found, Step};

    let mut window = with_fake_shell("search");
    let id = window.open_shell("logs");
    window.ask(Message::Select(id));
    window.lk(Request::Send {
        id,
        text: "printf 'ZEBRA um\\nnada\\nzebra dois\\n'; seq 1 100; echo fim-$((1+1))\n"
            .to_string(),
    });
    window.wait_for(id, "fim-2");

    window.ask(Message::Search(search::Message::Open));
    assert!(window.has_focus(view::search::field()));
    window.step(simulator::typewrite("zebra").collect());
    let found = |window: &Window| window.app.search.as_ref().unwrap().found;
    // The line that the shell got has the two words too.
    let total = found(&window).total;
    assert!(total >= 2, "{total}");
    assert_eq!(
        found(&window),
        Found {
            current: total,
            total
        }
    );
    assert_eq!(window.app.tabs[&id].term.selection(), "zebra");
    window.picture("search");

    let press = |window: &mut Window, key, modifiers, status| {
        if let Some(message) = search::events(named(key, modifiers), status, window::Id::unique()) {
            window.ask(message);
        }
    };
    let none = keyboard::Modifiers::empty();
    press(&mut window, Named::Enter, none, event::Status::Ignored);
    assert_eq!(found(&window).current, total - 1);
    assert_eq!(window.app.tabs[&id].term.selection(), "ZEBRA");
    press(
        &mut window,
        Named::Enter,
        keyboard::Modifiers::SHIFT,
        event::Status::Ignored,
    );
    assert_eq!(found(&window).current, total);
    // Enter in the terminal is for its program.
    press(&mut window, Named::Enter, none, event::Status::Captured);
    assert_eq!(found(&window).current, total);
    // New output does not lose the place.
    window.lk(Request::Send {
        id,
        text: "seq 1 50; echo mais-$((1+1))\n".to_string(),
    });
    window.wait_for(id, "mais-2");
    window.ask(Message::Search(search::Message::Step(Step::Up)));
    assert_eq!(found(&window).current, total - 1);

    press(&mut window, Named::Escape, none, event::Status::Captured);
    assert!(window.app.search.is_none());
    assert_eq!(window.keys(), [Keys::Terminal(id)]);
}

#[test]
fn the_palette_goes_to_a_tab_and_runs_an_action() {
    let mut window = Window::with_tabs(&["um", "servidor", "banco"]);
    let first = window.app.active.unwrap();
    let none = keyboard::Modifiers::empty();
    let press = |window: &mut Window, key| {
        let ignored = event::Status::Ignored;
        let message = palette::events(named(key, none), ignored, window::Id::unique());
        window.ask(message.unwrap());
    };

    window.ask(Message::Palette(palette::Message::Toggle));
    assert!(window.has_focus(view::palette::field()));
    // The first line is the first of the other tabs.
    press(&mut window, Named::ArrowDown);
    window.picture("palette");
    press(&mut window, Named::Enter);
    assert_eq!(window.title(window.app.active.unwrap()), "banco");
    assert!(window.app.palette.is_none());

    window.ask(Message::Palette(palette::Message::Toggle));
    window.step(simulator::typewrite("renom").collect());
    assert!(window.shows("Renomear a aba"));
    press(&mut window, Named::Enter);
    assert_eq!(window.keys(), [Keys::Field]);
    window.ask(Message::Cancel);

    // A press on a line works too. Escape gives the keys back.
    window.ask(Message::Palette(palette::Message::Toggle));
    window.step(simulator::typewrite("um").collect());
    window.ask(Message::Palette(palette::Message::Run(Some(0))));
    window.ask(Message::Palette(palette::Message::Toggle));
    assert_eq!(window.app.active, Some(first));
    press(&mut window, Named::Escape);
    assert_eq!(window.keys(), [Keys::Terminal(first)]);
    // So does another action of the window.
    window.ask(Message::Palette(palette::Message::Toggle));
    window.ask(Message::Zoom(Zoom::In));
    assert_eq!(window.keys(), [Keys::Terminal(first)]);
}

#[test]
fn a_closed_tab_opens_again_with_its_children_and_its_claude() {
    use lkterm_ipc::AgentEvent::Done;

    let mut window = with_fake_shell("reopen");
    let mother = window.open_shell("mae");
    let child = window
        .app
        .open(
            Some(mother),
            0,
            window.app.profiles[0].launch(&[], Some("/tmp")),
            Some("filha".to_string()),
            false,
        )
        .unwrap();
    window.wait_for(child, "started:");
    window.claude(child, Done, "s-9");

    window.ask(Message::Close(child));
    window.ask(Message::Close(mother));
    assert_eq!(window.tree().len(), 1);

    window.ask(Message::Reopen);
    let mother = window.app.active.unwrap();
    assert_eq!(window.title(mother), "mae");
    window.ask(Message::Reopen);
    let child = window.app.active.unwrap();
    assert_eq!(window.title(child), "filha");
    // Its mother has another number now, and it finds her.
    assert_eq!(window.app.tree.parent(child), Some(mother));
    window.wait_for(child, "started:-c claude --resume s-9;");

    // Closed together, they come back together.
    window.ask(Message::Close(mother));
    window.ask(Message::Reopen);
    assert_eq!(window.tree().len(), 3);
    let mother = window.app.active.unwrap();
    assert!(window.app.tree.has_children(mother));
    assert_eq!(window.keys(), [Keys::Terminal(mother)]);

    // `lk close` is not the user, and there is nothing more to open.
    window.lk(Request::Close { id: mother });
    window.ask(Message::Reopen);
    assert_eq!(window.tree().len(), 1);
}

#[test]
fn a_path_in_a_tab_gives_the_address_of_its_file() {
    let dir = std::env::temp_dir().join(format!("lkterm-test-links-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/a b.rs"), "").unwrap();
    std::fs::write(dir.join("src/app.rs"), "").unwrap();
    let dir = dir.to_string_lossy().into_owned();

    let mut window = Window::with_tabs(&["um"]);
    let launch = window.app.profiles[0].launch(&[], Some(&dir));
    let id = window.app.open(None, 0, launch, None, false).unwrap();

    assert_eq!(
        window.app.file_url(id, "src/app.rs:120:5"),
        Some(format!("vscode://file{dir}/src/app.rs:120:5"))
    );
    assert_eq!(window.app.file_url(id, "src/nada.rs:1"), None);
    // A directory is not a file.
    assert_eq!(window.app.file_url(id, "./src"), None);
}

#[test]
fn the_menu_copies_the_text_that_a_program_selected() {
    use iced_term::{AlacrittyEvent, BackendCommand, ClipboardType, MouseButton};

    let mut window = Window::with_tabs(&["um"]);
    let id = window.app.active.unwrap();
    let copy = |window: &Window| window.app.tabs[&id].copy_text();
    let event = |command| Message::Terminal(iced_term::Event::BackendCall(id, command));
    assert_eq!(copy(&window), None);

    let store = AlacrittyEvent::ClipboardStore(ClipboardType::Clipboard, "texto".to_string());
    window.ask(event(BackendCommand::ProcessAlacrittyEvent(store)));
    assert_eq!(copy(&window).as_deref(), Some("texto"));

    // The next click of the program ends its selection.
    window.ask(event(BackendCommand::MouseReport(
        MouseButton::LeftButton,
        keyboard::Modifiers::empty(),
        iced_term::AlacrittyPoint::default(),
        true,
    )));
    assert_eq!(copy(&window), None);
}
