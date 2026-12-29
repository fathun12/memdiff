use std::ffi::c_void;
use std::mem::zeroed;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT,
    HTTOP, HTTOPLEFT, HTTOPRIGHT, IsZoomed, NCCALCSIZE_PARAMS, SM_CXPADDEDBORDER, SM_CXSIZEFRAME,
    SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, WM_NCCALCSIZE,
    WM_NCHITTEST,
};

const BORDER: i32 = 6;
const TITLE_HEIGHT: i32 = 40;
const LEFT_CONTROLS: i32 = 52;
const RIGHT_CONTROLS: i32 = 138;

pub fn frameless(handle: isize) {
    let window = handle as *mut c_void;
    let flags = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER;
    unsafe {
        SetWindowSubclass(window, Some(procedure), 1, 0);
        SetWindowPos(window, std::ptr::null_mut(), 0, 0, 0, 0, flags);
        let corner = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const corner).cast(),
            size_of_val(&corner) as u32,
        );
    }
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match message {
        WM_NCCALCSIZE if wparam != 0 => {
            if unsafe { IsZoomed(window) } != 0 {
                let params = unsafe { &mut *(lparam as *mut NCCALCSIZE_PARAMS) };
                unsafe { inset_maximized(window, &mut params.rgrc[0]) };
            }
            0
        }
        WM_NCHITTEST => unsafe { hit_test(window, lparam) as LRESULT },
        _ => unsafe { DefSubclassProc(window, message, wparam, lparam) },
    }
}

unsafe fn inset_maximized(window: HWND, area: &mut RECT) {
    let frame = unsafe {
        let dpi = GetDpiForWindow(window);
        GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    };
    area.left += frame;
    area.top += frame;
    area.right -= frame;
    area.bottom -= frame;
}

unsafe fn hit_test(window: HWND, lparam: LPARAM) -> u32 {
    let x = i32::from(lparam as i16);
    let y = i32::from((lparam >> 16) as i16);
    let mut area: RECT = unsafe { zeroed() };
    let (dpi, zoomed) = unsafe {
        GetWindowRect(window, &mut area);
        (GetDpiForWindow(window) as i32, IsZoomed(window) != 0)
    };
    let scale = |value: i32| value * dpi / 96;

    if !zoomed {
        let border = scale(BORDER);
        let left = x < area.left + border;
        let right = x >= area.right - border;
        let top = y < area.top + border;
        let bottom = y >= area.bottom - border;
        match (left, right, top, bottom) {
            (true, _, true, _) => return HTTOPLEFT,
            (_, true, true, _) => return HTTOPRIGHT,
            (true, _, _, true) => return HTBOTTOMLEFT,
            (_, true, _, true) => return HTBOTTOMRIGHT,
            (true, ..) => return HTLEFT,
            (_, true, ..) => return HTRIGHT,
            (_, _, true, _) => return HTTOP,
            (_, _, _, true) => return HTBOTTOM,
            _ => {}
        }
    }

    let in_title = y < area.top + scale(TITLE_HEIGHT);
    let between = x >= area.left + scale(LEFT_CONTROLS) && x < area.right - scale(RIGHT_CONTROLS);
    if in_title && between {
        HTCAPTION
    } else {
        HTCLIENT
    }
}