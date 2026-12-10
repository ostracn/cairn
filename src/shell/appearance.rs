use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::{BOOL, PCWSTR, s, w};

/// How the window backdrop is made. Chosen from CAIRN_BACKDROP, else from Windows' Transparency effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    /// Documented DWM acrylic (obeys the Windows setting).
    Dwm,
    /// Undocumented SetWindowCompositionAttribute acrylic.
    Accent,
    /// Transparent swap chain, no system backdrop, stronger tint layers.
    Plain,
    /// Opaque window, solid theme colours.
    Solid,
}

fn parse_backdrop(value: Option<&str>, transparency_on: bool) -> Backdrop {
    match value {
        Some("dwm") => Backdrop::Dwm,
        Some("accent") => Backdrop::Accent,
        Some("plain") => Backdrop::Plain,
        Some("solid") => Backdrop::Solid,
        _ if transparency_on => Backdrop::Dwm,
        _ => Backdrop::Accent,
    }
}

pub fn backdrop() -> Backdrop {
    let on = dword(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("EnableTransparency"));
    parse_backdrop(std::env::var("CAIRN_BACKDROP").ok().as_deref(), on != Some(0))
}

/// What Windows says about colours: dark or light apps, and the user's accent colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Appearance {
    pub dark: bool,
    pub accent: (u8, u8, u8),
}

// Windows' own default blue, used when the registry has no accent.
const DEFAULT_ACCENT: (u8, u8, u8) = (0x00, 0x78, 0xD4);

pub fn read() -> Appearance {
    let apps_light = dword(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"));
    let accent = dword(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor"));
    Appearance { dark: is_dark(apps_light), accent: accent_rgb(accent) }
}

/// Turns on the acrylic backdrop. gpui's own Blurred mode uses the older accent call, which a
/// composition window (no redirection bitmap) does not show, so this asks DWM directly.
/// The window must already have a non-opaque background so gpui's swap chain keeps its alpha.
pub fn apply_backdrop(window: &impl HasWindowHandle, dark: bool, mode: Backdrop) {
    let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) else { return };
    let hwnd = HWND(handle.hwnd.get() as *mut _);
    let dark = i32::from(dark);
    // DWMSBT_TRANSIENTWINDOW is the acrylic backdrop; DWMSBT_NONE (1) leaves it to the accent or to nothing.
    let system_backdrop = if mode == Backdrop::Dwm { 3i32 } else { 1i32 };
    // A -1 margin makes DWM paint its own caption buttons under gpui's; a 1px bottom strip is the smallest
    // extension that should still switch the backdrop on, and it leaves the caption area alone.
    let bottom_strip = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 0, cyBottomHeight: 1 };
    // SAFETY: hwnd is this process's live window; each value outlives its call and the sizes match the types.
    unsafe {
        report("dark mode", DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const i32 as *const _, 4));
        report("backdrop", DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &system_backdrop as *const i32 as *const _, 4));
        // Without any extension DWM draws the backdrop only in the frame, not behind the client area.
        if mode != Backdrop::Solid {
            report("frame extension", DwmExtendFrameIntoClientArea(hwnd, &bottom_strip));
        }
    }
    if mode == Backdrop::Accent {
        accent_acrylic(hwnd, dark != 0);
    }
}

#[repr(C)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct CompositionAttribData {
    attrib: u32,
    data: *mut AccentPolicy,
    size: usize,
}

type SetWindowCompositionAttribute = unsafe extern "system" fn(HWND, *mut CompositionAttribData) -> BOOL;

// ACCENT_ENABLE_ACRYLICBLURBEHIND with a tint matching the theme layer; gradient colour is 0xAABBGGRR.
fn accent_acrylic(hwnd: HWND, dark: bool) {
    // SAFETY: LoadLibraryW gets a constant system DLL name; user32 is already loaded in this process.
    let user32 = match unsafe { LoadLibraryW(w!("user32.dll")) } {
        Ok(module) => module,
        Err(error) => return eprintln!("cairn: could not load user32 for the accent backdrop: {error}"),
    };
    // SAFETY: user32 is a valid module handle and the name is a NUL-terminated constant.
    let Some(proc) = (unsafe { GetProcAddress(user32, s!("SetWindowCompositionAttribute")) }) else {
        return eprintln!("cairn: SetWindowCompositionAttribute not found; no accent backdrop");
    };
    // SAFETY: the export has exactly this signature (undocumented but stable since Windows 10).
    let set: SetWindowCompositionAttribute = unsafe { std::mem::transmute(proc) };
    let tint = if dark { 0x99_20_20_20u32 } else { 0x99_FF_FF_FFu32 };
    let mut policy = AccentPolicy { state: 4, flags: 0, gradient_color: tint, animation_id: 0 };
    let mut data = CompositionAttribData { attrib: 19, data: &mut policy, size: size_of::<AccentPolicy>() };
    // SAFETY: hwnd is this process's live window; data points at a policy that outlives the call, with its size.
    if !unsafe { set(hwnd, &mut data) }.as_bool() {
        eprintln!("cairn: SetWindowCompositionAttribute failed");
    }
}

// The app works without a backdrop, so a failure is logged, not fatal.
fn report(what: &str, result: windows::core::Result<()>) {
    if let Err(error) = result {
        eprintln!("cairn: could not set {what}: {error}");
    }
}

/// A missing value means the Windows default, which is light.
fn is_dark(apps_use_light_theme: Option<u32>) -> bool {
    apps_use_light_theme == Some(0)
}

/// The registry stores the accent as 0xAABBGGRR.
fn accent_rgb(value: Option<u32>) -> (u8, u8, u8) {
    match value {
        Some(v) => ((v & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, ((v >> 16) & 0xFF) as u8),
        None => DEFAULT_ACCENT,
    }
}

fn dword(subkey: PCWSTR, name: PCWSTR) -> Option<u32> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `value` and `size` outlive the call and `size` is the byte size of `value`.
    let status = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, subkey, name, RRF_RT_REG_DWORD, None, Some(&mut value as *mut u32 as *mut _), Some(&mut size))
    };
    (status.0 == 0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_follows_the_apps_light_theme_value() {
        assert!(is_dark(Some(0)));
        assert!(!is_dark(Some(1)));
        assert!(!is_dark(None));
    }

    #[test]
    fn backdrop_choice_follows_env_then_setting() {
        assert_eq!(parse_backdrop(None, true), Backdrop::Dwm);
        assert_eq!(parse_backdrop(None, false), Backdrop::Accent);
        assert_eq!(parse_backdrop(Some("plain"), true), Backdrop::Plain);
        assert_eq!(parse_backdrop(Some("solid"), false), Backdrop::Solid);
        assert_eq!(parse_backdrop(Some("junk"), false), Backdrop::Accent);
    }

    #[test]
    fn accent_is_unpacked_from_abgr() {
        assert_eq!(accent_rgb(Some(0xFF_10_20_30)), (0x30, 0x20, 0x10));
        assert_eq!(accent_rgb(None), DEFAULT_ACCENT);
    }

    #[test]
    fn this_machine_can_be_read() {
        // Whatever the settings are, reading must not fail or panic.
        let _ = read();
        assert!(dword(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme")).is_some());
    }
}
