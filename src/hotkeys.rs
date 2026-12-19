//! MaLiLib hotkey strings (`"A,C"`, `"LEFT_CONTROL,LEFT_SHIFT,..."`).
//!
//! Key names are the ones upstream ScanCodes writes in LTS/26.3: SDL scancode
//! names with the SCAN_ prefix removed, plus MOUSE_* and GAMEPAD_* names.
//! Upstream KeybindMulti stores a comma-separated list; reading trims each
//! token, maps legacy aliases, drops empty/unknown names and duplicates.

/// Canonical key names, extracted from upstream ScanCodes.java (LTS/26.3).
const KEY_NAMES: &[&str] = &[
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "RETURN",
    "ESCAPE", "BACKSPACE", "TAB", "SPACE", "MINUS", "EQUALS", "LEFT_BRACKET", "RIGHT_BRACKET",
    "BACKSLASH", "NON_US_HASH", "SEMICOLON", "APOSTROPHE", "GRAVE", "COMMA", "PERIOD", "SLASH",
    "CAPS_LOCK", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
    "PRINT_SCREEN", "SCROLL_LOCK", "PAUSE", "INSERT", "HOME", "PAGE_UP", "DELETE", "END",
    "PAGE_DOWN", "RIGHT", "LEFT", "DOWN", "UP", "NUM_LOCK", "KP_DIVIDE", "KP_MULTIPLY", "KP_MINUS",
    "KP_PLUS", "KP_ENTER", "KP_1", "KP_2", "KP_3", "KP_4", "KP_5", "KP_6", "KP_7", "KP_8", "KP_9",
    "KP_0", "KP_PERIOD", "NON_US_BACKSLASH", "APPLICATION", "POWER", "KP_EQUALS", "F13", "F14",
    "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24", "EXECUTE", "HELP",
    "MENU", "SELECT", "STOP", "AGAIN", "UNDO", "CUT", "COPY", "PASTE", "FIND", "MUTE", "VOLUME_UP",
    "VOLUME_DOWN", "KP_COMMA", "KP_EQUALS_AS400", "INTERNATIONAL_1", "INTERNATIONAL_2",
    "INTERNATIONAL_3", "INTERNATIONAL_4", "INTERNATIONAL_5", "INTERNATIONAL_6", "INTERNATIONAL_7",
    "INTERNATIONAL_8", "INTERNATIONAL_9", "LANG_1", "LANG_2", "LANG_3", "LANG_4", "LANG_5",
    "LANG_6", "LANG_7", "LANG_8", "LANG_9", "ALTER_ASE", "SYS_REQ", "CANCEL", "CLEAR", "PRIOR",
    "RETURN2", "SEPARATOR", "OUT", "OPER", "CLEAR_AGAIN", "CR_SEL", "EX_SEL", "KP_00", "KP_000",
    "THOUSANDS_SEPARATOR", "DECIMAL_SEPARATOR", "CURRENCY_UNIT", "CURRENCY_SUB_UNIT",
    "KP_LEFT_PAREN", "KP_RIGHT_PAREN", "KP_LEFT_BRACE", "KP_RIGHT_BRACE", "KP_TAB", "KP_BACKSPACE",
    "KP_A", "KP_B", "KP_C", "KP_D", "KP_E", "KP_F", "KP_XOR", "KP_POWER", "KP_PERCENT", "KP_LESS",
    "KP_GREATER", "KP_AMPERSAND", "KP_DBL_AMPERSAND", "KP_VERTICAL_BAR", "KP_DBL_VERTICAL_BAR",
    "KP_COLON", "KP_HASH", "KP_SPACE", "KP_AT", "KP_EXCLAIM", "KP_MEM_STORE", "KP_MEM_RECALL",
    "KP_MEM_CLEAR", "KP_MEM_ADD", "KP_MEM_SUBTRACT", "KP_MEM_MULTIPLY", "KP_MEM_DIVIDE",
    "KP_PLUS_MINUS", "KP_CLEAR", "KP_CLEAR_ENTRY", "KP_BINARY", "KP_OCTAL", "KP_DECIMAL",
    "KP_HEXADECIMAL", "LEFT_CONTROL", "LEFT_SHIFT", "LEFT_ALT", "LEFT_GUI", "RIGHT_CONTROL",
    "RIGHT_SHIFT", "RIGHT_ALT", "RIGHT_GUI", "MODE", "SLEEP", "WAKE", "CHANNEL_INCREMENT",
    "CHANNEL_DECREMENT", "MEDIA_PLAY", "MEDIA_PAUSE", "MEDIA_RECORD", "MEDIA_FAST_FORWARD",
    "MEDIA_REWIND", "MEDIA_NEXT_TRACK", "MEDIA_PREVIOUS_TRACK", "MEDIA_STOP", "MEDIA_EJECT",
    "MEDIA_PLAY_PAUSE", "MEDIA_SELECT", "AC_NEW", "AC_OPEN", "AC_CLOSE", "AC_EXIT", "AC_SAVE",
    "AC_PRINT", "AC_PROPERTIES", "AC_SEARCH", "AC_HOME", "AC_BACK", "AC_FORWARD", "AC_STOP",
    "AC_REFRESH", "AC_BOOKMARKS", "SOFT_LEFT", "SOFT_RIGHT", "CALL", "END_CALL", "RESERVED",
    "COUNT", "MOUSE_LEFT", "MOUSE_MIDDLE", "MOUSE_RIGHT", "MOUSE_BACK", "MOUSE_FORWARD",
    "MOUSE_EXTRA_3", "MOUSE_EXTRA_4", "MOUSE_EXTRA_5", "GAMEPAD_INVALID", "GAMEPAD_SOUTH",
    "GAMEPAD_EAST", "GAMEPAD_WEST", "GAMEPAD_NORTH", "GAMEPAD_BACK", "GAMEPAD_GUIDE",
    "GAMEPAD_START", "GAMEPAD_LEFT_STICK", "GAMEPAD_RIGHT_STICK", "GAMEPAD_LEFT_SHOULDER",
    "GAMEPAD_RIGHT_SHOULDER", "GAMEPAD_DPAD_UP", "GAMEPAD_DPAD_DOWN", "GAMEPAD_DPAD_LEFT",
    "GAMEPAD_DPAD_RIGHT", "GAMEPAD_MISC_1", "GAMEPAD_RIGHT_PADDLE_1", "GAMEPAD_LEFT_PADDLE_1",
    "GAMEPAD_RIGHT_PADDLE_2", "GAMEPAD_LEFT_PADDLE_2", "GAMEPAD_TOUCHPAD", "GAMEPAD_MISC_2",
    "GAMEPAD_MISC_3", "GAMEPAD_MISC_4", "GAMEPAD_MISC_5", "GAMEPAD_MISC_6", "GAMEPAD_COUNT",
    "GAMEPAD_AXIS_INVALID", "GAMEPAD_LEFT_X", "GAMEPAD_LEFT_Y", "GAMEPAD_RIGHT_X",
    "GAMEPAD_RIGHT_Y", "GAMEPAD_LEFT_TRIGGER", "GAMEPAD_RIGHT_TRIGGER", "GAMEPAD_AXIS_COUNT",
];

/// Old names upstream still reads (ScanCodes static block, "Remap old configs").
fn legacy_alias(name: &str) -> Option<&'static str> {
    Some(match name {
        "ENTER" => "RETURN",
        "GRAVE_ACCENT" => "GRAVE",
        "LEFT_SUPER" => "LEFT_GUI",
        "RIGHT_SUPER" => "RIGHT_GUI",
        "KP_ADD" => "KP_PLUS",
        "KP_SUBTRACT" => "KP_MINUS",
        "KP_EQUAL" => "KP_EQUALS",
        "BUTTON_1" => "MOUSE_LEFT",
        "BUTTON_2" => "MOUSE_RIGHT",
        "BUTTON_3" => "MOUSE_MIDDLE",
        "BUTTON_4" => "MOUSE_BACK",
        "BUTTON_5" => "MOUSE_FORWARD",
        "BUTTON_6" => "MOUSE_EXTRA_3",
        "BUTTON_7" => "MOUSE_EXTRA_4",
        "BUTTON_8" => "MOUSE_EXTRA_5",
        _ => return None,
    })
}

/// The canonical name of a key as written in a hotkey string, if known.
pub fn canonical_key_name(name: &str) -> Option<&'static str> {
    let name = name.trim();
    if let Some(alias) = legacy_alias(name) {
        return Some(alias);
    }
    KEY_NAMES.iter().copied().find(|n| *n == name)
}

/// A parsed MaLiLib hotkey: distinct canonical key names in the order read.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Keybind {
    pub keys: Vec<String>,
}

impl Keybind {
    /// Upstream KeybindMulti.setValueFromString + addKey: split on ',', trim,
    /// map legacy names, drop empty/unknown names and duplicates.
    pub fn parse(s: &str) -> Keybind {
        let mut keys: Vec<String> = Vec::new();
        for part in s.split(',') {
            let name = part.trim();
            if name.is_empty() {
                continue;
            }
            if let Some(canonical) = canonical_key_name(name) {
                if !keys.iter().any(|k| k == canonical) {
                    keys.push(canonical.to_owned());
                }
            }
        }
        Keybind { keys }
    }

    /// The string this hotkey is stored as (upstream getStringValue).
    pub fn to_storage_string(&self) -> String {
        self.keys.join(",")
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.keys.iter().any(|k| k == name)
    }

    /// Whether every bound key is currently pressed (upstream
    /// PRESSED_KEYS.containsAll(scanCodes)). An empty keybind is never pressed.
    pub fn is_pressed_with<'a>(&self, pressed: impl IntoIterator<Item = &'a str>) -> bool {
        if self.keys.is_empty() {
            return false;
        }
        let pressed: Vec<&str> = pressed.into_iter().collect();
        self.keys.iter().all(|k| pressed.iter().any(|p| p == k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_default_open_gui_configs_hotkey() {
        let kb = Keybind::parse("A,C");
        assert_eq!(kb.keys, vec!["A", "C"]);
        assert_eq!(kb.to_storage_string(), "A,C");
    }

    #[test]
    fn trims_drops_empty_unknown_and_duplicates_keeping_order() {
        let kb = Keybind::parse(" LEFT_CONTROL , ,Z,LEFT_CONTROL,NOPE ");
        assert_eq!(kb.keys, vec!["LEFT_CONTROL", "Z"]);
    }

    #[test]
    fn legacy_names_map_to_canonical_names() {
        let kb = Keybind::parse("ENTER,GRAVE_ACCENT,KP_ADD,BUTTON_1,BUTTON_8,LEFT_SUPER");
        assert_eq!(
            kb.keys,
            vec!["RETURN", "GRAVE", "KP_PLUS", "MOUSE_LEFT", "MOUSE_EXTRA_5", "LEFT_GUI"]
        );
    }

    #[test]
    fn empty_string_is_an_unbound_hotkey() {
        let kb = Keybind::parse("   ");
        assert!(kb.is_empty());
        assert_eq!(kb.to_storage_string(), "");
        assert!(!kb.is_pressed_with(["A"]));
    }

    #[test]
    fn pressed_requires_every_bound_key() {
        let kb = Keybind::parse("LEFT_SHIFT,A");
        assert!(kb.is_pressed_with(["A", "LEFT_SHIFT", "B"]));
        assert!(!kb.is_pressed_with(["A"]));
        assert!(!kb.is_pressed_with(["LEFT_SHIFT"]));
    }
}
