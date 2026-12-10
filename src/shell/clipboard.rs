use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::CF_HDROP;
use windows::core::{Error, Result, w};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Copy,
    Move,
}

// Windows' DROPFILES header is 20 bytes: offset of the list, a point, and two flags.
const HEADER: usize = 20;

/// The bytes of a CF_HDROP block: the header, then each path ending in a zero, then one more zero.
fn encode(paths: &[PathBuf]) -> Vec<u8> {
    let mut units: Vec<u16> = Vec::new();
    for p in paths {
        units.extend(p.as_os_str().encode_wide());
        units.push(0);
    }
    units.push(0);
    let mut bytes = vec![0u8; HEADER];
    bytes[0..4].copy_from_slice(&(HEADER as u32).to_le_bytes());
    bytes[16..20].copy_from_slice(&1u32.to_le_bytes()); // fWide: paths are UTF-16
    bytes.extend(units.iter().flat_map(|u| u.to_le_bytes()));
    bytes
}

fn decode(bytes: &[u8]) -> Vec<PathBuf> {
    let Some(start) = bytes
        .get(0..4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    else {
        return Vec::new();
    };
    let wide = bytes.get(16..20).is_some_and(|b| b != [0, 0, 0, 0]);
    if !wide || start > bytes.len() {
        return Vec::new();
    }
    let units: Vec<u16> = bytes[start..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    units
        .split(|u| *u == 0)
        .take_while(|s| !s.is_empty())
        .map(|s| PathBuf::from(OsString::from_wide(s)))
        .collect()
}

fn effect_format() -> u32 {
    // SAFETY: the name is a constant zero-ended string.
    unsafe { RegisterClipboardFormatW(w!("Preferred DropEffect")) }
}

/// Copies `bytes` into movable global memory, which the clipboard takes over on success.
fn put(format: u32, bytes: &[u8]) -> Result<()> {
    // SAFETY: the block is sized for `bytes`, locked while written, and given to the clipboard,
    // which owns it after SetClipboardData succeeds; on failure it is freed here.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let target = GlobalLock(block).cast::<u8>();
        if target.is_null() {
            let _ = GlobalFree(Some(block));
            return Err(Error::from_thread());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), target, bytes.len());
        let _ = GlobalUnlock(block);
        if let Err(e) = SetClipboardData(format, Some(HANDLE(block.0))) {
            let _ = GlobalFree(Some(block));
            return Err(e);
        }
    }
    Ok(())
}

fn get(format: u32) -> Option<Vec<u8>> {
    // SAFETY: the clipboard is open, so the handle stays valid until it closes; the block is
    // locked while read and only `GlobalSize` bytes are touched.
    unsafe {
        let block = HGLOBAL(GetClipboardData(format).ok()?.0);
        let size = GlobalSize(block);
        let data = GlobalLock(block).cast::<u8>();
        if data.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(data, size).to_vec();
        let _ = GlobalUnlock(block);
        Some(bytes)
    }
}

/// Closes the clipboard when dropped, so every early return leaves it free for other programs.
struct Open;

impl Open {
    fn new() -> Result<Open> {
        // SAFETY: no window owns the clipboard; the matching close is in Drop.
        unsafe { OpenClipboard(None)? };
        Ok(Open)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: only built after OpenClipboard succeeded on this thread.
        let _ = unsafe { CloseClipboard() };
    }
}

pub fn write(paths: &[PathBuf], effect: Effect) -> Result<()> {
    let _open = Open::new()?;
    // SAFETY: the clipboard is open.
    unsafe { EmptyClipboard()? };
    put(u32::from(CF_HDROP.0), &encode(paths))?;
    let code: u32 = if effect == Effect::Move { 2 } else { 5 };
    put(effect_format(), &code.to_le_bytes())
}

/// Empties the clipboard, as Explorer does after a cut is pasted, so a second paste does nothing.
pub fn clear() -> Result<()> {
    let _open = Open::new()?;
    // SAFETY: the clipboard is open.
    unsafe { EmptyClipboard() }
}

/// The files on the clipboard and whether they were copied or cut. Empty when there are none.
pub fn read() -> (Vec<PathBuf>, Effect) {
    let Ok(_open) = Open::new() else {
        return (Vec::new(), Effect::Copy);
    };
    // SAFETY: the clipboard is open.
    if unsafe { IsClipboardFormatAvailable(u32::from(CF_HDROP.0)) }.is_err() {
        return (Vec::new(), Effect::Copy);
    }
    let paths = get(u32::from(CF_HDROP.0))
        .map(|b| decode(&b))
        .unwrap_or_default();
    // Bit 2 is "move"; a missing format means a plain copy.
    let moved = get(effect_format()).is_some_and(|b| b.first().is_some_and(|v| v & 2 != 0));
    (paths, if moved { Effect::Move } else { Effect::Copy })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<PathBuf> {
        vec![
            PathBuf::from("C:\\temp\\a.txt"),
            PathBuf::from("D:\\dossier \u{e9}t\u{e9}\\b c.txt"),
        ]
    }

    #[test]
    fn encoded_list_decodes_to_the_same_paths() {
        assert_eq!(decode(&encode(&sample())), sample());
        assert!(decode(&encode(&[])).is_empty());
    }

    #[test]
    fn garbage_decodes_to_nothing() {
        assert!(decode(&[]).is_empty());
        assert!(decode(&[1, 2, 3]).is_empty());
        assert!(decode(&[0xff; 20]).is_empty());
    }

    #[test]
    #[ignore = "overwrites the real desktop clipboard: cargo test -- --ignored"]
    fn clipboard_round_trip() {
        write(&sample(), Effect::Move).unwrap();
        assert_eq!(read(), (sample(), Effect::Move));
        write(&sample(), Effect::Copy).unwrap();
        assert_eq!(read(), (sample(), Effect::Copy));
        clear().unwrap();
        assert!(
            read().0.is_empty(),
            "a cut that was pasted must not paste again"
        );
    }
}
