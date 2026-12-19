//! The MaLiLib config registry: mod-defined options with defaults, loaded from
//! and saved to a Java Edition config document.
//!
//! Mirrors MaLiLib's IConfigBase / IConfigHandler flow: a mod declares its
//! options (category + name + default), the file only fills in the values it
//! has, and saving writes the current values back while leaving unknown file
//! members untouched.

use crate::config::{Color as Rgba, ConfigDocument, ConfigValue};
use crate::catalog;

#[derive(Clone, Debug)]
pub struct ConfigOptionDef {
    pub name: String,
    pub default: ConfigValue,
    pub value: ConfigValue,
}

#[derive(Clone, Debug, Default)]
pub struct ConfigCategory {
    pub name: String,
    pub options: Vec<ConfigOptionDef>,
}

impl ConfigCategory {
    pub fn new(name: &str) -> Self {
        Self { name: name.to_owned(), options: Vec::new() }
    }

    pub fn option(&mut self, name: &str, default: ConfigValue) -> &mut Self {
        self.options.push(ConfigOptionDef {
            name: name.to_owned(),
            value: default.clone(),
            default,
        });
        self
    }

    pub fn get(&self, name: &str) -> Option<&ConfigValue> {
        self.options.iter().find(|o| o.name == name).map(|o| &o.value)
    }

    pub fn set(&mut self, name: &str, value: ConfigValue) -> bool {
        if let Some(o) = self.options.iter_mut().find(|o| o.name == name) {
            o.value = value;
            true
        } else {
            false
        }
    }

    pub fn reset_defaults(&mut self) {
        for o in &mut self.options {
            o.value = o.default.clone();
        }
    }

    /// Apply the values found in `doc` for this category. Returns the number of
    /// options whose value was taken from the document.
    pub fn load(&mut self, doc: &ConfigDocument) -> usize {
        let Some(group) = doc.group(&self.name) else {
            return 0;
        };
        let mut applied = 0;
        for option in &mut self.options {
            if let Some(v) = group.get(&option.name) {
                if let Some(value) = coerce_loaded(&option.name, &option.default, v) {
                    option.value = value;
                    applied += 1;
                }
            }
        }
        applied
    }

    /// Write this category's current values into `doc`, creating the group or
    /// options that the document does not have yet. Returns the number written.
    pub fn save(&self, doc: &mut ConfigDocument) -> usize {
        let group = doc.ensure_group(&self.name);
        for option in &self.options {
            group.upsert(&option.name, option.value.clone());
        }
        self.options.len()
    }
}

#[derive(Clone, Debug, Default)]
pub struct ConfigRegistry {
    pub categories: Vec<ConfigCategory>,
}

impl ConfigRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn category(&mut self, name: &str) -> &mut ConfigCategory {
        if let Some(i) = self.categories.iter().position(|c| c.name == name) {
            &mut self.categories[i]
        } else {
            self.categories.push(ConfigCategory::new(name));
            self.categories.last_mut().expect("just pushed")
        }
    }

    pub fn get(&self, category: &str, name: &str) -> Option<&ConfigValue> {
        self.categories.iter().find(|c| c.name == category).and_then(|c| c.get(name))
    }

    pub fn set(&mut self, category: &str, name: &str, value: ConfigValue) -> bool {
        self.categories
            .iter_mut()
            .find(|c| c.name == category)
            .is_some_and(|c| c.set(name, value))
    }

    pub fn option_mut(&mut self, category: &str, name: &str) -> Option<&mut ConfigOptionDef> {
        self.categories
            .iter_mut()
            .find(|c| c.name == category)?
            .options
            .iter_mut()
            .find(|o| o.name == name)
    }

    /// Put one option back to its registered default.
    pub fn reset_option(&mut self, category: &str, name: &str) -> bool {
        if let Some(o) = self.option_mut(category, name) {
            o.value = o.default.clone();
            true
        } else {
            false
        }
    }

    pub fn total(&self) -> usize {
        self.categories.iter().map(|c| c.options.len()).sum()
    }

    pub fn reset_defaults(&mut self) {
        for c in &mut self.categories {
            c.reset_defaults();
        }
    }

    pub fn load(&mut self, doc: &ConfigDocument) -> usize {
        self.categories.iter_mut().map(|c| c.load(doc)).sum()
    }

    pub fn save(&self, doc: &mut ConfigDocument) -> usize {
        self.categories.iter().map(|c| c.save(doc)).sum()
    }

    /// Parse a Java config document and load the registered options from it.
    pub fn load_str(&mut self, text: &str) -> Result<usize, String> {
        let value = crate::json::Json::parse(text)?;
        let doc = ConfigDocument::from_json(&value).ok_or_else(|| "not a JSON object".to_owned())?;
        Ok(self.load(&doc))
    }
}

/// Convert a value parsed from JSON into the registered option's type. The
/// JSON model only knows primitive shapes (a colour and an enum are both a
/// string), so colours, lists and option enums are interpreted here against
/// the registered default, the same way Java's option subclasses read Gson.
fn coerce_loaded(name: &str, registered: &ConfigValue, parsed: &ConfigValue) -> Option<ConfigValue> {
    use ConfigValue::*;
    match (registered, parsed) {
        (Boolean(_), Boolean(b)) => Some(Boolean(*b)),
        (Integer(_), Integer(i)) => Some(Integer(clamp_integer(name, *i))),
        (Float(_), Float(f)) => Some(Float(clamp_float(name, *f))),
        // Gson's getAsDouble accepts an integral number for a float option.
        (Float(_), Integer(i)) => Some(Float(clamp_float(name, *i as f64))),
        (String(_), String(s)) => Some(String(s.clone())),
        // ConfigColor and ConfigColorList accept any primitive in Java; in the
        // Java-written format they are strings, with fixed invalid fallbacks.
        (Color(_), String(s)) => Some(Color(Rgba::parse(s).unwrap_or(Rgba::WHITE))),
        (ColorList(_), StringList(items)) => Some(ColorList(
            items.iter().map(|s| Rgba::parse(s).unwrap_or(Rgba::TRANSPARENT)).collect(),
        )),
        (StringList(_), StringList(items)) => Some(StringList(items.clone())),
        (OptionList { value: default, allowed }, String(s)) => {
            let value = find_choice(allowed, s).unwrap_or_else(|| default.clone());
            Some(OptionList { value, allowed: allowed.clone() })
        }
        (OptionValues { allowed, .. }, String(s)) => {
            // ConfigOptionValues falls back to the first entry, which is not
            // necessarily its default (configWriteMethod defaults to the second).
            let value = find_choice(allowed, s)
                .or_else(|| allowed.first().cloned())
                .unwrap_or_default();
            Some(OptionValues { value, allowed: allowed.clone() })
        }
        (Hotkey(_), Hotkey(hk)) => Some(Hotkey(hk.clone())),
        (BooleanHotkeyed { .. }, BooleanHotkeyed { enabled, hotkey }) => Some(BooleanHotkeyed {
            enabled: *enabled,
            hotkey: hotkey.clone(),
        }),
        (Other(_), Other(v)) => Some(Other(v.clone())),
        _ => None,
    }
}

fn find_choice(allowed: &[String], value: &str) -> Option<String> {
    allowed.iter().find(|entry| entry.eq_ignore_ascii_case(value)).cloned()
}

fn clamp_integer(name: &str, value: i64) -> i64 {
    match catalog::number_range(name) {
        Some((min, max)) => value.clamp(min as i64, max as i64),
        None => value,
    }
}

fn clamp_float(name: &str, value: f64) -> f64 {
    if !value.is_finite() {
        return value;
    }
    match catalog::number_range(name) {
        Some((min, max)) => value.clamp(min, max),
        None => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Color, Hotkey};
    use crate::json::Json;

    const FIXTURE: &str = include_str!("../tests/fixtures/malilib.json");
    const EXTRA_FIXTURE: &str = include_str!("../tests/fixtures/malilib-extra.json");

    fn none() -> Hotkey {
        Hotkey { keys: String::new(), settings: None }
    }

    fn defaults() -> ConfigRegistry {
        let mut reg = ConfigRegistry::new();
        reg.category("Generic")
            .option("actionbarHudTicks", ConfigValue::Integer(10))
            .option("configWriteMethod", ConfigValue::OptionValues {
                value: "normal_write".to_owned(),
                allowed: vec!["normal_write".to_owned(), "temp_and_rename".to_owned()],
            })
            .option("enableActionbarMessages", ConfigValue::BooleanHotkeyed { enabled: false, hotkey: none() })
            .option("inGameMessageTimeout", ConfigValue::Float(1.0))
            .option("keyboardType", ConfigValue::OptionList {
                value: "qwerty".to_owned(),
                allowed: vec!["qwerty".to_owned(), "azerty".to_owned()],
            })
            .option("openGuiConfigs", ConfigValue::Hotkey(none()))
            .option("realmsCommonConfig", ConfigValue::Boolean(false));
        reg
    }

    #[test]
    fn loads_matching_values_from_the_java_fixture() {
        let mut reg = defaults();
        let applied = reg.load_str(FIXTURE).unwrap();
        assert_eq!(applied, 7);
        assert_eq!(reg.get("Generic", "actionbarHudTicks"), Some(&ConfigValue::Integer(60)));
        assert_eq!(
            reg.get("Generic", "configWriteMethod"),
            Some(&ConfigValue::OptionValues {
                value: "temp_and_rename".to_owned(),
                allowed: vec!["normal_write".to_owned(), "temp_and_rename".to_owned()],
            })
        );
        assert_eq!(reg.get("Generic", "inGameMessageTimeout"), Some(&ConfigValue::Float(5.0)));
        assert_eq!(reg.get("Generic", "realmsCommonConfig"), Some(&ConfigValue::Boolean(true)));
        assert_eq!(
            reg.get("Generic", "openGuiConfigs"),
            Some(&ConfigValue::Hotkey(Hotkey { keys: "A,C".to_owned(), settings: None }))
        );
    }

    #[test]
    fn a_value_of_the_wrong_type_is_not_taken() {
        let mut reg = ConfigRegistry::new();
        reg.category("Generic").option("realmsCommonConfig", ConfigValue::Boolean(false));
        let applied = reg.load_str(r#"{"Generic":{"realmsCommonConfig":"yes"}}"#).unwrap();
        assert_eq!(applied, 0);
        assert_eq!(reg.get("Generic", "realmsCommonConfig"), Some(&ConfigValue::Boolean(false)));
    }

    #[test]
    fn missing_options_keep_their_defaults() {
        let mut reg = defaults();
        let applied = reg.load_str(r#"{"Generic":{"actionbarHudTicks":90}}"#).unwrap();
        assert_eq!(applied, 1);
        assert_eq!(reg.get("Generic", "actionbarHudTicks"), Some(&ConfigValue::Integer(90)));
        assert_eq!(
            reg.get("Generic", "keyboardType"),
            Some(&ConfigValue::OptionList {
                value: "qwerty".to_owned(),
                allowed: vec!["qwerty".to_owned(), "azerty".to_owned()],
            })
        );
    }

    #[test]
    fn reset_defaults_restores_every_registered_option() {
        let mut reg = defaults();
        reg.load_str(FIXTURE).unwrap();
        reg.reset_defaults();
        assert_eq!(reg.get("Generic", "actionbarHudTicks"), Some(&ConfigValue::Integer(10)));
        assert_eq!(reg.get("Generic", "realmsCommonConfig"), Some(&ConfigValue::Boolean(false)));
    }

    #[test]
    fn save_writes_current_values_and_keeps_unknown_members() {
        let mut reg = defaults();
        reg.load_str(FIXTURE).unwrap();
        assert!(reg.set("Generic", "actionbarHudTicks", ConfigValue::Integer(120)));
        let doc0 = Json::parse(FIXTURE).unwrap();
        let mut doc = ConfigDocument::from_json(&doc0).unwrap();
        let written = reg.save(&mut doc);
        assert_eq!(written, 7);
        let reread = Json::parse(&doc.to_json().to_string()).unwrap();
        let generic = reread.get("Generic").unwrap();
        assert_eq!(generic.get("actionbarHudTicks").unwrap().as_i64(), Some(120));
        // Unregistered members in the file are preserved.
        assert!(generic.get("enableNetworkStatusMessages").is_some());
        assert!(reread.get("Debug").is_some());
        // A fresh registry loading the saved file sees the change.
        let mut reg2 = defaults();
        reg2.load(&ConfigDocument::from_json(&reread).unwrap());
        assert_eq!(reg2.get("Generic", "actionbarHudTicks"), Some(&ConfigValue::Integer(120)));
    }

    #[test]
    fn typed_values_are_interpreted_against_the_registered_default() {
        let mut reg = catalog::defaults();
        let doc0 = Json::parse(EXTRA_FIXTURE).unwrap();
        let doc = ConfigDocument::from_json(&doc0).unwrap();
        reg.load(&doc);

        // Enum spellings are case-insensitive on read and canonicalized to the
        // lowercase strings Java writes back.
        assert_eq!(
            reg.get("Generic", "configWriteMethod"),
            Some(&ConfigValue::OptionValues {
                value: "normal_write".to_owned(),
                allowed: vec!["normal_write".to_owned(), "temp_and_rename".to_owned()],
            })
        );
        assert_eq!(
            reg.get("Generic", "keyboardType"),
            Some(&ConfigValue::OptionList {
                value: "azerty".to_owned(),
                allowed: vec!["qwerty".to_owned(), "azerty".to_owned()],
            })
        );
        assert_eq!(reg.get("TestOptions", "testOptionList"), Some(&ConfigValue::OptionList {
            value: "test2".to_owned(),
            allowed: vec!["test1".to_owned(), "test2".to_owned()],
        }));
        assert_eq!(reg.get("Generic", "translationLanguage"), Some(&ConfigValue::OptionList {
            value: "zh_cn".to_owned(),
            allowed: catalog::TRANSLATION_LANGUAGES.iter().map(|v| (*v).to_owned()).collect(),
        }));

        assert_eq!(reg.get("TestOptions", "testColor"), Some(&ConfigValue::Color(Color(0x80A1_B2C3))));
        assert_eq!(
            reg.get("TestOptions", "testColorList"),
            Some(&ConfigValue::ColorList(vec![Color(0xFF00_0000), Color::TRANSPARENT, Color::WHITE]))
        );
        assert_eq!(
            reg.get("TestOptions", "testStringList"),
            Some(&ConfigValue::StringList(vec![
                "alpha".to_owned(),
                "beta,gamma".to_owned(),
                String::new(),
                "  spaced  ".to_owned(),
            ]))
        );
        assert_eq!(reg.get("TestOptions", "testString"), Some(&ConfigValue::String("配置文件".to_owned())));

        // Numeric load clamps like Java ConfigInteger/ConfigDouble/ConfigFloat.
        assert_eq!(reg.get("TestOptions", "testInteger"), Some(&ConfigValue::Integer(7)));
        assert_eq!(reg.get("TestOptions", "testDouble"), Some(&ConfigValue::Float(15.0)));
        assert_eq!(reg.get("TestOptions", "testFloat"), Some(&ConfigValue::Float(0.0)));
    }

    #[test]
    fn full_catalog_saves_new_types_and_preserves_every_unknown_member() {
        let mut reg = catalog::defaults();
        assert_eq!(reg.total(), 49);
        let original = Json::parse(EXTRA_FIXTURE).unwrap();
        let mut doc = ConfigDocument::from_json(&original).unwrap();
        reg.load(&doc);
        assert_eq!(reg.save(&mut doc), 49);

        let saved = Json::parse(&doc.to_json().to_string()).unwrap();
        assert_eq!(saved.get("topLevelUnknown").unwrap().as_i64(), Some(42));
        assert!(saved.get("UnknownGroup").is_some());
        assert!(saved.get("TestEnumToggles").is_some());
        assert!(saved.get("TestEnumHotkeys").is_some());
        assert!(saved.get("Debug").unwrap().get("unknownDebugMember").is_some());
        assert!(saved.get("Generic").unwrap().get("unknownGenericMember").is_some());
        assert!(saved.get("TestOptions").unwrap().get("testUnknownTable").is_some());
        assert!(saved.get("TestHotkeys").unwrap().get("testUnknownHotkey").is_some());
        // New values use Java's exact JSON shapes.
        let test = saved.get("TestOptions").unwrap();
        assert_eq!(test.get("testColor").unwrap().as_str(), Some("#80A1B2C3"));
        assert_eq!(
            test.get("testColorList").unwrap().to_string(),
            r###"["#FF000000","#00000000","#FFFFFFFF"]"###
        );
        assert_eq!(
            test.get("testStringList").unwrap().to_string(),
            r###"["alpha","beta,gamma","","  spaced  "]"###
        );
        assert_eq!(saved.get("Generic").unwrap().get("configWriteMethod").unwrap().as_str(), Some("normal_write"));
        assert_eq!(test.get("testDouble").unwrap().to_string(), "15.0");
        assert_eq!(test.get("testFloat").unwrap().to_string(), "0.0");

        // The saved Java-shaped file loads back into an identical registry.
        let mut again = catalog::defaults();
        let applied = again.load(&ConfigDocument::from_json(&saved).unwrap());
        assert_eq!(applied, 49);
        for (a, b) in reg.categories.iter().zip(&again.categories) {
            assert_eq!(a.name, b.name);
            for (left, right) in a.options.iter().zip(&b.options) {
                assert_eq!(left.name, right.name);
                assert_eq!(left.value, right.value, "{}.{}", a.name, left.name);
            }
        }
    }

    #[test]
    fn option_values_fall_back_like_upstream_and_wrong_shapes_are_ignored() {
        let mut reg = ConfigRegistry::new();
        reg.category("Generic")
            .option("configWriteMethod", ConfigValue::OptionValues {
                value: "temp_and_rename".to_owned(),
                allowed: vec!["normal_write".to_owned(), "temp_and_rename".to_owned()],
            })
            .option("keyboardType", ConfigValue::OptionList {
                value: "qwerty".to_owned(),
                allowed: vec!["qwerty".to_owned(), "azerty".to_owned()],
            })
            .option("testStringList", ConfigValue::StringList(Vec::new()));
        let doc = ConfigDocument::from_json(&Json::parse(
            r#"{"Generic":{"configWriteMethod":"nonsense","keyboardType":"NONSENSE","testStringList":"not a list"}}"#,
        ).unwrap()).unwrap();
        assert_eq!(reg.load(&doc), 2);
        // ConfigOptionValues invalid -> first allowed; keyboard enum invalid -> its default.
        assert_eq!(reg.get("Generic", "configWriteMethod"), Some(&ConfigValue::OptionValues {
            value: "normal_write".to_owned(),
            allowed: vec!["normal_write".to_owned(), "temp_and_rename".to_owned()],
        }));
        assert_eq!(reg.get("Generic", "keyboardType"), Some(&ConfigValue::OptionList {
            value: "qwerty".to_owned(),
            allowed: vec!["qwerty".to_owned(), "azerty".to_owned()],
        }));
        assert_eq!(reg.get("Generic", "testStringList"), Some(&ConfigValue::StringList(Vec::new())));
    }
}
