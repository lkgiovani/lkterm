//! The text and the files of a tab, the search and the palette.

use super::*;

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
