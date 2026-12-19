//! The MaLiLib config registry: mod-defined options with defaults, loaded from
//! and saved to a Java Edition config document.
//!
//! Mirrors MaLiLib's IConfigBase / IConfigHandler flow: a mod declares its
//! options (category + name + default), the file only fills in the values it
//! has, and saving writes the current values back while leaving unknown file
//! members untouched.

use crate::config::{ConfigDocument, ConfigValue};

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
                if same_kind(&option.default, v) {
                    option.value = v.clone();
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

fn same_kind(a: &ConfigValue, b: &ConfigValue) -> bool {
    matches!(
        (a, b),
        (ConfigValue::Boolean(_), ConfigValue::Boolean(_))
            | (ConfigValue::Integer(_), ConfigValue::Integer(_))
            | (ConfigValue::Float(_), ConfigValue::Float(_))
            | (ConfigValue::String(_), ConfigValue::String(_))
            | (ConfigValue::Hotkey(_), ConfigValue::Hotkey(_))
            | (ConfigValue::BooleanHotkeyed { .. }, ConfigValue::BooleanHotkeyed { .. })
            | (ConfigValue::Other(_), ConfigValue::Other(_))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Hotkey;
    use crate::json::Json;

    const FIXTURE: &str = include_str!("../tests/fixtures/malilib.json");

    fn none() -> Hotkey {
        Hotkey { keys: String::new(), settings: None }
    }

    fn defaults() -> ConfigRegistry {
        let mut reg = ConfigRegistry::new();
        reg.category("Generic")
            .option("actionbarHudTicks", ConfigValue::Integer(10))
            .option("configWriteMethod", ConfigValue::String("WRITE_TO_TEMP".to_owned()))
            .option("enableActionbarMessages", ConfigValue::BooleanHotkeyed { enabled: false, hotkey: none() })
            .option("inGameMessageTimeout", ConfigValue::Float(1.0))
            .option("keyboardType", ConfigValue::String("qwerty".to_owned()))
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
            Some(&ConfigValue::String("temp_and_rename".to_owned()))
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
        assert_eq!(reg.get("Generic", "keyboardType"), Some(&ConfigValue::String("qwerty".to_owned())));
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
}
