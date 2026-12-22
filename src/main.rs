// Release builds run without a console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod data;
mod theme;
mod view;
mod widget;

use iced::{Size, window};

use app::App;

fn main() -> iced::Result {
    // The software renderer needs about a quarter of the memory of the GPU one.
    // Set ICED_BACKEND=wgpu to use the GPU.
    if std::env::var_os("ICED_BACKEND").is_none() {
        // SAFETY: no other thread exists yet.
        unsafe { std::env::set_var("ICED_BACKEND", "tiny-skia") };
    }

    // The zoom scales the window too. Divide by it, so the window opens
    // with the same size on screen for every zoom.
    let zoom = data::system::prefs::Prefs::load().zoom;
    let window = window::Settings {
        size: Size::new(1280.0 / zoom, 720.0 / zoom),
        platform_specific: platform(),
        ..window::Settings::default()
    };

    let result = iced::application(App::new, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .scale_factor(App::scale_factor)
        .default_font(theme::font())
        .window(window)
        .subscription(App::subscription)
        .run();
    app::notify::clear();

    result
}

/// On Linux, the desktop finds the name and the icon of a window by its
/// id: the name of `packaging/linux/lkterm.desktop`.
#[cfg(target_os = "linux")]
fn platform() -> window::settings::PlatformSpecific {
    window::settings::PlatformSpecific {
        application_id: "lkterm".to_string(),
        ..Default::default()
    }
}

#[cfg(not(target_os = "linux"))]
fn platform() -> window::settings::PlatformSpecific {
    Default::default()
}
