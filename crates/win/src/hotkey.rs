use std::mem::zeroed;
use std::ptr::null_mut;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use memdiff_core::settings::Hotkey;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey, VK_F1,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_HOTKEY, WM_QUIT,
};

pub struct Listener {
    thread: u32,
    worker: Option<JoinHandle<()>>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        if unsafe { PostThreadMessageW(self.thread, WM_QUIT, 0, 0) } != 0
            && let Some(worker) = self.worker.take()
        {
            let _ = worker.join();
        }
    }
}

pub fn listen(
    hotkeys: [Hotkey; 3],
    pressed: impl Fn(usize) + Send + 'static,
) -> Option<(Listener, bool)> {
    let (ready, started) = mpsc::channel();
    let worker = thread::spawn(move || {
        let mut message: MSG = unsafe { zeroed() };
        unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE) };
        let mut failed = false;
        for (id, hotkey) in hotkeys.iter().enumerate() {
            let modifiers = match hotkey.modifiers {
                1 => MOD_CONTROL | MOD_SHIFT,
                2 => MOD_ALT | MOD_SHIFT,
                _ => MOD_CONTROL | MOD_ALT,
            };
            let key = u32::from(VK_F1) + u32::from(hotkey.key);
            let done =
                unsafe { RegisterHotKey(null_mut(), id as i32, modifiers | MOD_NOREPEAT, key) };
            failed |= done == 0;
        }
        let _ = ready.send((unsafe { GetCurrentThreadId() }, failed));
        while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
            if message.message == WM_HOTKEY {
                pressed(message.wParam);
            }
        }
        for id in 0..hotkeys.len() {
            unsafe { UnregisterHotKey(null_mut(), id as i32) };
        }
    });
    let (thread, failed) = started.recv().ok()?;
    let listener = Listener {
        thread,
        worker: Some(worker),
    };
    Some((listener, failed))
}