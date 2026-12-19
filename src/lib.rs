//! MaLiLib for Horizon — proof of concept.
//!
//! Reads the Java Edition MaLiLib config file (malilib.json, the Gson layout
//! that MaLiLib writes) through Horizon's mod-bound config file service,
//! loads the registered Generic options from it with MaLiLib's defaults, draws
//! a one-line HUD report, tracks physical keys through input_key, and opens a
//! small config screen when the openGuiConfigs combo is held.
#![allow(dead_code)]

use mod_api::{
    ClientHost, ConfigPath, GuiRenderPostEvent, Hooks, InputKeyEvent, KeyAction, ScreenRenderPostEvent,
};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

mod config;
mod horizon_keys;
mod hotkeys;
mod json;
mod registry;

use config::{ConfigValue, Hotkey};
use horizon_keys::PressedKeys;
use hotkeys::Keybind;
use registry::ConfigRegistry;

const HUD_COLOR: u32 = 0xFFFF_FFFF;
const MOD_ID: &str = "malilib";

/// The physical keys currently held, fed by input_key and read by the HUD.
static PRESSED: Mutex<PressedKeys> = Mutex::new(PressedKeys::new());

/// Result of the last `mod_screen_open` attempt: 0 none, 1 opened, 2 refused.
static LAST_OPEN: AtomicU8 = AtomicU8::new(0);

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

    /// Track physical keys: vanilla names in, MaLiLib names in PRESSED. When
    /// the configured openGuiConfigs combo is completed, open the mod's screen.
    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        match event.action {
            KeyAction::Press => {
                if let Ok(mut pressed) = PRESSED.lock() {
                    pressed.press(event.key);
                }
                if host.mod_screen().is_none() && open_gui_hotkey_held(&*host) {
                    let opened = host.mod_screen_open(MOD_ID);
                    LAST_OPEN.store(if opened { 1 } else { 2 }, Ordering::Relaxed);
                }
            }
            KeyAction::Release => {
                if let Ok(mut pressed) = PRESSED.lock() {
                    pressed.release(event.key);
                }
            }
            _ => {}
        }
    }

    /// Draw the PoC config screen while it is the open screen.
    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if host.mod_screen() != Some(MOD_ID) {
            return;
        }
        let [w, h] = event.draw.size();
        let x = (w / 2.0 - 110.0).floor();
        let y = (h / 2.0 - 70.0).floor();
        event.draw.fill([x, y, 220.0, 140.0], 0xDD1E1E1E);
        event.draw.text("MaLiLib for Horizon - config", [x + 8.0, y + 8.0], HUD_COLOR, true);
        for (i, line) in screen_lines(host).iter().enumerate() {
            let ty = y + 24.0 + i as f32 * 12.0;
            event.draw.text(line, [x + 8.0, ty], 0xFFE0E0E0, false);
        }
        event.draw.text("Esc: close", [x + 8.0, y + 140.0 - 16.0], 0xFFA0A0A0, false);
    }
}

/// The MaLiLib Generic options (upstream MaLiLibConfigs.Generic.OPTIONS) as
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

fn load_config(host: &dyn ClientHost) -> Option<ConfigRegistry> {
    let path = ConfigPath::new("malilib.json").ok()?;
    let bytes = host.config_files().read(&path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let mut reg = malilib_defaults();
    reg.load_str(&text).ok()?;
    Some(reg)
}

fn open_gui_hotkey_held(host: &dyn ClientHost) -> bool {
    let Some(reg) = load_config(host) else {
        return false;
    };
    let Some(ConfigValue::Hotkey(hk)) = reg.get("Generic", "openGuiConfigs") else {
        return false;
    };
    let kb = Keybind::parse(&hk.keys);
    PRESSED
        .lock()
        .map(|pressed| kb.is_pressed_with(pressed.names().iter().map(String::as_str)))
        .unwrap_or(false)
}

fn screen_lines(host: &dyn ClientHost) -> Vec<String> {
    let Some(reg) = load_config(host) else {
        return vec!["config/malilib.json not found".to_owned()];
    };
    let mut lines = vec![format!("{} registered options loaded", reg.total())];
    if let Some(ConfigValue::Integer(n)) = reg.get("Generic", "actionbarHudTicks") {
        lines.push(format!("actionbarHudTicks = {n}"));
    }
    if let Some(ConfigValue::String(s)) = reg.get("Generic", "keyboardType") {
        lines.push(format!("keyboardType = {s}"));
    }
    if let Some(ConfigValue::Hotkey(hk)) = reg.get("Generic", "openGuiConfigs") {
        let kb = Keybind::parse(&hk.keys);
        lines.push(format!("openGuiConfigs = {}", kb.keys.join(" + ")));
    }
    lines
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
                        let held = PRESSED
                            .lock()
                            .map(|pressed| kb.is_pressed_with(pressed.names().iter().map(String::as_str)))
                            .unwrap_or(false);
                        line.push_str(&format!(
                            "; openGuiConfigs = {}{}",
                            kb.keys.join(" + "),
                            if held { " [HELD]" } else { "" }
                        ));
                    }
                    line.push_str(&format!("; screen = {}", host.mod_screen().unwrap_or("-")));
                    line.push_str(&format!(
                        "; last_open = {}",
                        match LAST_OPEN.load(Ordering::Relaxed) {
                            1 => "ok",
                            2 => "refused",
                            _ => "-",
                        }
                    ));
                    line
                }
                Err(e) => format!("MaLiLib: malilib.json parse error: {e}"),
            }
        }
        Err(_) => "MaLiLib for Horizon: config/malilib.json not found".to_owned(),
    }
}
