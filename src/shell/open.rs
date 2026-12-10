use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_INVOKEIDLIST, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

/// Open a file with the program Windows has chosen for it.
pub fn open(path: &Path) -> windows::core::Result<()> {
    // No Windows error box: the caller shows its own message, and tests must never wait on a click.
    run(path, PCWSTR::null(), SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI)
}

/// Show the Windows Properties dialog. Wired to Alt+Enter in task 7.2.
#[allow(dead_code)]
pub fn properties(path: &Path) -> windows::core::Result<()> {
    // The dialog belongs to this process, so the call must not return before it is up.
    run(path, w!("properties"), SEE_MASK_INVOKEIDLIST | SEE_MASK_NOASYNC)
}

fn run(path: &Path, verb: PCWSTR, mask: u32) -> windows::core::Result<()> {
    // Windows wants UTF-16 with a zero at the end.
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: mask,
        lpVerb: verb,
        lpFile: PCWSTR(wide.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `info` is fully set up, and `wide` and the verb outlive the call.
    unsafe { ShellExecuteExW(&mut info) }
}

#[cfg(test)]
mod tests {
    use super::open;
    use std::path::Path;

    #[test]
    fn missing_file_is_an_error_not_a_crash() {
        assert!(open(Path::new("C:\\definitely\\not\\here.txt")).is_err());
    }
}
