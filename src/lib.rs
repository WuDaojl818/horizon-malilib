//! MaLiLib for Horizon — proof of concept.
//!
//! Reads the Java Edition MaLiLib config file (`malilib.json`, the Gson layout
//! that MaLiLib writes) through Horizon's mod-bound config file service,
//! loads the registered Generic options from it with MaLiLib's defaults, and
//! draws a one-line HUD report.
#![allow(dead_code)]

use mod_api::{ClientHost, ConfigPath, GuiRenderPostEvent, Hooks};

mod config;
mod hotkeys;
mod json;
mod registry;

use config::{ConfigValue, Hotkey};
use hotkeys::Keybind;
use registry::ConfigRegistry;

const HUD_COLOR: u32 = 0xFFFF_FFFF;

#[derive(Default)]
struct MaLiLib;

#[mod_api::horizon_mod]
impl Hooks for MaLiLib {
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !event.focused {
            return;
        }
        let line = status_line(host);
        event.batch.text(&line, [8.0, 8.0], HUD_COLOR, true);
    }
}

/// The MaLiLib `Generic` options (upstream `MaLiLibConfigs.Generic.OPTIONS`) as
/// registered with their Java defaults.
fn malilib_defaults() -> ConfigRegistry {
    let mut reg = ConfigRegistry::new();
    let empty = || Hotkey { keys: String::new(), settings: None };
    reg.category("Generic")
        .option("actionbarHudTicks", ConfigValue::Integer(60))
        .option("configWriteMethod", ConfigValue::String("TEMP_AND_RENAME".to_owned()))
        .option("enableActionbarMessages", ConfigValue::BooleanHotkeyed { enabled: true, hotkey: empty() })
        .option("enableChestDataTracker", ConfigValue::BooleanHotkeyed { enabled: false, hotkey: empty() })
        .option("enableConfigSwitcher", ConfigValue::BooleanHotkeyed { enabled: true, hotkey: empty() })
        .option("enableDataTagErrorMessages", ConfigValue::BooleanHotkeyed { enabled: true, hotkey: empty() })
        .option("enableNetworkStatusMessages", ConfigValue::BooleanHotkeyed { enabled: false, hotkey: empty() })
        .option("enableLargeBarrelPreview", ConfigValue::BooleanHotkeyed { enabled: false, hotkey: empty() })
        .option("keyboardType", ConfigValue::String("QWERTY".to_owned()))
        .option("ignoredKeys", ConfigValue::Hotkey(empty()))
        .option("inGameMessageTimeout", ConfigValue::Float(5.0))
        .option("openGuiConfigs", ConfigValue::Hotkey(Hotkey { keys: "A,C".to_owned(), settings: None }))
        .option("realmsCommonConfig", ConfigValue::Boolean(true))
        .option("translationMode", ConfigValue::String("FOLLOW_VANILLA".to_owned()))
        .option("translationOverrides", ConfigValue::BooleanHotkeyed { enabled: true, hotkey: empty() });
    reg
}

fn status_line(host: &dyn ClientHost) -> String {
    let Ok(path) = ConfigPath::new("malilib.json") else {
        return "MaLiLib: invalid config path".to_owned();
    };
    match host.config_files().read(&path) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            let mut reg = malilib_defaults();
            match reg.load_str(&text) {
                Ok(loaded) => {
                    let ticks = match reg.get("Generic", "actionbarHudTicks") {
                        Some(ConfigValue::Integer(n)) => *n,
                        _ => 0,
                    };
                    let mut line = format!(
                        "MaLiLib for Horizon: {loaded}/{} registered options loaded; actionbarHudTicks = {ticks}",
                        reg.total()
                    );
                    if let Some(ConfigValue::Hotkey(hk)) = reg.get("Generic", "openGuiConfigs") {
                        let kb = Keybind::parse(&hk.keys);
                        line.push_str(&format!("; openGuiConfigs = {}", kb.keys.join(" + ")));
                    }
                    line
                }
                Err(e) => format!("MaLiLib: malilib.json parse error: {e}"),
            }
        }
        Err(_) => "MaLiLib for Horizon: config/malilib.json not found".to_owned(),
    }
}
