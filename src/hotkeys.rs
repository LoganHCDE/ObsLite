//! Global hotkeys as the text shown in Settings and stored in settings.json ("Ctrl+Alt+R").
//! Windows and macOS register them here; on Linux the desktop does (`platform::hotkeys`).

#[cfg(any(windows, target_os = "macos"))]
use std::sync::{Arc, Mutex};

use eframe::egui::{Key, Modifiers};
#[cfg(any(windows, target_os = "macos"))]
use global_hotkey::hotkey::{self, Code, HotKey};
#[cfg(any(windows, target_os = "macos"))]
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

#[cfg(target_os = "linux")]
pub use crate::platform::hotkeys::GlobalHotkeys;

/// The binding ids of push-to-talk's first and second combination, the only hotkeys that can be a
/// key alone (Windows).
pub const PUSH_TO_TALK: &str = "push-to-talk";
pub const PUSH_TO_TALK_2: &str = "push-to-talk-2";

/// A hotkey to register: a stable id (the Linux portal stores shortcuts by it; Windows tells
/// push-to-talk by it), what it does, and the combination as text.
pub struct Binding {
    // Read by the platforms that tell push-to-talk by it or store shortcuts by it.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub id: &'static str,
    // Only desktops that keep the shortcuts themselves (the Linux portal) use it.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub description: String,
    pub text: String,
}

/// The text for a combination pressed in Settings, or `None` if it cannot be a global hotkey.
/// Without Ctrl or Alt, only F-keys are allowed: a global "R" or "Shift+R" would stop that
/// key from typing in every other application.
pub fn format(mods: Modifiers, key: Key) -> Option<String> {
    use Key::{AltLeft, AltRight, ControlLeft, ControlRight, ShiftLeft, ShiftRight, SuperLeft, SuperRight};
    if matches!(key, ShiftLeft | ShiftRight | ControlLeft | ControlRight | AltLeft | AltRight | SuperLeft | SuperRight) {
        return None; // still waiting for the actual key
    }
    #[cfg(any(windows, target_os = "macos"))]
    let supported = code(key).is_some();
    #[cfg(target_os = "linux")]
    let supported = crate::platform::hotkeys::supports(key);
    if !supported {
        return None;
    }
    let function_key = key.name().len() > 1 && key.name().starts_with('F') && key.name()[1..].parse::<u8>().is_ok();
    // Command only exists on Macs (egui reports it nowhere else).
    if !(mods.ctrl || mods.alt || mods.mac_cmd || function_key) {
        return None;
    }
    let mut text = String::new();
    for (on, name) in [(mods.ctrl, "Ctrl+"), (mods.alt, "Alt+"), (mods.shift, "Shift+"), (mods.mac_cmd, "Cmd+")] {
        if on {
            text.push_str(name);
        }
    }
    text.push_str(key.name());
    Some(text)
}

/// The text for a key pressed and let go by itself in Settings, for push-to-talk: a key alone
/// where the platform can watch one (Ctrl, Alt, Shift or Caps Lock on Windows).
pub fn format_alone(key: Key) -> Option<String> {
    #[cfg(windows)]
    {
        crate::platform::hotkeys::alone(key).then(|| key.name().to_owned())
    }
    #[cfg(not(windows))]
    {
        let _ = key;
        None
    }
}

#[cfg(any(windows, target_os = "macos"))]
pub(crate) fn parse_parts(text: &str, allow_cmd: bool) -> Option<(hotkey::Modifiers, Key)> {
    let mut parts: Vec<&str> = text.split('+').collect();
    let key = Key::from_name(parts.pop()?)?;
    let mut mods = hotkey::Modifiers::empty();
    for part in parts {
        mods |= match part {
            "Ctrl" => hotkey::Modifiers::CONTROL,
            "Alt" => hotkey::Modifiers::ALT,
            "Shift" => hotkey::Modifiers::SHIFT,
            "Cmd" if allow_cmd => hotkey::Modifiers::META,
            _ => return None,
        };
    }
    Some((mods, key))
}

#[cfg(windows)]
pub(crate) fn parse(text: &str) -> Option<HotKey> {
    let (mods, key) = parse_parts(text, false)?;
    Some(HotKey::new((!mods.is_empty()).then_some(mods), code(key)?))
}

#[cfg(any(windows, target_os = "macos"))]
pub(crate) fn code(key: Key) -> Option<Code> {
    // Named differently in egui and in keyboard-types.
    let renamed = match key {
        Key::ArrowUp => Some(Code::ArrowUp),
        Key::ArrowDown => Some(Code::ArrowDown),
        Key::ArrowLeft => Some(Code::ArrowLeft),
        Key::ArrowRight => Some(Code::ArrowRight),
        Key::Equals => Some(Code::Equal),
        Key::OpenBracket => Some(Code::BracketLeft),
        Key::CloseBracket => Some(Code::BracketRight),
        Key::Backtick => Some(Code::Backquote),
        _ => None,
    };
    if renamed.is_some() {
        return renamed;
    }
    let name = key.name();
    let code = match name.as_bytes() {
        [c] if c.is_ascii_uppercase() => format!("Key{name}"),
        [c] if c.is_ascii_digit() => format!("Digit{name}"),
        _ => name.to_owned(),
    };
    code.parse().ok()
}

#[cfg(any(windows, target_os = "macos"))]
pub struct GlobalHotkeys {
    manager: GlobalHotKeyManager,
    /// Registered hotkeys and the index of their binding, shared with the event handler.
    bound: Arc<Mutex<Vec<(HotKey, usize)>>>,
    #[cfg(windows)]
    on_key: Arc<dyn Fn(usize, bool) + Send + Sync>,
    /// Watches the keys bound alone, while there are any.
    #[cfg(windows)]
    lone: Option<crate::platform::hotkeys::LoneListener>,
}

#[cfg(any(windows, target_os = "macos"))]
impl GlobalHotkeys {
    /// Starts listening; `on_key` gets the index (in the last `bind`) of a hotkey and whether it
    /// was pressed (`true`) or let go. On macOS this runs on the main thread, whose run loop
    /// delivers the keys; on Windows letting go is noticed by checking the key every 50 ms,
    /// only while it is held.
    pub fn new(on_key: impl Fn(usize, bool) + Send + Sync + 'static) -> Result<Self, String> {
        let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
        let bound: Arc<Mutex<Vec<(HotKey, usize)>>> = Arc::default();
        let handler_bound = bound.clone();
        #[cfg(windows)]
        let on_key: Arc<dyn Fn(usize, bool) + Send + Sync> = Arc::new(on_key);
        #[cfg(windows)]
        let handler_on_key = on_key.clone();
        #[cfg(target_os = "macos")]
        let handler_on_key = on_key;
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            let index = handler_bound.lock().unwrap().iter().find(|(hotkey, _)| hotkey.id() == event.id).map(|(_, i)| *i);
            if let Some(index) = index {
                handler_on_key(index, event.state == HotKeyState::Pressed);
            }
        }));
        #[cfg(windows)]
        return Ok(Self { manager, bound, on_key, lone: None });
        #[cfg(target_os = "macos")]
        Ok(Self { manager, bound })
    }

    /// Replaces the registered hotkeys; returns the ones that could not be registered.
    pub fn bind(&mut self, bindings: &[Binding]) -> Vec<String> {
        self.unbind();
        let mut bound = Vec::new();
        let mut failed = Vec::new();
        #[cfg(windows)]
        let mut lone = Vec::new();
        #[cfg(target_os = "macos")]
        let parse = crate::platform::hotkeys::parser();
        for (index, binding) in bindings.iter().enumerate() {
            #[cfg(windows)]
            // A key alone only for push-to-talk, even if settings.json gives one to another hotkey.
            if [PUSH_TO_TALK, PUSH_TO_TALK_2].contains(&binding.id)
                && let Some(key) = crate::platform::hotkeys::lone_key_of(&binding.text)
            {
                lone.push((key, index));
                continue;
            }
            match parse(&binding.text) {
                Some(hotkey) if self.manager.register(hotkey).is_ok() => bound.push((hotkey, index)),
                _ => failed.push(binding.text.clone()),
            }
        }
        *self.bound.lock().unwrap() = bound;
        #[cfg(windows)]
        if !lone.is_empty() {
            let texts: Vec<String> = lone.iter().map(|&(_, index)| bindings[index].text.clone()).collect();
            match crate::platform::hotkeys::LoneListener::start(lone, self.on_key.clone()) {
                Ok(listener) => self.lone = Some(listener),
                Err(_) => failed.extend(texts),
            }
        }
        failed
    }

    /// Registration happens in `bind`, which reports failures itself.
    pub fn take_error(&self) -> Option<String> {
        None
    }

    /// Every registered hotkey has its key (see `bind`).
    pub fn take_unassigned(&self) -> Vec<usize> {
        Vec::new()
    }

    /// Releases every hotkey, so the combinations reach the focused window again.
    pub fn unbind(&mut self) {
        #[cfg(windows)]
        {
            self.lone = None;
        }
        let bound = std::mem::take(&mut *self.bound.lock().unwrap());
        let hotkeys: Vec<HotKey> = bound.iter().map(|(hotkey, _)| *hotkey).collect();
        let _ = self.manager.unregister_all(&hotkeys);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL_ALT: Modifiers = Modifiers { alt: true, ctrl: true, shift: false, mac_cmd: false, command: true };

    #[test]
    fn a_pressed_combination_becomes_text() {
        assert_eq!(format(CTRL_ALT, Key::R).as_deref(), Some("Ctrl+Alt+R"));
        assert_eq!(format(Modifiers::CTRL | Modifiers::SHIFT, Key::Num5).as_deref(), Some("Ctrl+Shift+5"));
    }

    #[test]
    fn command_combinations_are_kept_on_a_mac() {
        let cmd_shift = Modifiers { shift: true, mac_cmd: true, command: true, ..Modifiers::NONE };
        assert_eq!(format(cmd_shift, Key::R).as_deref(), Some("Shift+Cmd+R"));
    }

    #[test]
    fn keys_that_would_break_typing_are_rejected() {
        assert_eq!(format(Modifiers::NONE, Key::R), None);
        assert_eq!(format(Modifiers::SHIFT, Key::R), None);
        assert_eq!(format(Modifiers::NONE, Key::F9).as_deref(), Some("F9"));
    }

    #[test]
    fn a_modifier_alone_is_not_a_hotkey() {
        // egui reports the modifier keys themselves as key presses too.
        assert_eq!(format(CTRL_ALT, Key::ControlLeft), None);
        assert_eq!(format(CTRL_ALT, Key::AltRight), None);
        assert_eq!(format(Modifiers::SHIFT, Key::ShiftLeft), None);
    }
}
