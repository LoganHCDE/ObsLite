//! Small system calls the rest of the app needs, on macOS.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::i18n::Language;

pub use crate::unix_sys::*;

/// The space free for Tinycorder on the disk of `dir`, a folder that exists, in bytes. None where
/// the system does not tell, as a portal's folder may not.
pub fn free_space(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c_path = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    // Not statvfs, whose 32-bit count starts again from 0 at 16 TB.
    let mut info = std::mem::MaybeUninit::<libc::statfs>::uninit();
    if unsafe { libc::statfs(c_path.as_ptr(), info.as_mut_ptr()) } != 0 {
        return None;
    }
    let info = unsafe { info.assume_init() };
    (info.f_blocks > 0).then(|| info.f_bavail * u64::from(info.f_bsize))
}

/// The local date and time: year, month, day, hour, minute, second.
pub fn local_time() -> [u32; 6] {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let mut t = std::mem::MaybeUninit::<libc::tm>::zeroed();
    if unsafe { libc::localtime_r(&now, t.as_mut_ptr()) }.is_null() {
        return [1970, 1, 1, 0, 0, 0];
    }
    let t = unsafe { t.assume_init() };
    [t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec].map(|v| v.max(0) as u32)
}

/// The first language in the user's list of preferred languages that Tinycorder has; English if
/// none.
pub fn system_language() -> Language {
    let preferred = objc2_foundation::NSLocale::preferredLanguages();
    first_supported(preferred.iter().map(|l| l.to_string()))
}

fn first_supported(preferred: impl IntoIterator<Item = String>) -> Language {
    preferred.into_iter().find_map(|l| Language::from_supported_locale(&l)).unwrap_or(Language::English)
}

/// A system font with the characters of Chinese or Japanese, as the file and the face in it.
pub fn cjk_font(language: Language) -> Option<(eframe::egui::epaint::text::Blob, u32)> {
    // Each language's own font first: the same characters are drawn differently in each.
    let files: &[(&str, u32)] = match language {
        Language::Japanese => &[("ヒラギノ角ゴシック W3.ttc", 0), ("Hiragino Sans GB.ttc", 0)],
        Language::ChineseSimplified => &[("Hiragino Sans GB.ttc", 0), ("STHeiti Light.ttc", 1)],
        Language::ChineseTraditional => &[("STHeiti Light.ttc", 0)],
        _ => return None,
    };
    let fonts = Path::new("/System/Library/Fonts");
    files.iter().find_map(|&(file, index)| std::fs::read(fonts.join(file)).ok().map(|bytes| (std::sync::Arc::new(bytes) as _, index)))
}

/// Files are written where the user chose: nothing is lost when Tinycorder closes.
pub fn volatile(_path: &Path) -> bool {
    false
}

/// Shows `text` in a notification, on its own thread.
pub fn notify(text: &str) {
    if cfg!(test) {
        return;
    }
    let script = format!("display notification {} with title \"Tinycorder\"", applescript_text(text));
    std::thread::spawn(move || {
        let _ = Command::new("osascript").arg("-e").arg(script).output();
    });
}

/// `text` as an AppleScript string.
fn applescript_text(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Opens `dir` in the Finder.
pub fn open_folder(dir: &Path) {
    let _ = Command::new("open").arg(dir).spawn().map(reap);
}

/// Opens `file` with its default program.
pub fn open_file(file: &Path) {
    let _ = Command::new("open").arg(file).spawn().map(reap);
}

/// Opens the folder that holds `file` in the Finder, with the file selected.
pub fn show_in_folder(file: &Path) {
    let _ = Command::new("open").arg("-R").arg(file).spawn().map(reap);
}

/// Opens a web page in the default browser.
pub fn open_url(url: &str) {
    let _ = Command::new("open").arg(url).spawn().map(reap);
}

/// The macOS version, the Mac's model and its chip, for a bug report, such as
/// "macOS 26.1, Mac16,12, Apple M4".
pub fn system_name() -> String {
    let read = |program: &str, args: &[&str]| {
        let out = Command::new(program).args(args).output().ok()?;
        Some(String::from_utf8(out.stdout).ok()?.trim().to_owned()).filter(|text| !text.is_empty())
    };
    let mut parts = vec![read("/usr/bin/sw_vers", &["-productVersion"]).map_or_else(|| "macOS".to_owned(), |v| format!("macOS {v}"))];
    parts.extend(read("/usr/sbin/sysctl", &["-n", "hw.model"]));
    parts.extend(read("/usr/sbin/sysctl", &["-n", "machdep.cpu.brand_string"]));
    parts.join(", ")
}

/// Waits for a helper on a thread of its own, so it does not stay a zombie.
fn reap(mut child: std::process::Child) {
    std::thread::spawn(move || child.wait());
}

/// Paths are shown as they are.
pub fn display_path(path: &Path) -> PathBuf {
    path.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_language_tinycorder_has_is_used() {
        let list = |l: &[&str]| first_supported(l.iter().map(|s| s.to_string()));
        assert_eq!(list(&["sv-SE", "de-DE", "en-US"]), Language::German);
        assert_eq!(list(&["zh-Hant-TW"]), Language::ChineseTraditional);
        assert_eq!(list(&["zh-Hans-CN"]), Language::ChineseSimplified);
        assert_eq!(list(&["pt-BR"]), Language::PortugueseBrazil);
        assert_eq!(list(&["ko-KR"]), Language::English);
        assert_eq!(list(&[]), Language::English);
    }

    #[test]
    fn notification_text_cannot_end_the_script_string() {
        assert_eq!(applescript_text(r#"say "hi" \ bye"#), r#""say \"hi\" \\ bye""#);
    }

    #[test]
    fn the_local_time_is_a_date() {
        let [year, month, day, hour, minute, second] = local_time();
        assert!(year >= 2024 && (1..=12).contains(&month) && (1..=31).contains(&day));
        assert!(hour < 24 && minute < 60 && second < 61);
    }

    #[test]
    fn each_cjk_language_has_a_system_font() {
        for language in [Language::Japanese, Language::ChineseSimplified, Language::ChineseTraditional] {
            assert!(cjk_font(language).is_some(), "{language:?}");
        }
        assert!(cjk_font(Language::German).is_none());
    }
}
