//! Thin platform layer: OS theme, opening links, version strings.

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn build_profile() -> &'static str {
    if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    }
}

pub fn target_arch() -> String {
    match std::env::consts::ARCH {
        "x86_64" => "x64".to_string(),
        other => other.to_string(),
    }
}

pub fn os_label() -> String {
    if cfg!(windows) {
        "Windows".to_string()
    } else if cfg!(target_os = "macos") {
        "macOS".to_string()
    } else {
        "Linux".to_string()
    }
}

/// The Vly gateway base in use (env override aware).
pub fn gateway_url() -> String {
    crate::api::base_url()
}

/// `true` when the OS is set to a dark app theme.
pub fn system_prefers_dark() -> bool {
    #[cfg(windows)]
    {
        read_apps_use_light_theme()
            .map(|light| !light)
            .unwrap_or(true)
    }
    #[cfg(not(windows))]
    {
        // No portable way to ask; default to dark, which the app looks best in.
        true
    }
}

#[cfg(windows)]
fn read_apps_use_light_theme() -> Option<bool> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let value = wide("AppsUseLightTheme");
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut data as *mut u32 as *mut core::ffi::c_void,
            &mut size,
        )
    };
    if status == 0 {
        Some(data != 0)
    } else {
        None
    }
}

/// Open a URL in the user's default browser.
pub fn open_url(url: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        fn wide(s: &str) -> Vec<u16> {
            s.encode_utf16().chain(std::iter::once(0)).collect()
        }
        let operation = wide("open");
        let target = wide(url);
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                operation.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_matches_the_manifest() {
        assert_eq!(version(), env!("CARGO_PKG_VERSION"));
        assert!(!target_arch().is_empty());
        assert!(gateway_url().starts_with("http"));
    }
}
