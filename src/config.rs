//! MaLiLib config values and their Gson-compatible JSON shape.
//!
//! Upstream (Java) writes these shapes (see ConfigUtils / IConfigBase in
//! sakura-ryoko/malilib LTS/26.3):
//! - ConfigBoolean           -> JSON bool
//! - ConfigInteger           -> JSON number
//! - ConfigFloat / ConfigDouble -> JSON number
//! - ConfigString            -> JSON string
//! - ConfigOptionList/Values -> JSON string (the option's name)
//! - ConfigHotkey            -> { "keys": "..." } (+ "settings" when modified)
//! - ConfigBooleanHotkeyed   -> { "enabled": bool, "hotkey": { "keys": "..." } }

use crate::json::Json;

/// A colour in Java MaLiLib's `0xAARRGGBB` integer layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u32);

impl Color {
    pub const WHITE: Color = Color(0xFFFF_FFFF);
    pub const TRANSPARENT: Color = Color(0);

    /// Parse the formats accepted by upstream `Color4f.getColorFromString`:
    /// `#`/`0x` followed by 3, 4, 6 or 8 hex digits, or a signed decimal int.
    pub fn parse(input: &str) -> Option<Color> {
        let Some(hex) = input.strip_prefix('#').or_else(|| input.strip_prefix("0x")) else {
            return input.parse::<i32>().ok().map(|v| Color(v as u32));
        };
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(hex, 16).ok()?;
        match hex.len() {
            8 => Some(Color(value)),
            6 => Some(Color(0xFF00_0000 | value)),
            4 => {
                let nibble = |shift: u32| ((value >> shift) & 0xF) * 0x11;
                Some(Color((nibble(12) << 24) | (nibble(8) << 16) | (nibble(4) << 8) | nibble(0)))
            }
            3 => {
                let nibble = |shift: u32| ((value >> shift) & 0xF) * 0x11;
                Some(Color(0xFF00_0000 | (nibble(8) << 16) | (nibble(4) << 8) | nibble(0)))
            }
            _ => None,
        }
    }

    /// Java writes `Color4f.toString()` as uppercase `#AARRGGBB`.
    pub fn to_hex(self) -> String {
        format!("#{:08X}", self.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hotkey {
    pub keys: String,
    pub settings: Option<Json>,
}

impl Hotkey {
    pub fn from_json(v: &Json) -> Hotkey {
        let keys = v.get("keys").and_then(Json::as_str).unwrap_or("").to_owned();
        let settings = v.get("settings").cloned();
        Hotkey { keys, settings }
    }

    pub fn to_json(&self) -> Json {
        let mut members = vec![("keys".to_owned(), Json::String(self.keys.clone()))];
        if let Some(s) = &self.settings {
            members.push(("settings".to_owned(), s.clone()));
        }
        Json::Object(members)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConfigValue {
    Boolean(bool),
    Integer(i64),
    Float(f64),
    String(String),
    Color(Color),
    ColorList(Vec<Color>),
    StringList(Vec<String>),
    OptionList { value: String, allowed: Vec<String> },
    OptionValues { value: String, allowed: Vec<String> },
    Hotkey(Hotkey),
    BooleanHotkeyed { enabled: bool, hotkey: Hotkey },
    /// Any shape this early model does not interpret yet.
    Other(Json),
}

impl ConfigValue {
    pub fn from_json(v: &Json) -> ConfigValue {
        match v {
            Json::Bool(b) => ConfigValue::Boolean(*b),
            Json::Number(n) => {
                let is_int = !n.contains('.') && !n.contains('e') && !n.contains('E');
                if is_int {
                    if let Ok(i) = n.parse::<i64>() {
                        return ConfigValue::Integer(i);
                    }
                }
                match n.parse::<f64>() {
                    Ok(f) => ConfigValue::Float(f),
                    Err(_) => ConfigValue::Other(v.clone()),
                }
            }
            Json::String(s) => ConfigValue::String(s.clone()),
            Json::Array(items) if items.iter().all(|item| matches!(item, Json::String(_))) => {
                ConfigValue::StringList(
                    items.iter().filter_map(Json::as_str).map(str::to_owned).collect(),
                )
            }
            Json::Object(_) => {
                if let Some(Json::Bool(enabled)) = v.get("enabled") {
                    if let Some(hk) = v.get("hotkey") {
                        return ConfigValue::BooleanHotkeyed {
                            enabled: *enabled,
                            hotkey: Hotkey::from_json(hk),
                        };
                    }
                }
                if v.get("keys").is_some() {
                    return ConfigValue::Hotkey(Hotkey::from_json(v));
                }
                ConfigValue::Other(v.clone())
            }
            _ => ConfigValue::Other(v.clone()),
        }
    }

    pub fn to_json(&self) -> Json {
        match self {
            ConfigValue::Boolean(b) => Json::Bool(*b),
            ConfigValue::Integer(i) => Json::Number(i.to_string()),
            ConfigValue::Float(f) => Json::Number(format_float(*f)),
            ConfigValue::String(s) => Json::String(s.clone()),
            ConfigValue::Color(c) => Json::String(c.to_hex()),
            ConfigValue::ColorList(colors) => {
                Json::Array(colors.iter().map(|c| Json::String(c.to_hex())).collect())
            }
            ConfigValue::StringList(items) => {
                Json::Array(items.iter().cloned().map(Json::String).collect())
            }
            ConfigValue::OptionList { value, .. } | ConfigValue::OptionValues { value, .. } => {
                Json::String(value.clone())
            }
            ConfigValue::Hotkey(h) => h.to_json(),
            ConfigValue::BooleanHotkeyed { enabled, hotkey } => Json::Object(vec![
                ("enabled".to_owned(), Json::Bool(*enabled)),
                ("hotkey".to_owned(), hotkey.to_json()),
            ]),
            ConfigValue::Other(v) => v.clone(),
        }
    }
}

/// One config category (Java's top-level group, e.g. "Generic") with its options in order.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ConfigGroup {
    pub name: String,
    pub options: Vec<(String, ConfigValue)>,
}

impl ConfigGroup {
    pub fn get(&self, key: &str) -> Option<&ConfigValue> {
        self.options.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Replace the value of an existing option; returns false when the key is unknown.
    pub fn set(&mut self, key: &str, value: ConfigValue) -> bool {
        if let Some((_, slot)) = self.options.iter_mut().find(|(k, _)| k == key) {
            *slot = value;
            true
        } else {
            false
        }
    }

    /// Insert or replace a member.
    pub fn upsert(&mut self, key: &str, value: ConfigValue) {
        if let Some((_, slot)) = self.options.iter_mut().find(|(k, _)| k == key) {
            *slot = value;
        } else {
            self.options.push((key.to_owned(), value));
        }
    }

    pub fn len(&self) -> usize {
        self.options.len()
    }
}

/// A whole Java Edition MaLiLib config file: top-level groups in order.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ConfigDocument {
    pub groups: Vec<ConfigGroup>,
    /// Top-level members that are not JSON objects, kept verbatim.
    pub extra: Vec<(String, Json)>,
}

impl ConfigDocument {
    pub fn from_json(doc: &Json) -> Option<ConfigDocument> {
        let members = doc.as_object()?;
        let mut out = ConfigDocument::default();
        for (name, value) in members {
            match value.as_object() {
                Some(entries) => out.groups.push(ConfigGroup {
                    name: name.clone(),
                    options: entries
                        .iter()
                        .map(|(k, v)| (k.clone(), ConfigValue::from_json(v)))
                        .collect(),
                }),
                None => out.extra.push((name.clone(), value.clone())),
            }
        }
        Some(out)
    }

    pub fn to_json(&self) -> Json {
        let mut members: Vec<(String, Json)> = self
            .groups
            .iter()
            .map(|g| {
                (
                    g.name.clone(),
                    Json::Object(g.options.iter().map(|(k, v)| (k.clone(), v.to_json())).collect()),
                )
            })
            .collect();
        members.extend(self.extra.iter().cloned());
        Json::Object(members)
    }

    pub fn group(&self, name: &str) -> Option<&ConfigGroup> {
        self.groups.iter().find(|g| g.name == name)
    }

    /// The group called `name`, created empty when the document has none.
    pub fn ensure_group(&mut self, name: &str) -> &mut ConfigGroup {
        if let Some(i) = self.groups.iter().position(|g| g.name == name) {
            &mut self.groups[i]
        } else {
            self.groups.push(ConfigGroup { name: name.to_owned(), options: Vec::new() });
            self.groups.last_mut().expect("just pushed")
        }
    }

    pub fn option(&self, group: &str, key: &str) -> Option<&ConfigValue> {
        self.group(group).and_then(|g| g.get(key))
    }

    pub fn total_options(&self) -> usize {
        self.groups.iter().map(ConfigGroup::len).sum()
    }
}

/// Gson/Java writes a Float as a decimal (`5.0`), not as an integer.
fn format_float(f: f64) -> String {
    let s = f.to_string();
    if s.contains('.') || s.contains('e') || s.contains('E') || !f.is_finite() {
        s
    } else {
        format!("{s}.0")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../tests/fixtures/malilib.json");

    fn generic() -> Json {
        let doc = Json::parse(FIXTURE).expect("fixture parses");
        doc.get("Generic").cloned().expect("Generic object")
    }

    #[test]
    fn parses_the_generic_options_of_the_java_fixture() {
        let g = generic();
        assert_eq!(g.as_object().unwrap().len(), 15);
        assert_eq!(ConfigValue::from_json(g.get("actionbarHudTicks").unwrap()), ConfigValue::Integer(60));
        assert_eq!(ConfigValue::from_json(g.get("configWriteMethod").unwrap()), ConfigValue::String("temp_and_rename".to_owned()));
        assert_eq!(ConfigValue::from_json(g.get("realmsCommonConfig").unwrap()), ConfigValue::Boolean(true));
        assert_eq!(ConfigValue::from_json(g.get("inGameMessageTimeout").unwrap()), ConfigValue::Float(5.0));
        assert_eq!(ConfigValue::from_json(g.get("keyboardType").unwrap()), ConfigValue::String("qwerty".to_owned()));
    }

    #[test]
    fn parses_hotkeys_like_java_malilib() {
        let g = generic();
        assert_eq!(
            ConfigValue::from_json(g.get("openGuiConfigs").unwrap()),
            ConfigValue::Hotkey(Hotkey { keys: "A,C".to_owned(), settings: None })
        );
        assert_eq!(
            ConfigValue::from_json(g.get("enableActionbarMessages").unwrap()),
            ConfigValue::BooleanHotkeyed {
                enabled: true,
                hotkey: Hotkey { keys: String::new(), settings: None }
            }
        );
    }

    #[test]
    fn hotkey_settings_round_trip() {
        let v = Json::parse(r#"{"keys":"G","settings":{"x":1}}"#).unwrap();
        let hk = Hotkey::from_json(&v);
        assert_eq!(hk.settings, Some(Json::parse(r#"{"x":1}"#).unwrap()));
        assert_eq!(hk.to_json(), v);
    }

    #[test]
    fn the_java_fixture_round_trips_through_the_model() {
        let doc = Json::parse(FIXTURE).unwrap();
        let g = doc.get("Generic").unwrap().as_object().unwrap();
        for (k, v) in g {
            let value = ConfigValue::from_json(v);
            assert_eq!(&value.to_json(), v, "round trip of {k}");
        }
    }

    #[test]
    fn document_keeps_groups_and_totals() {
        let doc = Json::parse(FIXTURE).unwrap();
        let cfg = ConfigDocument::from_json(&doc).unwrap();
        assert_eq!(cfg.groups.len(), 5);
        assert_eq!(cfg.group("Generic").unwrap().len(), 15);
        assert_eq!(cfg.total_options(), 15);
        assert_eq!(cfg.option("Generic", "actionbarHudTicks"), Some(&ConfigValue::Integer(60)));
        assert_eq!(cfg.option("Generic", "configWriteMethod"), Some(&ConfigValue::String("temp_and_rename".to_owned())));
    }

    #[test]
    fn document_round_trips_the_whole_fixture() {
        let doc = Json::parse(FIXTURE).unwrap();
        let cfg = ConfigDocument::from_json(&doc).unwrap();
        assert_eq!(cfg.to_json(), doc);
    }

    #[test]
    fn setting_an_option_changes_only_that_option() {
        let doc = Json::parse(FIXTURE).unwrap();
        let mut cfg = ConfigDocument::from_json(&doc).unwrap();
        let g = cfg.groups.iter_mut().find(|g| g.name == "Generic").unwrap();
        assert!(g.set("actionbarHudTicks", ConfigValue::Integer(120)));
        assert!(!g.set("noSuchOption", ConfigValue::Integer(1)));
        assert_eq!(cfg.option("Generic", "actionbarHudTicks"), Some(&ConfigValue::Integer(120)));
        let back = Json::parse(&cfg.to_json().to_string()).unwrap();
        let again = ConfigDocument::from_json(&back).unwrap();
        assert_eq!(again, cfg);
    }

    #[test]
    fn colors_follow_upstream_hex_and_decimal_rules() {
        assert_eq!(Color::parse("#3022FFFF"), Some(Color(0x3022_FFFF)));
        assert_eq!(Color::parse("0x3022FFFF"), Some(Color(0x3022_FFFF)));
        assert_eq!(Color::parse("0x3022ffff").unwrap().to_hex(), "#3022FFFF");
        assert_eq!(Color::parse("#F159"), Some(Color(0xFF11_5599)));
        assert_eq!(Color::parse("#abc"), Some(Color(0xFFAA_BBCC)));
        assert_eq!(Color::parse("#112233"), Some(Color(0xFF11_2233)));
        assert_eq!(Color::parse("-1"), Some(Color(0xFFFF_FFFF)));
        assert_eq!(Color::parse("3050"), Some(Color(3050)));
        // A prefix is mandatory for hex, and only 3/4/6/8 digits are valid.
        assert_eq!(Color::parse("3022FFFF"), None);
        assert_eq!(Color::parse("#12345"), None);
        assert_eq!(Color::parse("0X3022FFFF"), None);
        assert_eq!(Color::parse("#GGGGGG"), None);
        assert_eq!(Color::parse(""), None);
        assert_eq!(Color::TRANSPARENT.to_hex(), "#00000000");
    }

    #[test]
    fn new_value_kinds_use_the_java_json_shapes() {
        let color = ConfigValue::Color(Color(0x3022_FFFF));
        assert_eq!(color.to_json(), Json::String("#3022FFFF".to_owned()));
        let list = ConfigValue::StringList(vec!["a".to_owned(), "b".to_owned()]);
        assert_eq!(list.to_json().to_string(), r#"["a","b"]"#);
        assert_eq!(ConfigValue::from_json(&list.to_json()), list);

        let options = ConfigValue::OptionValues {
            value: "temp_and_rename".to_owned(),
            allowed: vec!["normal_write".to_owned(), "temp_and_rename".to_owned()],
        };
        assert_eq!(options.to_json(), Json::String("temp_and_rename".to_owned()));

        let colors = ConfigValue::ColorList(vec![Color::TRANSPARENT, Color::WHITE]);
        assert_eq!(colors.to_json().to_string(), r##"["#00000000","#FFFFFFFF"]"##);
        // Raw documents keep array strings until the registry knows their type.
        assert_eq!(
            ConfigValue::from_json(&colors.to_json()),
            ConfigValue::StringList(vec!["#00000000".to_owned(), "#FFFFFFFF".to_owned()])
        );
    }
}
