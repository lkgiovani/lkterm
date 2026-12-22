//! The keyboard shortcuts of the window, and how the terminal is kept from
//! using the same keys.

use iced::keyboard::{self, Key, Modifiers, key, key::Named};
use iced::{event, window};
use iced_term::TermMode;
use iced_term::bindings::{Binding, BindingAction, InputKind};

use super::{Message, palette, search, settings};
use crate::data::shell::profile::SHORTCUTS as PROFILE_SHORTCUTS;
use crate::data::system::prefs::Zoom;
use crate::data::tabs::split::Side;

/// All tab shortcuts use these modifiers, and no other.
const SHORTCUT_MODIFIERS: Modifiers = Modifiers::CTRL.union(Modifiers::SHIFT);
/// The keys that change the zoom, pressed with Ctrl. Shift may be held too:
/// on many keyboards "+" needs it.
const ZOOM_KEYS: [&str; 5] = ["+", "=", "-", "_", "0"];
/// The key that opens the settings page, pressed with Ctrl.
const SETTINGS_KEY: &str = ",";

/// The digit keys, by their position on the keyboard. Ctrl+Shift+<digit>
/// opens a tab with the profile of that number.
const DIGITS: [key::Code; PROFILE_SHORTCUTS] = [
    key::Code::Digit1,
    key::Code::Digit2,
    key::Code::Digit3,
    key::Code::Digit4,
    key::Code::Digit5,
    key::Code::Digit6,
    key::Code::Digit7,
    key::Code::Digit8,
    key::Code::Digit9,
];

/// The tab shortcuts with a letter or an arrow: a key, pressed with
/// Ctrl+Shift, and what it does.
fn shortcuts() -> [(InputKind, Message); 15] {
    let letter = |letter: &str| InputKind::Char(letter.to_string());
    let new = |child| Message::New {
        profile: None,
        child,
    };
    // A new child of the tab on screen, beside it or below it.
    let split = |side| Message::Split { tab: None, side };
    // The tab on screen, up or down among the tabs with the same parent.
    let shift = |step| Message::Shift { tab: None, step };

    [
        (letter("t"), new(false)),
        (letter("n"), new(true)),
        (letter("w"), Message::CloseActive),
        (letter("e"), split(Side::Right)),
        (letter("o"), split(Side::Below)),
        (letter("r"), Message::Rename(None)),
        (letter("m"), Message::Move(None)),
        (letter("a"), Message::NextAttention),
        (letter("z"), Message::Reopen),
        (letter("f"), Message::Search(search::Message::Open)),
        (letter("p"), Message::Palette(palette::Message::Toggle)),
        (InputKind::KeyCode(Named::ArrowDown), Message::SelectNext),
        (InputKind::KeyCode(Named::ArrowUp), Message::SelectPrevious),
        (InputKind::KeyCode(Named::PageDown), shift(1)),
        (InputKind::KeyCode(Named::PageUp), shift(-1)),
    ]
}

/// Bindings that keep the shortcut keys away from the program in the tab.
/// Without them the terminal sends control characters for some of the keys.
pub(super) fn reserved_bindings() -> Vec<(Binding<InputKind>, BindingAction)> {
    let digits = (1..=PROFILE_SHORTCUTS).map(|digit| InputKind::Char(digit.to_string()));
    let tab_keys = shortcuts()
        .into_iter()
        .map(|(target, _)| target)
        .chain(digits)
        .map(|target| (target, SHORTCUT_MODIFIERS));
    let zoom_keys = ZOOM_KEYS.iter().flat_map(|key| {
        [Modifiers::CTRL, SHORTCUT_MODIFIERS]
            .map(|modifiers| (InputKind::Char(key.to_string()), modifiers))
    });

    let settings_key = (InputKind::Char(SETTINGS_KEY.to_string()), Modifiers::CTRL);

    tab_keys
        .chain(zoom_keys)
        .chain([settings_key])
        .map(|(target, modifiers)| {
            let binding = Binding {
                target,
                modifiers,
                terminal_mode_include: TermMode::empty(),
                terminal_mode_exclude: TermMode::empty(),
            };
            (binding, BindingAction::Reserved)
        })
        .collect()
}

/// Ctrl with "+" or "=" zooms in, with "-" zooms out, with "0" goes back
/// to the normal size.
fn zoom_key(key: &Key, modifiers: Modifiers) -> Option<Zoom> {
    if modifiers != Modifiers::CTRL && modifiers != SHORTCUT_MODIFIERS {
        return None;
    }
    let Key::Character(character) = key else {
        return None;
    };

    match character.as_str() {
        "+" | "=" => Some(Zoom::In),
        "-" | "_" => Some(Zoom::Out),
        "0" => Some(Zoom::Reset),
        _ => None,
    }
}

/// Maps a key press to a tab shortcut. It sees every key press of the
/// window, also the ones the terminal used.
pub(super) fn shortcut(
    event: iced::Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        physical_key,
        modifiers,
        ..
    }) = event
    else {
        return None;
    };

    // With Shift held, a digit key gives a symbol, and which one depends on
    // the keyboard layout. The position of the key does not change.
    if modifiers == SHORTCUT_MODIFIERS
        && let key::Physical::Code(code) = physical_key
        && let Some(profile) = DIGITS.iter().position(|digit| *digit == code)
    {
        return Some(Message::New {
            profile: Some(profile),
            child: false,
        });
    }
    if let Some(zoom) = zoom_key(&key, modifiers) {
        return Some(Message::Zoom(zoom));
    }
    if modifiers == Modifiers::CTRL
        && matches!(&key, Key::Character(character) if character.as_str() == SETTINGS_KEY)
    {
        return Some(Message::Settings(settings::Message::Toggle));
    }
    if modifiers != SHORTCUT_MODIFIERS {
        return None;
    }

    // With Shift held, a letter arrives in upper case.
    let pressed = match key {
        Key::Character(character) => InputKind::Char(character.to_ascii_lowercase()),
        Key::Named(named) => InputKind::KeyCode(named),
        Key::Unidentified => return None,
    };

    shortcuts()
        .into_iter()
        .find(|(target, _)| *target == pressed)
        .map(|(_, message)| message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::Location;

    fn press(key: Key, modifiers: Modifiers) -> Option<Message> {
        let unknown = key::Physical::Unidentified(key::NativeCode::Unidentified);

        press_at(key, unknown, modifiers)
    }

    fn press_at(key: Key, physical_key: key::Physical, modifiers: Modifiers) -> Option<Message> {
        let event = iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key,
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        });

        shortcut(event, event::Status::Captured, window::Id::unique())
    }

    #[test]
    fn shortcuts_need_ctrl_and_shift_and_nothing_else() {
        let t = || Key::Character("T".into());

        assert!(matches!(
            press(t(), SHORTCUT_MODIFIERS),
            Some(Message::New {
                profile: None,
                child: false
            })
        ));
        assert!(matches!(
            press(Key::Character("n".into()), SHORTCUT_MODIFIERS),
            Some(Message::New {
                profile: None,
                child: true
            })
        ));
        assert!(matches!(
            press(Key::Named(Named::ArrowUp), SHORTCUT_MODIFIERS),
            Some(Message::SelectPrevious)
        ));
        assert!(matches!(
            press(Key::Character("E".into()), SHORTCUT_MODIFIERS),
            Some(Message::Split {
                tab: None,
                side: Side::Right
            })
        ));
        assert!(matches!(
            press(Key::Character("O".into()), SHORTCUT_MODIFIERS),
            Some(Message::Split {
                tab: None,
                side: Side::Below
            })
        ));
        assert!(matches!(
            press(Key::Character("R".into()), SHORTCUT_MODIFIERS),
            Some(Message::Rename(None))
        ));
        assert!(matches!(
            press(Key::Character("M".into()), SHORTCUT_MODIFIERS),
            Some(Message::Move(None))
        ));
        assert!(matches!(
            press(Key::Named(Named::PageUp), SHORTCUT_MODIFIERS),
            Some(Message::Shift {
                tab: None,
                step: -1
            })
        ));
        assert!(matches!(
            press(Key::Named(Named::PageDown), SHORTCUT_MODIFIERS),
            Some(Message::Shift { tab: None, step: 1 })
        ));
        assert!(press(t(), Modifiers::CTRL).is_none());
        assert!(press(t(), Modifiers::SHIFT).is_none());
        assert!(press(t(), SHORTCUT_MODIFIERS | Modifiers::ALT).is_none());
        assert!(press(Key::Character("c".into()), SHORTCUT_MODIFIERS).is_none());
    }

    #[test]
    fn a_digit_key_opens_the_profile_of_that_number() {
        // Shift+2 gives "@" on a US keyboard. The position of the key counts.
        let second = key::Physical::Code(key::Code::Digit2);
        let at = || Key::Character("@".into());

        assert!(matches!(
            press_at(at(), second, SHORTCUT_MODIFIERS),
            Some(Message::New {
                profile: Some(1),
                child: false
            })
        ));
        assert!(press_at(at(), second, Modifiers::CTRL).is_none());
        assert!(press(at(), SHORTCUT_MODIFIERS).is_none());
    }

    #[test]
    fn ctrl_with_a_comma_opens_the_settings() {
        let comma = || Key::Character(",".into());

        assert!(matches!(
            press(comma(), Modifiers::CTRL),
            Some(Message::Settings(settings::Message::Toggle))
        ));
        assert!(press(comma(), Modifiers::empty()).is_none());
        assert!(press(comma(), SHORTCUT_MODIFIERS).is_none());
    }

    #[test]
    fn every_shortcut_key_is_taken_from_the_terminal() {
        let reserved = reserved_bindings();

        let expected = shortcuts().len() + PROFILE_SHORTCUTS + ZOOM_KEYS.len() * 2 + 1;
        assert_eq!(reserved.len(), expected);
        assert!(
            reserved
                .iter()
                .all(|(_, action)| *action == BindingAction::Reserved)
        );
    }

    #[test]
    fn ctrl_with_plus_minus_and_zero_changes_the_zoom() {
        let key = |text: &str| Key::Character(text.into());

        assert!(matches!(
            press(key("="), Modifiers::CTRL),
            Some(Message::Zoom(Zoom::In))
        ));
        assert!(matches!(
            press(key("+"), SHORTCUT_MODIFIERS),
            Some(Message::Zoom(Zoom::In))
        ));
        assert!(matches!(
            press(key("-"), Modifiers::CTRL),
            Some(Message::Zoom(Zoom::Out))
        ));
        assert!(matches!(
            press(key("0"), Modifiers::CTRL),
            Some(Message::Zoom(Zoom::Reset))
        ));
        assert!(press(key("="), Modifiers::empty()).is_none());
        assert!(press(key("-"), Modifiers::ALT).is_none());
        assert!(press(key("="), Modifiers::CTRL | Modifiers::ALT).is_none());
    }
}
