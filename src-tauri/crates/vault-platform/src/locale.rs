//! The user's preferred UI languages, as Windows reports them.
//!
//! Native surfaces drawn by Rust need the same answer as the webview without
//! reading `navigator.languages`.

/// Returns the user's preferred UI language tag, most preferred first.
///
/// May be empty when the Windows LANGID is not one PathKeep maps; callers
/// fall back to English.
pub fn preferred_ui_languages() -> Vec<String> {
    platform_languages()
}

fn platform_languages() -> Vec<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // SAFETY: takes no arguments and only returns the current user's LANGID.
    let langid = unsafe { GetUserDefaultUILanguage() };
    windows_langid_tag(langid).map(str::to_string).into_iter().collect()
}

/// Maps the Windows LANGIDs PathKeep cares about to a language tag.
fn windows_langid_tag(langid: u16) -> Option<&'static str> {
    const LANG_CHINESE: u16 = 0x04;
    const LANG_ENGLISH: u16 = 0x09;
    let primary = langid & 0x3ff;
    let sublanguage = langid >> 10;
    match primary {
        // Sub-languages 1 (Taiwan), 3 (Hong Kong), 5 (Macao) and 0x1f
        // (zh-Hant) are Traditional; 0 (zh-Hans), 2 (PRC) and 4 (Singapore)
        // are Simplified.
        LANG_CHINESE if matches!(sublanguage, 1 | 3 | 5 | 0x1f) => Some("zh-TW"),
        LANG_CHINESE => Some("zh-CN"),
        LANG_ENGLISH => Some("en"),
        _ => None,
    }
}

/// Whether Windows shows times on a 12-hour clock (`Some(true)`) or a 24-hour
/// one (`Some(false)`); `None` when it does not say.
pub fn uses_12_hour_clock() -> Option<bool> {
    platform_hour_pattern().map(|pattern| hour_pattern_is_12_hour(&pattern))
}

/// The same answer as the frontend's hour cycle names it: "h12", "h23", or none.
pub fn system_hour_cycle() -> Option<&'static str> {
    uses_12_hour_clock().map(|twelve| if twelve { "h12" } else { "h23" })
}

/// Windows: the user's short time format (Settings → Time & language → Region).
fn platform_hour_pattern() -> Option<String> {
    const LOCALE_SSHORTTIME: u32 = 0x79;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocaleInfoEx(name: *const u16, lctype: u32, data: *mut u16, len: i32) -> i32;
    }
    let mut buffer = [0u16; 80];
    // SAFETY: a null name is LOCALE_NAME_USER_DEFAULT; the buffer length is passed in UTF-16
    // units and the call writes at most that many, returning 0 on failure.
    let written = unsafe {
        GetLocaleInfoEx(
            std::ptr::null(),
            LOCALE_SSHORTTIME,
            buffer.as_mut_ptr(),
            buffer.len() as i32,
        )
    };
    (written > 1).then(|| String::from_utf16_lossy(&buffer[..written as usize - 1]))
}

/// A Windows time pattern uses `h` / `K` for a 12-hour clock and `H` / `k` for a
/// 24-hour one; text in single quotes is literal.
fn hour_pattern_is_12_hour(pattern: &str) -> bool {
    let mut quoted = false;
    for ch in pattern.chars() {
        match ch {
            '\'' => quoted = !quoted,
            'h' | 'K' if !quoted => return true,
            'H' | 'k' if !quoted => return false,
            _ => {}
        }
    }
    false
}
