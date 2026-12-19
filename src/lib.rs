//! MaLiLib for Horizon — work in progress.
//!
//! Reads the Java Edition MaLiLib config file (malilib.json) through Horizon's
//! mod-bound config file service, loads the registered Generic options from it
//! with MaLiLib's defaults, draws a one-line HUD report, tracks physical keys
//! through input_key and opens an editable config screen on the openGuiConfigs
//! combo. Edits are written back to malilib.json, keeping unknown members.
#![allow(dead_code)]

use mod_api::{
    ClientHost, ConfigPath, DrawContext, Flow, GuiRenderPostEvent, Hooks, InputKeyEvent, KeyAction,
    ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenRenderPostEvent,
};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

mod config;
mod gui;
mod horizon_keys;
mod hotkeys;
mod json;
mod registry;

use config::{ConfigDocument, ConfigValue, Hotkey};
use horizon_keys::PressedKeys;
use hotkeys::Keybind;
use registry::ConfigRegistry;

const HUD_COLOR: u32 = 0xFFFF_FFFF;
const MOD_ID: &str = "malilib";
const CATEGORY: &str = "Generic";
const DIM: u32 = 0xC010_1010;

/// The physical keys currently held, fed by input_key and read by the HUD.
static PRESSED: Mutex<PressedKeys> = Mutex::new(PressedKeys::new());

/// Result of the last mod_screen_open attempt: 0 none, 1 opened, 2 refused.
static LAST_OPEN: AtomicU8 = AtomicU8::new(0);

/// State of the open config screen.
static SCREEN: Mutex<Option<ScreenState>> = Mutex::new(None);

struct ScreenState {
    reg: ConfigRegistry,
    doc: ConfigDocument,
    page: usize,
    size: [f32; 2],
    editing_hotkey: Option<String>,
}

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
                    if let Ok(mut screen) = SCREEN.lock() {
                        *screen = load_screen_state(&*host);
                    }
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

    /// Draw the editable config screen while it is the open screen.
    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if host.mod_screen() != Some(MOD_ID) {
            return;
        }
        let Ok(mut guard) = SCREEN.lock() else {
            return;
        };
        let Some(state) = guard.as_mut() else {
            return;
        };
        draw_screen(state, event.draw);
    }

    /// Clicks: controls change values, R resets an option, Prev/Next page.
    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(MOD_ID) {
            return Flow::Continue;
        }
        let Ok(mut guard) = SCREEN.lock() else {
            return Flow::Continue;
        };
        let Some(state) = guard.as_mut() else {
            return Flow::Cancel;
        };
        if event.button != 0 {
            return Flow::Cancel;
        }
        let at = event.screen.mouse;
        let [w, _h] = state.size;
        let px = ((w - gui::PANEL_WIDTH) / 2.0).floor();
        let footer_y = gui::TOP + gui::ROWS_PER_PAGE as f32 * gui::ROW_HEIGHT + 6.0;
        let total = total_options(&state.reg);

        if hit(at, [px, footer_y, 60.0, 18.0]) {
            state.page = state.page.saturating_sub(1);
            return Flow::Cancel;
        }
        if hit(at, [px + gui::PANEL_WIDTH - 60.0, footer_y, 60.0, 18.0]) {
            if state.page + 1 < gui::pages(total) {
                state.page += 1;
            }
            return Flow::Cancel;
        }

        let start = state.page * gui::ROWS_PER_PAGE;
        for i in 0..gui::ROWS_PER_PAGE {
            let Some((name, value)) = row_option(&state.reg, start + i) else {
                break;
            };
            let ry = gui::TOP + i as f32 * gui::ROW_HEIGHT;

            if hit(at, [px + 304.0, ry, 18.0, 18.0]) {
                state.editing_hotkey = None;
                state.reg.reset_option(CATEGORY, &name);
                write_back(host, state);
                return Flow::Cancel;
            }

            if hit(at, [px + 186.0, ry, 116.0, 18.0]) {
                match value {
                    ConfigValue::Hotkey(_) => {
                        state.editing_hotkey = Some(name);
                    }
                    other => {
                        state.editing_hotkey = None;
                        let right_half = at[0] > px + 186.0 + 58.0;
                        if let Some(new_value) = gui::click_value(&name, &other, right_half) {
                            if let Some(def) = state.reg.option_mut(CATEGORY, &name) {
                                def.value = new_value;
                            }
                            write_back(host, state);
                        }
                    }
                }
                return Flow::Cancel;
            }
        }
        Flow::Cancel
    }

    /// While a hotkey row is waiting for a key, the next key becomes the binding.
    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(MOD_ID) {
            return Flow::Continue;
        }
        let Ok(mut guard) = SCREEN.lock() else {
            return Flow::Continue;
        };
        let Some(state) = guard.as_mut() else {
            return Flow::Continue;
        };
        let Some(name) = state.editing_hotkey.clone() else {
            return Flow::Continue;
        };
        if event.key == "key.keyboard.escape" {
            state.editing_hotkey = None;
            return Flow::Cancel;
        }
        let Some(malilib) = horizon_keys::malilib_key_name(event.key) else {
            return Flow::Cancel;
        };
        if let Some(def) = state.reg.option_mut(CATEGORY, &name) {
            if let ConfigValue::Hotkey(hk) = &mut def.value {
                hk.keys = malilib;
            }
        }
        state.editing_hotkey = None;
        write_back(host, state);
        Flow::Cancel
    }
}

/// The MaLiLib Generic options (upstream MaLiLibConfigs.Generic.OPTIONS) as
/// registered with their Java defaults.
fn malilib_defaults() -> ConfigRegistry {
    let mut reg = ConfigRegistry::new();
    let empty = || Hotkey { keys: String::new(), settings: None };
    reg.category(CATEGORY)
        .option("actionbarHudTicks", ConfigValue::Integer(60))
        .option("configWriteMethod", ConfigValue::String("temp_and_rename".to_owned()))
        .option("enableActionbarMessages", ConfigValue::BooleanHotkeyed { enabled: true, hotkey: empty() })
        .option("enableChestDataTracker", ConfigValue::BooleanHotkeyed { enabled: false, hotkey: empty() })
        .option("enableConfigSwitcher", ConfigValue::BooleanHotkeyed { enabled: true, hotkey: empty() })
        .option("enableDataTagErrorMessages", ConfigValue::BooleanHotkeyed { enabled: true, hotkey: empty() })
        .option("enableNetworkStatusMessages", ConfigValue::BooleanHotkeyed { enabled: false, hotkey: empty() })
        .option("enableLargeBarrelPreview", ConfigValue::BooleanHotkeyed { enabled: false, hotkey: empty() })
        .option("keyboardType", ConfigValue::String("qwerty".to_owned()))
        .option("ignoredKeys", ConfigValue::Hotkey(empty()))
        .option("inGameMessageTimeout", ConfigValue::Float(5.0))
        .option("openGuiConfigs", ConfigValue::Hotkey(Hotkey { keys: "A,C".to_owned(), settings: None }))
        .option("realmsCommonConfig", ConfigValue::Boolean(true))
        .option("translationMode", ConfigValue::String("vanilla".to_owned()))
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

fn load_screen_state(host: &dyn ClientHost) -> Option<ScreenState> {
    let mut reg = malilib_defaults();
    let mut doc = ConfigDocument::default();
    if let Ok(path) = ConfigPath::new("malilib.json") {
        if let Ok(bytes) = host.config_files().read(&path) {
            let text = String::from_utf8_lossy(&bytes);
            if let Ok(value) = json::Json::parse(&text) {
                if let Some(parsed) = ConfigDocument::from_json(&value) {
                    doc = parsed;
                }
            }
        }
    }
    reg.load(&doc);
    Some(ScreenState { reg, doc, page: 0, size: [0.0, 0.0], editing_hotkey: None })
}

/// Write the registry's current values into the document (preserving unknown
/// members) and save the document to config/malilib.json.
fn write_back(host: &dyn ClientHost, state: &mut ScreenState) {
    state.reg.save(&mut state.doc);
    let text = state.doc.to_json().to_string();
    if let Ok(path) = ConfigPath::new("malilib.json") {
        let _ = host.config_files().write(&path, text.as_bytes());
    }
}

fn total_options(reg: &ConfigRegistry) -> usize {
    reg.categories
        .iter()
        .find(|c| c.name == CATEGORY)
        .map(|c| c.options.len())
        .unwrap_or(0)
}

fn row_option(reg: &ConfigRegistry, index: usize) -> Option<(String, ConfigValue)> {
    let opt = reg
        .categories
        .iter()
        .find(|c| c.name == CATEGORY)?
        .options
        .get(index)?;
    Some((opt.name.clone(), opt.value.clone()))
}

fn hit(p: [f32; 2], r: [f32; 4]) -> bool {
    p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
}

fn draw_button(draw: &mut dyn DrawContext, rect: [f32; 4], label: &str) {
    draw.fill(rect, 0xFF4A4A4A);
    draw.fill([rect[0], rect[1], rect[2], 1.0], 0xFF8A8A8A);
    draw.fill([rect[0], rect[1] + rect[3] - 1.0, rect[2], 1.0], 0xFF242424);
    let tw = draw.text_width(label);
    let tx = (rect[0] + (rect[2] - tw) / 2.0).floor();
    let ty = rect[1] + ((rect[3] - 8.0) / 2.0).floor();
    draw.text(label, [tx, ty], 0xFFFF_FFFF, true);
}

fn draw_screen(state: &mut ScreenState, draw: &mut dyn DrawContext) {
    let [w, h] = draw.size();
    state.size = [w, h];
    draw.fill([0.0, 0.0, w, h], DIM);

    let title = "MaLiLib Configs";
    let tw = draw.text_width(title);
    draw.text(title, [((w - tw) / 2.0).floor(), 14.0], HUD_COLOR, true);

    let px = ((w - gui::PANEL_WIDTH) / 2.0).floor();
    let total = total_options(&state.reg);
    let start = state.page * gui::ROWS_PER_PAGE;
    for i in 0..gui::ROWS_PER_PAGE {
        let Some((name, value)) = row_option(&state.reg, start + i) else {
            break;
        };
        let ry = gui::TOP + i as f32 * gui::ROW_HEIGHT;
        draw.text(&name, [px, ry + 5.0], 0xFFFF_FFFF, false);
        draw_button(draw, [px + 186.0, ry, 116.0, 18.0], &gui::value_text(&value));
        draw_button(draw, [px + 304.0, ry, 18.0, 18.0], "R");
    }

    let footer_y = gui::TOP + gui::ROWS_PER_PAGE as f32 * gui::ROW_HEIGHT + 6.0;
    let page_text = format!("Page {} / {}", state.page + 1, gui::pages(total));
    let tw = draw.text_width(&page_text);
    draw.text(&page_text, [((w - tw) / 2.0).floor(), footer_y + 5.0], 0xFFFF_FFFF, false);
    draw_button(draw, [px, footer_y, 60.0, 18.0], "< Prev");
    draw_button(draw, [px + gui::PANEL_WIDTH - 60.0, footer_y, 60.0, 18.0], "Next >");

    if let Some(name) = &state.editing_hotkey {
        let hint = format!("Press a key to bind {name} (Esc cancels)");
        let tw = draw.text_width(&hint);
        draw.text(&hint, [((w - tw) / 2.0).floor(), footer_y + 24.0], 0xFFFF_FF55, true);
    }
}

fn open_gui_hotkey_held(host: &dyn ClientHost) -> bool {
    let Some(reg) = load_config(host) else {
        return false;
    };
    let Some(ConfigValue::Hotkey(hk)) = reg.get(CATEGORY, "openGuiConfigs") else {
        return false;
    };
    let kb = Keybind::parse(&hk.keys);
    PRESSED
        .lock()
        .map(|pressed| kb.is_pressed_with(pressed.names().iter().map(String::as_str)))
        .unwrap_or(false)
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
                    let ticks = match reg.get(CATEGORY, "actionbarHudTicks") {
                        Some(ConfigValue::Integer(n)) => *n,
                        _ => 0,
                    };
                    let mut line = format!(
                        "MaLiLib for Horizon: {loaded}/{} registered options loaded; actionbarHudTicks = {ticks}",
                        reg.total()
                    );
                    if let Some(ConfigValue::Hotkey(hk)) = reg.get(CATEGORY, "openGuiConfigs") {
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
