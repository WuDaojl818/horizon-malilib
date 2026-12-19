//! The config screen's model: layout constants, click rules and value edits,
//! kept free of the mod API so they can be unit tested.

use crate::catalog;
use crate::config::{Color, ConfigValue};
use crate::lang;
use crate::registry::ConfigRegistry;

/// Identifies an option across categories; names alone are not assumed unique.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OptionKey {
    pub category: String,
    pub name: String,
}

impl OptionKey {
    pub fn new(category: &str, name: &str) -> Self {
        Self { category: category.to_owned(), name: name.to_owned() }
    }
}

/// An option row in the currently selected tab (and matching the search).
#[derive(Clone, Debug, PartialEq)]
pub struct OptionRow {
    pub key: OptionKey,
    pub value: ConfigValue,
}

/// One tab of the config screen. `None` is the all-categories tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub category: Option<String>,
    pub label: String,
}

/// The tab strip: All first, then each registry category in registration order,
/// matching upstream `MaLiLibConfigGui.ConfigGuiTab`.
pub fn tabs(reg: &ConfigRegistry) -> Vec<Tab> {
    let mut out = vec![Tab { category: None, label: lang::text::TAB_ALL.to_owned() }];
    out.extend(reg.categories.iter().map(|c| Tab {
        category: Some(c.name.clone()),
        label: lang::category_name(&c.name).to_owned(),
    }));
    out
}

/// Apply both filters used by the screen: the selected tab and the search text.
/// `None` means all categories; search still applies inside the selected tab.
pub fn visible_options(reg: &ConfigRegistry, category: Option<&str>, search: &str) -> Vec<OptionRow> {
    let needle = search.to_lowercase();
    reg.categories
        .iter()
        .filter(|group| category.is_none_or(|selected| group.name == selected))
        .flat_map(|group| {
            group
                .options
                .iter()
                .filter(|option| lang::matches_search(&option.name, &needle))
                .map(|option| OptionRow {
                    key: OptionKey::new(&group.name, &option.name),
                    value: option.value.clone(),
                })
        })
        .collect()
}

/// How an inline row editor interprets typed characters and commits its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
    Number,
    Text,
    Color,
    StringList,
    ColorList,
}

impl EditKind {
    pub fn for_value(value: &ConfigValue) -> Option<Self> {
        match value {
            ConfigValue::String(_) => Some(Self::Text),
            ConfigValue::Color(_) => Some(Self::Color),
            ConfigValue::StringList(_) => Some(Self::StringList),
            ConfigValue::ColorList(_) => Some(Self::ColorList),
            _ => None,
        }
    }

    pub fn accepts(self, c: char) -> bool {
        match self {
            Self::Number => c.is_ascii_digit() || matches!(c, '-' | '.' | '+' | 'e' | 'E'),
            Self::Text | Self::StringList => !c.is_control(),
            Self::Color => c.is_ascii_hexdigit() || matches!(c, '#' | 'x' | 'X'),
            Self::ColorList => c.is_ascii_hexdigit() || matches!(c, '#' | 'x' | 'X' | ',' | ' '),
        }
    }

    pub fn max_chars(self) -> usize {
        match self {
            Self::Number | Self::Color => 16,
            Self::Text => 128,
            Self::StringList | Self::ColorList => 256,
        }
    }
}

/// Initial text when an inline editor is opened. String lists use comma
/// separation with CSV-style quoting, keeping the one-field editor lossless.
pub fn edit_buffer(value: &ConfigValue) -> String {
    match value {
        ConfigValue::Color(c) => c.to_hex(),
        ConfigValue::ColorList(colors) => colors.iter().map(|c| c.to_hex()).collect::<Vec<_>>().join(", "),
        ConfigValue::StringList(items) => items.iter().map(|item| quote_list_item(item)).collect::<Vec<_>>().join(", "),
        _ => value_text(value),
    }
}

/// Quote only items that would otherwise be ambiguous in the inline list field.
/// This is CSV-style: double quotes wrap an item and a literal quote is doubled.
fn quote_list_item(item: &str) -> String {
    let needs_quotes = item.is_empty()
        || item.trim() != item
        || item.contains([',', '"', '\n', '\r']);
    if needs_quotes {
        format!("\"{}\"", item.replace('"', "\"\""))
    } else {
        item.to_owned()
    }
}

/// Parse the comma-separated list field. Bare fields are trimmed (and empty
/// fields skipped); quoted fields preserve commas, quotes, spaces and emptiness.
fn parse_string_list(buf: &str) -> Option<Vec<String>> {
    let mut chars = buf.chars().peekable();
    let mut items = Vec::new();
    loop {
        while matches!(chars.peek(), Some(' ' | '\t')) {
            chars.next();
        }
        let Some(&first) = chars.peek() else {
            break;
        };
        if first == '"' {
            chars.next();
            let mut item = String::new();
            let mut closed = false;
            while let Some(c) = chars.next() {
                if c == '"' {
                    if chars.peek() == Some(&'"') {
                        chars.next();
                        item.push('"');
                    } else {
                        closed = true;
                        break;
                    }
                } else {
                    item.push(c);
                }
            }
            if !closed {
                return None;
            }
            while matches!(chars.peek(), Some(' ' | '\t')) {
                chars.next();
            }
            items.push(item);
            match chars.peek() {
                Some(',') => {
                    chars.next();
                }
                None => break,
                _ => return None,
            }
        } else {
            let mut item = String::new();
            while let Some(&c) = chars.peek() {
                if c == ',' {
                    break;
                }
                if c == '"' {
                    return None;
                }
                item.push(c);
                chars.next();
            }
            let trimmed = item.trim();
            if !trimmed.is_empty() {
                items.push(trimmed.to_owned());
            }
            if chars.peek() == Some(&',') {
                chars.next();
            }
        }
    }
    Some(items)
}

/// Parse an inline editor's buffer into an option value. `None` rejects the
/// whole edit (bad number/colour, or the wrong kind for the current value).
pub fn commit_edit(name: &str, current: &ConfigValue, kind: EditKind, buf: &str) -> Option<ConfigValue> {
    match (kind, current) {
        (EditKind::Number, ConfigValue::Integer(_)) => {
            let mut v = buf.trim().parse::<i64>().ok()?;
            if let Some((min, max)) = range(name) {
                v = v.clamp(min as i64, max as i64);
            }
            Some(ConfigValue::Integer(v))
        }
        (EditKind::Number, ConfigValue::Float(_)) => {
            let mut v = buf.trim().parse::<f64>().ok()?;
            if !v.is_finite() {
                return None;
            }
            if let Some((min, max)) = range(name) {
                v = v.clamp(min, max);
            }
            Some(ConfigValue::Float(v))
        }
        (EditKind::Text, ConfigValue::String(_)) => Some(ConfigValue::String(buf.to_owned())),
        (EditKind::Color, ConfigValue::Color(_)) => Color::parse(buf.trim()).map(ConfigValue::Color),
        (EditKind::StringList, ConfigValue::StringList(_)) => {
            parse_string_list(buf).map(ConfigValue::StringList)
        }
        (EditKind::ColorList, ConfigValue::ColorList(_)) => {
            let mut colors = Vec::new();
            for token in buf.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                colors.push(Color::parse(token)?);
            }
            Some(ConfigValue::ColorList(colors))
        }
        _ => None,
    }
}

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
    catalog::allowed_values(name)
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

fn cycle_choice(allowed: &[String], current: &str) -> Option<String> {
    if allowed.is_empty() {
        return None;
    }
    let next = match allowed.iter().position(|v| v == current) {
        Some(i) => (i + 1) % allowed.len(),
        None => 0,
    };
    Some(allowed[next].clone())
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
            let step = if right_half { 1 } else { -1 };
            let mut v = n.saturating_add(step);
            if let Some((min, max)) = range(name) {
                v = v.clamp(min as i64, max as i64);
            }
            Some(ConfigValue::Integer(v))
        }
        ConfigValue::Float(f) => {
            let mut v = f + if right_half { 0.5 } else { -0.5 };
            if let Some((min, max)) = range(name) {
                v = v.clamp(min, max);
            }
            Some(ConfigValue::Float((v * 100.0).round() / 100.0))
        }
        ConfigValue::OptionList { value, allowed } => cycle_choice(allowed, value)
            .map(|value| ConfigValue::OptionList { value, allowed: allowed.clone() }),
        ConfigValue::OptionValues { value, allowed } => cycle_choice(allowed, value)
            .map(|value| ConfigValue::OptionValues { value, allowed: allowed.clone() }),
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
        ConfigValue::Color(c) => c.to_hex(),
        ConfigValue::ColorList(colors) => {
            if colors.is_empty() {
                "[]".to_owned()
            } else {
                colors.iter().map(|c| c.to_hex()).collect::<Vec<_>>().join(", ")
            }
        }
        ConfigValue::StringList(items) => {
            if items.is_empty() {
                "[]".to_owned()
            } else {
                items.join(", ")
            }
        }
        ConfigValue::OptionList { value, .. } | ConfigValue::OptionValues { value, .. } => value.clone(),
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
    catalog::number_range(name)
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
    let value = min + r * (max - min);
    match name {
        "actionbarHudTicks" | "testInteger" | "testBundlePreviewWidth" => {
            Some(ConfigValue::Integer(value.round() as i64))
        }
        _ => Some(ConfigValue::Float((value * 100.0).round() / 100.0)),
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

    #[test]
    fn tabs_follow_registry_order_with_upstream_chinese_captions() {
        let reg = catalog::defaults();
        let tabs = tabs(&reg);
        assert_eq!(
            tabs.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(),
            vec!["全部", "通用", "调试", "测试", "测试快捷键", "实验性功能"]
        );
        assert_eq!(tabs[0].category, None);
        assert_eq!(tabs[1].category.as_deref(), Some("Generic"));
        assert_eq!(tabs[4].category.as_deref(), Some("TestHotkeys"));
        assert_eq!(tabs[5].category.as_deref(), Some("Experimental"));
    }

    #[test]
    fn tab_and_search_filters_are_both_applied() {
        let reg = catalog::defaults();
        assert_eq!(visible_options(&reg, None, "").len(), 49);
        assert_eq!(visible_options(&reg, Some("Generic"), "").len(), 16);
        assert_eq!(visible_options(&reg, Some("Debug"), "").len(), 7);
        assert_eq!(visible_options(&reg, Some("TestOptions"), "").len(), 17);
        assert_eq!(visible_options(&reg, Some("TestHotkeys"), "").len(), 6);
        assert_eq!(visible_options(&reg, Some("Experimental"), "").len(), 3);
        assert_eq!(visible_options(&reg, Some("NoSuchGroup"), "").len(), 0);

        // Search is scoped to the active tab: the colour test options do not
        // leak into Generic, and Chinese labels are searchable.
        assert_eq!(visible_options(&reg, Some("Generic"), "颜色").len(), 0);
        let colors = visible_options(&reg, Some("TestOptions"), "颜色");
        assert_eq!(colors.len(), 2);
        assert_eq!(colors[0].key, OptionKey::new("TestOptions", "testColor"));
        assert_eq!(colors[1].key, OptionKey::new("TestOptions", "testColorList"));

        let found = visible_options(&reg, Some("Generic"), "gui");
        assert_eq!(found.iter().map(|r| r.key.name.as_str()).collect::<Vec<_>>(), vec!["openGuiConfigs"]);
    }

    #[test]
    fn option_enums_cycle_through_their_registered_values_and_other_values_stay_text() {
        let list = ConfigValue::OptionList {
            value: "rfc1123".to_owned(),
            allowed: vec!["rfc1123".to_owned(), "time_only".to_owned()],
        };
        assert_eq!(
            click_value("testDateTimeList", &list, false),
            Some(ConfigValue::OptionList {
                value: "time_only".to_owned(),
                allowed: vec!["rfc1123".to_owned(), "time_only".to_owned()],
            })
        );
        let values = ConfigValue::OptionValues {
            value: "temp_and_rename".to_owned(),
            allowed: vec!["normal_write".to_owned(), "temp_and_rename".to_owned()],
        };
        assert_eq!(
            click_value("configWriteMethod", &values, false),
            Some(ConfigValue::OptionValues {
                value: "normal_write".to_owned(),
                allowed: vec!["normal_write".to_owned(), "temp_and_rename".to_owned()],
            })
        );
        assert_eq!(click_value("testString", &ConfigValue::String("x".to_owned()), false), None);
        assert_eq!(click_value("testColor", &ConfigValue::Color(Color::WHITE), false), None);
    }

    #[test]
    fn inline_editors_parse_and_clamp_all_supported_value_kinds() {
        assert_eq!(
            commit_edit("actionbarHudTicks", &ConfigValue::Integer(60), EditKind::Number, " 999 "),
            Some(ConfigValue::Integer(240))
        );
        assert_eq!(commit_edit("testInteger", &ConfigValue::Integer(5), EditKind::Number, "x"), None);
        assert_eq!(
            commit_edit("testDouble", &ConfigValue::Float(0.5), EditKind::Number, "99"),
            Some(ConfigValue::Float(15.0))
        );
        assert_eq!(commit_edit("testString", &ConfigValue::String(String::new()), EditKind::Text, "中文"), Some(ConfigValue::String("中文".to_owned())));
        assert_eq!(
            commit_edit("testColor", &ConfigValue::Color(Color::WHITE), EditKind::Color, "0x80112233"),
            Some(ConfigValue::Color(Color(0x8011_2233)))
        );
        assert_eq!(commit_edit("testColor", &ConfigValue::Color(Color::WHITE), EditKind::Color, "bad"), None);
        assert_eq!(
            commit_edit("testStringList", &ConfigValue::StringList(Vec::new()), EditKind::StringList, " alpha, beta ,, "),
            Some(ConfigValue::StringList(vec!["alpha".to_owned(), "beta".to_owned()]))
        );
        assert_eq!(
            commit_edit("testColorList", &ConfigValue::ColorList(Vec::new()), EditKind::ColorList, "#FF000000, 0x112233"),
            Some(ConfigValue::ColorList(vec![Color(0xFF00_0000), Color(0xFF11_2233)]))
        );
        assert_eq!(commit_edit("testColorList", &ConfigValue::ColorList(Vec::new()), EditKind::ColorList, "#FF000000, nope"), None);
        assert_eq!(commit_edit("testStringList", &ConfigValue::StringList(Vec::new()), EditKind::Text, "x"), None);
    }

    #[test]
    fn inline_string_list_editor_round_trips_tricky_java_values() {
        let original = ConfigValue::StringList(vec![
            "alpha".to_owned(),
            "beta,gamma".to_owned(),
            String::new(),
            "  spaced  ".to_owned(),
            "say \"hi\"".to_owned(),
        ]);
        let buffer = edit_buffer(&original);
        assert_eq!(buffer, "alpha, \"beta,gamma\", \"\", \"  spaced  \", \"say \"\"hi\"\"\"");
        assert_eq!(
            commit_edit("testStringList", &ConfigValue::StringList(Vec::new()), EditKind::StringList, &buffer),
            Some(original)
        );
        // A malformed quoted field rejects the whole edit rather than losing data.
        assert_eq!(commit_edit("testStringList", &ConfigValue::StringList(Vec::new()), EditKind::StringList, "alpha, \"unterminated"), None);
        assert_eq!(commit_edit("testStringList", &ConfigValue::StringList(Vec::new()), EditKind::StringList, "\"a\" trailing"), None);
    }

    #[test]
    fn typed_captions_edit_buffers_and_more_sliders() {
        let color = ConfigValue::Color(Color(0x3022_FFFF));
        assert_eq!(value_text(&color), "#3022FFFF");
        assert_eq!(edit_buffer(&color), "#3022FFFF");
        let strings = ConfigValue::StringList(vec!["a".to_owned(), "b".to_owned()]);
        assert_eq!(value_text(&strings), "a, b");
        assert_eq!(edit_buffer(&strings), "a, b");
        assert_eq!(value_text(&ConfigValue::StringList(Vec::new())), "[]");
        let colors = ConfigValue::ColorList(vec![Color::TRANSPARENT, Color::WHITE]);
        assert_eq!(value_text(&colors), "#00000000, #FFFFFFFF");
        assert_eq!(edit_buffer(&colors), "#00000000, #FFFFFFFF");
        assert_eq!(
            value_text(&ConfigValue::OptionValues { value: "normal_write".to_owned(), allowed: Vec::new() }),
            "normal_write"
        );

        assert_eq!(range("testDouble"), Some((0.0, 15.0)));
        assert_eq!(slider_value("testInteger", 1.0), Some(ConfigValue::Integer(10)));
        assert_eq!(slider_value("testBundlePreviewWidth", 0.0), Some(ConfigValue::Integer(6)));
        assert_eq!(slider_value("testDouble", 1.0), Some(ConfigValue::Float(15.0)));
        assert_eq!(click_value("testBundlePreviewWidth", &ConfigValue::Integer(9), true), Some(ConfigValue::Integer(9)));
        assert_eq!(click_value("testInteger", &ConfigValue::Integer(5), false), Some(ConfigValue::Integer(4)));
    }
}
