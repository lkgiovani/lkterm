//! The icon of the window.
//!
//! The icon is inside `lkterm.exe`: `build.rs` puts it there, from
//! `assets/lkterm.rc`. Windows shows the icon of a window in its title bar
//! and in the taskbar, and a window starts without one. So take the icon
//! from the program and give it to the window.

use iced::{Task, window};

/// The number of the icon in `assets/lkterm.rc`.
#[cfg(any(windows, test))]
const ICON: usize = 1;

/// Gives the icon of the program to this window. On another system than
/// Windows this does nothing.
pub fn set<Message: Send + 'static>(id: window::Id) -> Task<Message> {
    window::run(id, apply).discard()
}

#[cfg(windows)]
fn apply(window: &dyn window::Window) {
    use window::raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, SM_CXICON, SM_CXSMICON,
        SendMessageW, WM_SETICON,
    };

    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd = handle.hwnd.get() as *mut std::ffi::c_void;

    // SAFETY: `hwnd` is the handle of a window that exists: iced calls this
    // function on the thread of the window, with the window borrowed. A null
    // name gives the handle of this program. Windows takes a small number in
    // place of a resource name. The icons are never freed: the window uses
    // them until the process ends.
    unsafe {
        let program = GetModuleHandleW(std::ptr::null());
        let dpi = GetDpiForWindow(hwnd);

        // The small one is for the title bar, the big one for the taskbar.
        // The .ico file has a picture for each size, so ask for the exact one.
        for (kind, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let size = GetSystemMetricsForDpi(metric, dpi);
            let icon = LoadImageW(
                program,
                ICON as *const u16,
                IMAGE_ICON,
                size,
                size,
                LR_DEFAULTCOLOR,
            );
            // A program without the resource keeps the icon of Windows.
            if !icon.is_null() {
                SendMessageW(hwnd, WM_SETICON, kind as usize, icon as isize);
            }
        }
    }
}

#[cfg(not(windows))]
fn apply(_window: &dyn window::Window) {}

#[cfg(test)]
mod tests {
    use super::ICON;

    #[test]
    fn the_resource_file_gives_this_number_to_the_icon() {
        let resources = include_str!("../../assets/lkterm.rc");
        let line = format!("{ICON} ICON \"icon.ico\"");

        assert!(resources.lines().any(|found| found == line));
    }
}
