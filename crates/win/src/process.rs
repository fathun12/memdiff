use std::mem::{size_of, zeroed};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_BAD_LENGTH, GetLastError, HANDLE, HWND,
    INVALID_HANDLE_VALUE, LPARAM,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, PROCESSENTRY32W,
    Process32FirstW, Process32NextW, TH32CS_SNAPMODULE, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
};
use windows_sys::core::BOOL;

const ANTI_CHEAT: [&str; 4] = ["easyanticheat", "beclient", "beservice", "battleye"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    AccessDenied,
    ProcessGone,
    ModuleNotFound,
    InvalidImage,
    ReadFailed(u32),
    AntiCheat(String),
}

#[derive(Debug, Clone)]
pub struct Process {
    pub pid: u32,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct Module {
    pub name: String,
    pub base: u64,
    pub size: u32,
}

pub(crate) struct Handle(pub(crate) HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn wide(text: &[u16]) -> String {
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

pub(crate) fn last_error() -> Error {
    match unsafe { GetLastError() } {
        ERROR_ACCESS_DENIED => Error::AccessDenied,
        _ => Error::ProcessGone,
    }
}

fn toolhelp(flags: u32, pid: u32) -> Result<Handle, Error> {
    loop {
        let handle = unsafe { CreateToolhelp32Snapshot(flags, pid) };
        if handle != INVALID_HANDLE_VALUE {
            return Ok(Handle(handle));
        }
        if unsafe { GetLastError() } != ERROR_BAD_LENGTH {
            return Err(last_error());
        }
    }
}

unsafe extern "system" fn collect(window: HWND, param: LPARAM) -> BOOL {
    let list = unsafe { &mut *(param as *mut Vec<Process>) };
    let mut title = [0u16; 256];
    let mut pid = 0;
    unsafe {
        if IsWindowVisible(window) == 0 {
            return 1;
        }
        GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
        GetWindowThreadProcessId(window, &mut pid);
    }
    let title = wide(&title);
    if !title.is_empty() && !list.iter().any(|p| p.pid == pid) {
        list.push(Process { pid, title });
    }
    1
}

pub fn windowed() -> Vec<Process> {
    let mut list: Vec<Process> = Vec::new();
    unsafe { EnumWindows(Some(collect), &mut list as *mut _ as LPARAM) };
    list.sort_by_key(|p| p.title.to_lowercase());
    list
}

pub fn modules(pid: u32) -> Result<Vec<Module>, Error> {
    let snapshot = toolhelp(TH32CS_SNAPMODULE, pid)?;
    let mut entry: MODULEENTRY32W = unsafe { zeroed() };
    entry.dwSize = size_of::<MODULEENTRY32W>() as u32;
    let mut list = Vec::new();
    let mut more = unsafe { Module32FirstW(snapshot.0, &mut entry) };
    while more != 0 {
        list.push(Module {
            name: wide(&entry.szModule),
            base: entry.modBaseAddr as u64,
            size: entry.modBaseSize,
        });
        more = unsafe { Module32NextW(snapshot.0, &mut entry) };
    }
    Ok(list)
}

fn process_names() -> Result<Vec<String>, Error> {
    let snapshot = toolhelp(TH32CS_SNAPPROCESS, 0)?;
    let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut list = Vec::new();
    let mut more = unsafe { Process32FirstW(snapshot.0, &mut entry) };
    while more != 0 {
        list.push(wide(&entry.szExeFile));
        more = unsafe { Process32NextW(snapshot.0, &mut entry) };
    }
    Ok(list)
}

pub(crate) fn refuse_anti_cheat(modules: &[Module]) -> Result<(), Error> {
    let running = process_names()?;
    let found = modules
        .iter()
        .map(|m| &m.name)
        .chain(&running)
        .find(|name| {
            let name = name.to_lowercase();
            ANTI_CHEAT.iter().any(|mark| name.contains(mark))
        });
    match found {
        Some(name) => Err(Error::AntiCheat(name.clone())),
        None => Ok(()),
    }
}