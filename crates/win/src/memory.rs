use std::ffi::c_void;

use memdiff_core::model::{Section, Snapshot};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
};

use crate::process::{Error, Handle, last_error, modules, refuse_anti_cheat};

const PAGE: usize = 0x1000;
const EXECUTABLE: u32 = 0x2000_0000;

fn read(process: &Handle, address: u64, buffer: &mut [u8]) -> bool {
    let mut done = 0;
    let ok = unsafe {
        ReadProcessMemory(
            process.0,
            address as *const c_void,
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            &mut done,
        )
    };
    ok != 0 && done == buffer.len()
}

fn number<const N: usize>(data: &[u8], at: usize) -> Result<[u8; N], Error> {
    data.get(at..at + N)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(Error::InvalidImage)
}

fn executable_sections(header: &[u8]) -> Result<Vec<(u32, u32)>, Error> {
    let pe = u32::from_le_bytes(number(header, 0x3C)?) as usize;
    if number::<4>(header, pe)? != *b"PE\0\0" {
        return Err(Error::InvalidImage);
    }
    let count = u16::from_le_bytes(number(header, pe + 6)?) as usize;
    let optional = u16::from_le_bytes(number(header, pe + 20)?) as usize;
    let mut found = Vec::new();
    for index in 0..count {
        let at = pe + 24 + optional + index * 40;
        let size = u32::from_le_bytes(number(header, at + 8)?);
        let rva = u32::from_le_bytes(number(header, at + 12)?);
        let flags = u32::from_le_bytes(number(header, at + 36)?);
        if flags & EXECUTABLE != 0 && size > 0 {
            found.push((rva, size));
        }
    }
    Ok(found)
}

pub fn peek(pid: u32, address: u64, length: usize) -> Option<Vec<u8>> {
    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ;
    let raw = unsafe { OpenProcess(access, 0, pid) };
    if raw.is_null() {
        return None;
    }
    let process = Handle(raw);
    let room = PAGE - (address % PAGE as u64) as usize;
    [length, length.min(room)].into_iter().find_map(|size| {
        let mut data = vec![0; size];
        read(&process, address, &mut data).then_some(data)
    })
}

pub fn snapshot(pid: u32, module: &str) -> Result<Snapshot, Error> {
    let list = modules(pid)?;
    refuse_anti_cheat(&list)?;
    let target = list
        .iter()
        .find(|m| m.name.eq_ignore_ascii_case(module))
        .ok_or(Error::ModuleNotFound)?;

    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ;
    let raw = unsafe { OpenProcess(access, 0, pid) };
    if raw.is_null() {
        return Err(last_error());
    }
    let process = Handle(raw);

    let mut header = vec![0; PAGE];
    if !read(&process, target.base, &mut header) {
        return Err(Error::ReadFailed(0));
    }

    let mut sections = Vec::new();
    for (rva, size) in executable_sections(&header)? {
        if u64::from(rva) + u64::from(size) > u64::from(target.size) {
            return Err(Error::InvalidImage);
        }
        let mut data = vec![0; size as usize];
        for (index, chunk) in data.chunks_mut(PAGE).enumerate() {
            let offset = rva + (index * PAGE) as u32;
            if !read(&process, target.base + u64::from(offset), chunk) {
                return Err(Error::ReadFailed(offset));
            }
        }
        sections.push(Section { rva, data });
    }

    Ok(Snapshot {
        pid,
        base: target.base,
        module: target.name.clone(),
        sections,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::windowed;
    use memdiff_core::diff::diff;

    #[test]
    fn snapshots_own_process() {
        let pid = std::process::id();
        let exe = modules(pid).unwrap()[0].name.clone();
        let first = snapshot(pid, &exe).unwrap();
        let second = snapshot(pid, &exe).unwrap();
        assert!(!first.sections.is_empty());
        assert_eq!(diff(&first, &second), Ok(Vec::new()));
    }

    #[test]
    fn lists_windows() {
        for process in windowed() {
            println!("{:>6}  {}", process.pid, process.title);
        }
    }
}