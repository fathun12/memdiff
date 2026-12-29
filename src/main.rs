#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::ComponentHandle;

slint::include_modules!();

mod controller;
mod state;

fn attach_frame(window: &slint::Window) -> bool {
    if let Ok(handle) = window.window_handle().window_handle()
        && let RawWindowHandle::Win32(win32) = handle.as_raw()
    {
        memdiff_win::window::frameless(win32.hwnd.get());
        return true;
    }
    false
}

fn main() -> Result<(), slint::PlatformError> {
    let app = App::new()?;
    let weak = app.as_weak();
    controller::connect(&app);

    app.on_minimize({
        let weak = weak.clone();
        move || {
            if let Some(app) = weak.upgrade() {
                app.window().set_minimized(true);
            }
        }
    });
    app.on_toggle_maximize({
        let weak = weak.clone();
        move || {
            if let Some(app) = weak.upgrade() {
                let window = app.window();
                window.set_maximized(!window.is_maximized());
            }
        }
    });
    app.on_close_window(|| {
        let _ = slint::quit_event_loop();
    });

    let watcher = slint::Timer::default();
    watcher.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(100),
        {
            let weak = weak.clone();
            let mut framed = false;
            move || {
                if let Some(app) = weak.upgrade() {
                    if !framed {
                        framed = attach_frame(app.window());
                    }
                    app.set_zoomed(app.window().is_maximized());
                }
            }
        },
    );

    app.show()?;
    slint::run_event_loop()
}