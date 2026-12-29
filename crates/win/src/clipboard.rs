use std::ptr::copy_nonoverlapping;

use windows_sys::Win32::Foundation::GlobalFree;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const UNICODE_TEXT: u32 = 13;

pub fn set(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(GetForegroundWindow()) == 0 {
            return false;
        }
        let mut done = false;
        let memory = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
        if !memory.is_null() {
            let target = GlobalLock(memory).cast::<u16>();
            if !target.is_null() {
                copy_nonoverlapping(wide.as_ptr(), target, wide.len());
                GlobalUnlock(memory);
                done = EmptyClipboard() != 0
                    && !SetClipboardData(UNICODE_TEXT, memory).is_null();
            }
            if !done {
                GlobalFree(memory);
            }
        }
        CloseClipboard();
        done
    }
}