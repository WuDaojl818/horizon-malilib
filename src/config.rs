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
            ConfigValue::Hotkey(h) => h.to_json(),
            ConfigValue::BooleanHotkeyed { enabled, hotkey } => Json::Object(vec![
                ("enabled".to_owned(), Json::Bool(*enabled)),
                ("hotkey".to_owned(), hotkey.to_json()),
            ]),
            ConfigValue::Other(v) => v.clone(),
        }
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
        assert_eq!(ConfigValue::from_json(g.get("configWriteMethod").unwrap()), ConfigValue::String("TEMP_AND_RENAME".to_owned()));
        assert_eq!(ConfigValue::from_json(g.get("realmsCommonConfig").unwrap()), ConfigValue::Boolean(true));
        assert_eq!(ConfigValue::from_json(g.get("inGameMessageTimeout").unwrap()), ConfigValue::Float(5.0));
        assert_eq!(ConfigValue::from_json(g.get("keyboardType").unwrap()), ConfigValue::String("QWERTY".to_owned()));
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
}
