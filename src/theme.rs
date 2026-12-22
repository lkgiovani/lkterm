//! Terminal colors of the VS Code theme "Midnight Purple 2077"
//! (extension `cybersamurai.midnight-purple-2077`).

use iced::{Color, Font, color};
use iced_term::ColorPalette;

/// The font of the terminal and of the window. It must be installed.
pub const FONT_FAMILY: &str = "FiraCode Nerd Font";

pub fn font() -> Font {
    Font::with_name(FONT_FAMILY)
}

/// Colors of the window around the terminal, from the same VS Code theme.
pub mod ui {
    use super::{Color, color};

    pub const BACKGROUND: Color = color!(0x130b1e);
    pub const TEXT: Color = color!(0xf4f4f4);
    pub const TEXT_DIM: Color = color!(0xf4f4f4, 0.55);
    pub const BORDER: Color = color!(0x342d3e);
    /// `tab.inactiveBackground`: a tab under the mouse.
    pub const HOVER: Color = color!(0x27163c);
    /// `tab.activeBackground`: the tab on screen.
    pub const ACTIVE: Color = color!(0x442768);
    /// `editorCursor.foreground`.
    pub const ACCENT: Color = color!(0xc200fb);
    pub const PURPLE: Color = color!(0x613795);
    pub const GREEN: Color = color!(0x23d18b);
    pub const RED: Color = color!(0xf14c4c);
    /// `terminal.ansiYellow`: something waits for the user.
    pub const YELLOW: Color = color!(0xe5e510);
    pub const GRAY: Color = color!(0x8a8a8a);
}

const FOREGROUND: &str = "#f4f4f4";
const BACKGROUND: &str = "#130b1e";

const BLACK: &str = "#000000";
const RED: &str = "#cd3131";
const GREEN: &str = "#0dbc79";
const YELLOW: &str = "#e5e510";
const BLUE: &str = "#2472c8";
const MAGENTA: &str = "#bc3fbc";
const CYAN: &str = "#11a8cd";
const WHITE: &str = "#e5e5e5";

pub fn midnight_purple() -> ColorPalette {
    ColorPalette {
        foreground: FOREGROUND.to_string(),
        background: BACKGROUND.to_string(),
        black: BLACK.to_string(),
        red: RED.to_string(),
        green: GREEN.to_string(),
        yellow: YELLOW.to_string(),
        blue: BLUE.to_string(),
        magenta: MAGENTA.to_string(),
        cyan: CYAN.to_string(),
        white: WHITE.to_string(),
        bright_black: "#666666".to_string(),
        bright_red: "#f14c4c".to_string(),
        bright_green: "#23d18b".to_string(),
        bright_yellow: "#f5f543".to_string(),
        bright_blue: "#3b8eea".to_string(),
        bright_magenta: "#d670d6".to_string(),
        bright_cyan: "#29b8db".to_string(),
        bright_white: "#e5e5e5".to_string(),
        bright_foreground: None,
        dim_foreground: dim(FOREGROUND),
        dim_black: dim(BLACK),
        dim_red: dim(RED),
        dim_green: dim(GREEN),
        dim_yellow: dim(YELLOW),
        dim_blue: dim(BLUE),
        dim_magenta: dim(MAGENTA),
        dim_cyan: dim(CYAN),
        dim_white: dim(WHITE),
    }
}

/// The theme has no dim colors. Use two thirds of the normal color.
fn dim(hex: &str) -> String {
    let rgb = u32::from_str_radix(&hex[1..], 16).expect("valid hex color");
    let channel = |shift: u32| ((rgb >> shift) & 0xff) * 2 / 3;

    format!("#{:02x}{:02x}{:02x}", channel(16), channel(8), channel(0))
}

#[cfg(test)]
mod tests {
    use super::dim;

    #[test]
    fn dim_scales_each_channel() {
        assert_eq!(dim("#000000"), "#000000");
        assert_eq!(dim("#ff9900"), "#aa6600");
    }
}
