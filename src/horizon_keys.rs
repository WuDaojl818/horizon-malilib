//! Bridge between Horizon's vanilla key names and MaLiLib ScanCodes names.
//!
//! Horizon's input_key hook reports physical keys with vanilla's names
//! (key.keyboard.a, key.keyboard.left.control, key.mouse.left, ...).
//! MaLiLib configs store SDL-style names (A, LEFT_CONTROL, MOUSE_LEFT, ...),
//! so this module translates the former into the latter and keeps the set of
//! keys currently held.

use crate::hotkeys::canonical_key_name;

/// Horizon key name -> MaLiLib canonical key name, when the key is one the
/// mod knows. Returns None for unknown keys and for key.keyboard.unknown.
pub fn malilib_key_name(horizon: &str) -> Option<String> {
    if let Some(rest) = horizon.strip_prefix("key.mouse.") {
        let name = match rest {
            "left" => "MOUSE_LEFT",
            "right" => "MOUSE_RIGHT",
            "middle" => "MOUSE_MIDDLE",
            "4" => "MOUSE_BACK",
            "5" => "MOUSE_FORWARD",
            "6" => "MOUSE_EXTRA_3",
            "7" => "MOUSE_EXTRA_4",
            "8" => "MOUSE_EXTRA_5",
            _ => return None,
        };
        return Some(name.to_owned());
    }

    let rest = horizon.strip_prefix("key.keyboard.")?;
    let renamed = match rest {
        "enter" => "RETURN",
        "enter2" => "RETURN2",
        "equal" => "EQUALS",
        "grave.accent" => "GRAVE",
        "left.win" => "LEFT_GUI",
        "right.win" => "RIGHT_GUI",
        "unknown" => return None,
        _ => "",
    };
    if !renamed.is_empty() {
        return Some(renamed.to_owned());
    }

    if let Some(kp) = rest.strip_prefix("keypad.") {
        let name = match kp {
            "add" => "KP_PLUS".to_owned(),
            "subtract" => "KP_MINUS".to_owned(),
            "multiply" => "KP_MULTIPLY".to_owned(),
            "divide" => "KP_DIVIDE".to_owned(),
            "decimal" => "KP_DECIMAL".to_owned(),
            "period" => "KP_PERIOD".to_owned(),
            "enter" => "KP_ENTER".to_owned(),
            "equal" => "KP_EQUALS".to_owned(),
            _ => format!("KP_{}", kp.to_ascii_uppercase()),
        };
        return canonical_key_name(&name).map(|n| n.to_owned());
    }

    let candidate = rest.to_ascii_uppercase().replace('.', "_");
    canonical_key_name(&candidate).map(|n| n.to_owned())
}

/// The physical keys currently held, as MaLiLib names.
#[derive(Debug, Default)]
pub struct PressedKeys {
    keys: Vec<String>,
}

impl PressedKeys {
    pub const fn new() -> Self {
        PressedKeys { keys: Vec::new() }
    }

    pub fn press(&mut self, horizon: &str) {
        if let Some(name) = malilib_key_name(horizon) {
            if !self.keys.iter().any(|k| *k == name) {
                self.keys.push(name);
            }
        }
    }

    pub fn release(&mut self, horizon: &str) {
        if let Some(name) = malilib_key_name(horizon) {
            self.keys.retain(|k| *k != name);
        }
    }

    pub fn clear(&mut self) {
        self.keys.clear();
    }

    pub fn names(&self) -> &[String] {
        &self.keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_digits_and_function_keys() {
        assert_eq!(malilib_key_name("key.keyboard.a").as_deref(), Some("A"));
        assert_eq!(malilib_key_name("key.keyboard.0").as_deref(), Some("0"));
        assert_eq!(malilib_key_name("key.keyboard.f12").as_deref(), Some("F12"));
        assert_eq!(malilib_key_name("key.keyboard.z").as_deref(), Some("Z"));
    }

    #[test]
    fn named_keys_and_vanilla_renames() {
        assert_eq!(malilib_key_name("key.keyboard.left.control").as_deref(), Some("LEFT_CONTROL"));
        assert_eq!(malilib_key_name("key.keyboard.left.shift").as_deref(), Some("LEFT_SHIFT"));
        assert_eq!(malilib_key_name("key.keyboard.enter").as_deref(), Some("RETURN"));
        assert_eq!(malilib_key_name("key.keyboard.grave.accent").as_deref(), Some("GRAVE"));
        assert_eq!(malilib_key_name("key.keyboard.equal").as_deref(), Some("EQUALS"));
        assert_eq!(malilib_key_name("key.keyboard.left.win").as_deref(), Some("LEFT_GUI"));
        assert_eq!(malilib_key_name("key.keyboard.caps.lock").as_deref(), Some("CAPS_LOCK"));
        assert_eq!(malilib_key_name("key.keyboard.page.up").as_deref(), Some("PAGE_UP"));
    }

    #[test]
    fn keypad_names() {
        assert_eq!(malilib_key_name("key.keyboard.keypad.5").as_deref(), Some("KP_5"));
        assert_eq!(malilib_key_name("key.keyboard.keypad.add").as_deref(), Some("KP_PLUS"));
        assert_eq!(malilib_key_name("key.keyboard.keypad.subtract").as_deref(), Some("KP_MINUS"));
        assert_eq!(malilib_key_name("key.keyboard.keypad.enter").as_deref(), Some("KP_ENTER"));
    }

    #[test]
    fn mouse_buttons() {
        assert_eq!(malilib_key_name("key.mouse.left").as_deref(), Some("MOUSE_LEFT"));
        assert_eq!(malilib_key_name("key.mouse.right").as_deref(), Some("MOUSE_RIGHT"));
        assert_eq!(malilib_key_name("key.mouse.middle").as_deref(), Some("MOUSE_MIDDLE"));
        assert_eq!(malilib_key_name("key.mouse.4").as_deref(), Some("MOUSE_BACK"));
        assert_eq!(malilib_key_name("key.mouse.8").as_deref(), Some("MOUSE_EXTRA_5"));
    }

    #[test]
    fn unknown_and_action_names_are_not_keys() {
        assert_eq!(malilib_key_name("key.keyboard.unknown"), None);
        assert_eq!(malilib_key_name("key.jump"), None);
        assert_eq!(malilib_key_name(""), None);
    }

    #[test]
    fn pressed_keys_track_press_and_release() {
        let mut pressed = PressedKeys::new();
        pressed.press("key.keyboard.a");
        pressed.press("key.keyboard.left.control");
        pressed.press("key.keyboard.a");
        assert_eq!(pressed.names(), &["A", "LEFT_CONTROL"]);
        pressed.release("key.keyboard.a");
        assert_eq!(pressed.names(), &["LEFT_CONTROL"]);
        pressed.clear();
        assert!(pressed.names().is_empty());
    }
}
