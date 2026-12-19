//! The config screen's model: layout constants, click rules and value edits,
//! kept free of the mod API so they can be unit tested.

use crate::config::ConfigValue;

/// Rows of config options shown on one page (kept for tests of paging helpers).
pub const ROWS_PER_PAGE: usize = 8;
/// Height of one config row in GUI pixels (the upstream widget is 20 + spacing).
pub const ROW_HEIGHT: f32 = 22.0;
/// Width of the centred config panel (old layout, unused).
pub const PANEL_WIDTH: f32 = 330.0;
/// Where the first row starts: below title, tabs and search.
pub const LIST_TOP: f32 = 76.0;

/// X of the value controls: about 17% of the window, at least 172 px so the
/// longest option names fit on the left (measured from the 1920x1051 Java
/// MaLiLib screenshot: 330 px / GUI scale 2 = 165, GUI width 960).
pub fn ctrl_x(width: f32) -> f32 {
    (width * 0.172).floor().max(172.0)
}

/// Width of the value controls: about 23% of the window, 120..=260 px.
pub fn ctrl_w(width: f32) -> f32 {
    (width * 0.23).floor().clamp(120.0, 260.0)
}

/// How many rows fit under the header for a window `h` GUI pixels tall.
pub fn rows_per_page(h: f32) -> usize {
    (((h - LIST_TOP - 16.0) / ROW_HEIGHT).floor() as i64).max(1) as usize
}

/// The values an option-list entry may hold (the Java MaLiLib serialized strings).
pub fn option_values(name: &str) -> &'static [&'static str] {
    match name {
        "configWriteMethod" => &["normal_write", "temp_and_rename"],
        "keyboardType" => &["qwerty", "azerty"],
        "translationMode" => &["vanilla", "malilib", "independent", "off"],
        _ => &[],
    }
}

/// The next value of an option list (the first one when the current value is
/// unknown). None for an option that is not a known list.
pub fn cycle_option(name: &str, current: &str) -> Option<String> {
    let values = option_values(name);
    if values.is_empty() {
        return None;
    }
    let next = match values.iter().position(|v| *v == current) {
        Some(i) => (i + 1) % values.len(),
        None => 0,
    };
    Some(values[next].to_owned())
}

/// What a click on the control does: toggles booleans and hotkeyed booleans,
/// cycles option strings, steps numbers (left half -1, right half +1).
pub fn click_value(name: &str, value: &ConfigValue, right_half: bool) -> Option<ConfigValue> {
    match value {
        ConfigValue::Boolean(b) => Some(ConfigValue::Boolean(!b)),
        ConfigValue::BooleanHotkeyed { enabled, hotkey } => Some(ConfigValue::BooleanHotkeyed {
            enabled: !enabled,
            hotkey: hotkey.clone(),
        }),
        ConfigValue::Integer(n) => {
            let mut v = n + if right_half { 1 } else { -1 };
            if name == "actionbarHudTicks" {
                v = v.clamp(1, 240);
            }
            Some(ConfigValue::Integer(v))
        }
        ConfigValue::Float(f) => {
            let mut v = f + if right_half { 0.5 } else { -0.5 };
            if name == "inGameMessageTimeout" {
                v = v.clamp(0.5, 15.0);
            }
            Some(ConfigValue::Float((v * 100.0).round() / 100.0))
        }
        ConfigValue::String(s) => cycle_option(name, s).map(ConfigValue::String),
        _ => None,
    }
}

/// The caption a control shows for an option value.
pub fn value_text(value: &ConfigValue) -> String {
    match value {
        ConfigValue::Boolean(b) => b.to_string(),
        ConfigValue::Integer(n) => n.to_string(),
        ConfigValue::Float(f) => {
            let s = format!("{f}");
            if s.contains('.') || s.contains('e') || s.contains('E') {
                s
            } else {
                format!("{s}.0")
            }
        }
        ConfigValue::String(s) => s.clone(),
        ConfigValue::Hotkey(h) => {
            if h.keys.is_empty() {
                "-".to_owned()
            } else {
                h.keys.clone()
            }
        }
        ConfigValue::BooleanHotkeyed { enabled, hotkey } => {
            if hotkey.keys.is_empty() {
                enabled.to_string()
            } else {
                format!("{enabled} [{}]", hotkey.keys)
            }
        }
        ConfigValue::Other(_) => "?".to_owned(),
    }
}

/// The value range of a numeric option that MaLiLib shows as a slider.
pub fn range(name: &str) -> Option<(f64, f64)> {
    match name {
        "actionbarHudTicks" => Some((1.0, 240.0)),
        "inGameMessageTimeout" => Some((0.5, 15.0)),
        _ => None,
    }
}

/// Slider position in 0..=1 for a numeric value of an option that has a range.
pub fn ratio(name: &str, value: &ConfigValue) -> Option<f32> {
    let (min, max) = range(name)?;
    let v = match value {
        ConfigValue::Integer(n) => *n as f64,
        ConfigValue::Float(f) => *f,
        _ => return None,
    };
    Some(((v - min) / (max - min)).clamp(0.0, 1.0) as f32)
}

/// The value a slider dragged to a position in 0..=1 stands for.
pub fn slider_value(name: &str, ratio: f32) -> Option<ConfigValue> {
    let (min, max) = range(name)?;
    let r = f64::from(ratio.clamp(0.0, 1.0));
    match name {
        "actionbarHudTicks" => Some(ConfigValue::Integer((min + r * (max - min)).round() as i64)),
        _ => Some(ConfigValue::Float(((min + r * (max - min)) * 100.0).round() / 100.0)),
    }
}

/// Number of pages for a total of options.
pub fn pages(total: usize) -> usize {
    total.div_ceil(ROWS_PER_PAGE).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Hotkey;

    #[test]
    fn toggles_booleans_and_hotkeyed_booleans() {
        assert_eq!(
            click_value("realmsCommonConfig", &ConfigValue::Boolean(true), false),
            Some(ConfigValue::Boolean(false))
        );
        let v = ConfigValue::BooleanHotkeyed {
            enabled: true,
            hotkey: Hotkey { keys: "G".to_owned(), settings: None },
        };
        assert_eq!(
            click_value("enableActionbarMessages", &v, false),
            Some(ConfigValue::BooleanHotkeyed {
                enabled: false,
                hotkey: Hotkey { keys: "G".to_owned(), settings: None },
            })
        );
    }

    #[test]
    fn cycles_option_lists_and_wraps() {
        assert_eq!(cycle_option("keyboardType", "qwerty").as_deref(), Some("azerty"));
        assert_eq!(cycle_option("keyboardType", "azerty").as_deref(), Some("qwerty"));
        assert_eq!(cycle_option("translationMode", "off").as_deref(), Some("vanilla"));
        assert_eq!(cycle_option("configWriteMethod", "temp_and_rename").as_deref(), Some("normal_write"));
        assert_eq!(cycle_option("keyboardType", "UNKNOWN"), Some("qwerty".to_owned()));
        assert_eq!(cycle_option("noSuchOption", "x"), None);
    }

    #[test]
    fn steps_numbers_left_and_right_and_clamps() {
        let v = ConfigValue::Integer(60);
        assert_eq!(click_value("actionbarHudTicks", &v, true), Some(ConfigValue::Integer(61)));
        assert_eq!(click_value("actionbarHudTicks", &v, false), Some(ConfigValue::Integer(59)));
        assert_eq!(click_value("actionbarHudTicks", &ConfigValue::Integer(240), true), Some(ConfigValue::Integer(240)));
        assert_eq!(click_value("actionbarHudTicks", &ConfigValue::Integer(1), false), Some(ConfigValue::Integer(1)));
        assert_eq!(click_value("inGameMessageTimeout", &ConfigValue::Float(5.0), true), Some(ConfigValue::Float(5.5)));
        assert_eq!(click_value("inGameMessageTimeout", &ConfigValue::Float(0.5), false), Some(ConfigValue::Float(0.5)));
    }

    #[test]
    fn hotkeys_are_not_changed_by_a_plain_click() {
        let v = ConfigValue::Hotkey(Hotkey { keys: "A,C".to_owned(), settings: None });
        assert_eq!(click_value("openGuiConfigs", &v, false), None);
    }

    #[test]
    fn captions() {
        assert_eq!(value_text(&ConfigValue::Boolean(true)), "true");
        assert_eq!(value_text(&ConfigValue::Integer(60)), "60");
        assert_eq!(value_text(&ConfigValue::String("qwerty".to_owned())), "qwerty");
        assert_eq!(value_text(&ConfigValue::Hotkey(Hotkey { keys: "A,C".to_owned(), settings: None })), "A,C");
        assert_eq!(
            value_text(&ConfigValue::BooleanHotkeyed {
                enabled: true,
                hotkey: Hotkey { keys: "G".to_owned(), settings: None },
            }),
            "true [G]"
        );
    }

    #[test]
    fn page_count() {
        assert_eq!(pages(0), 1);
        assert_eq!(pages(8), 1);
        assert_eq!(pages(9), 2);
        assert_eq!(pages(15), 2);
    }

    #[test]
    fn slider_positions_and_values() {
        assert_eq!(slider_value("actionbarHudTicks", 0.0), Some(ConfigValue::Integer(1)));
        assert_eq!(slider_value("actionbarHudTicks", 1.0), Some(ConfigValue::Integer(240)));
        assert_eq!(ratio("actionbarHudTicks", &ConfigValue::Integer(60)), Some((60.0 - 1.0) / 239.0));
        assert_eq!(slider_value("inGameMessageTimeout", 0.0), Some(ConfigValue::Float(0.5)));
        assert_eq!(slider_value("inGameMessageTimeout", 1.0), Some(ConfigValue::Float(15.0)));
        assert_eq!(ratio("keyboardType", &ConfigValue::String("qwerty".into())), None);
        assert_eq!(range("configWriteMethod"), None);
    }

    #[test]
    fn layout_follows_the_java_screenshot_proportions() {
        // GUI width 960 (1920 px at scale 2): controls start around x=165..172, width ~220.
        assert!(ctrl_x(960.0) >= 165.0 && ctrl_x(960.0) <= 172.0);
        assert_eq!(ctrl_w(960.0), 220.0);
        assert!(ctrl_x(640.0) >= 172.0);
        assert_eq!(ctrl_w(640.0), 147.0);
        assert_eq!(rows_per_page(400.0), 14);
        assert_eq!(rows_per_page(100.0), 1);
    }
}

