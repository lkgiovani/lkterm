// Release builds run without a console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod data;
mod theme;
mod view;
mod widget;

use app::App;
use iced::Size;

fn main() -> iced::Result {
    // The software renderer needs about a quarter of the memory of the GPU one.
    // Set ICED_BACKEND=wgpu to use the GPU.
    if std::env::var_os("ICED_BACKEND").is_none() {
        // SAFETY: no other thread exists yet.
        unsafe { std::env::set_var("ICED_BACKEND", "tiny-skia") };
    }

    // The zoom scales the window too. Divide by it, so the window opens
    // with the same size on screen for every zoom.
    let zoom = data::prefs::Prefs::load().zoom;
    let window = Size::new(1280.0 / zoom, 720.0 / zoom);

    let result = iced::application(App::new, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .scale_factor(App::scale_factor)
        .default_font(theme::font())
        .window_size(window)
        .subscription(App::subscription)
        .run();
    app::notify::clear();

    result
}
