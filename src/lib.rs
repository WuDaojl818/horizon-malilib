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
    ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent,
    ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent, ScreenRenderPostEvent,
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
    dragging: Option<String>,
    search: String,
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
        draw_screen(state, event.draw, event.screen.mouse);
    }

    /// Clicks: sliders start a drag, controls change values, R resets, Prev/Next page.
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
        let rows = visible_options(&state.reg, &state.search);
        let total = rows.len();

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
            let Some((name, value)) = rows.get(start + i).cloned() else {
                break;
            };
            let ry = gui::TOP + i as f32 * gui::ROW_HEIGHT;

            if hit(at, [px + 304.0, ry, 18.0, 18.0]) {
                state.editing_hotkey = None;
                state.dragging = None;
                state.reg.reset_option(CATEGORY, &name);
                write_back(host, state);
                return Flow::Cancel;
            }

            let ctrl = [px + 186.0, ry, 116.0, 18.0];
            if hit(at, ctrl) {
                state.editing_hotkey = None;
                if gui::range(&name).is_some() {
                    let r = ((at[0] - (ctrl[0] + 4.0)) / (ctrl[2] - 8.0)).clamp(0.0, 1.0);
                    if let Some(new_value) = gui::slider_value(&name, r) {
                        if let Some(def) = state.reg.option_mut(CATEGORY, &name) {
                            def.value = new_value;
                        }
                    }
                    state.dragging = Some(name);
                    return Flow::Cancel;
                }
                match value {
                    ConfigValue::Hotkey(_) => {
                        state.editing_hotkey = Some(name);
                    }
                    other => {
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

    /// Dragging a slider follows the cursor; the value is saved on release.
    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseDraggedPreEvent<'_>,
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
        let Some(name) = state.dragging.clone() else {
            return Flow::Cancel;
        };
        let [w, _h] = state.size;
        let px = ((w - gui::PANEL_WIDTH) / 2.0).floor();
        let ctrl_x = px + 186.0;
        let ctrl_w = 116.0;
        let r = ((event.screen.mouse[0] - (ctrl_x + 4.0)) / (ctrl_w - 8.0)).clamp(0.0, 1.0);
        if let Some(new_value) = gui::slider_value(&name, r) {
            if let Some(def) = state.reg.option_mut(CATEGORY, &name) {
                def.value = new_value;
            }
        }
        Flow::Cancel
    }

    /// Releasing the mouse ends a slider drag and writes the file.
    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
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
        if state.dragging.take().is_some() {
            write_back(host, state);
        }
        Flow::Cancel
    }

    /// Typing goes into the search field.
    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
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
        if state.editing_hotkey.is_some() {
            return Flow::Cancel;
        }
        if !event.c.is_control() && state.search.chars().count() < 32 {
            state.search.push(event.c);
            state.page = 0;
        }
        Flow::Cancel
    }

    /// While a hotkey row waits for a key, the next key becomes the binding;
    /// otherwise Backspace edits the search field.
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
            if event.key == "key.keyboard.backspace" && !state.search.is_empty() {
                state.search.pop();
                state.page = 0;
                return Flow::Cancel;
            }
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
    Some(ScreenState {
        reg,
        doc,
        page: 0,
        size: [0.0, 0.0],
        editing_hotkey: None,
        dragging: None,
        search: String::new(),
    })
}

/// Write the registry's current values into the document (preserving unknown
/// members) and save the document to config/malilib.json.
fn write_back(host: &dyn ClientHost, state: &mut ScreenState) {
    if let Some(name) = state.dragging.clone() {
        let _ = name;
    }
    state.reg.save(&mut state.doc);
    let text = state.doc.to_json().to_string();
    if let Ok(path) = ConfigPath::new("malilib.json") {
        let _ = host.config_files().write(&path, text.as_bytes());
    }
}

/// The options shown for the current search text.
fn visible_options(reg: &ConfigRegistry, search: &str) -> Vec<(String, ConfigValue)> {
    let needle = search.to_lowercase();
    reg.categories
        .iter()
        .find(|c| c.name == CATEGORY)
        .map(|c| {
            c.options
                .iter()
                .filter(|o| needle.is_empty() || o.name.to_lowercase().contains(&needle))
                .map(|o| (o.name.clone(), o.value.clone()))
                .collect()
        })
        .unwrap_or_default()
}

fn hit(p: [f32; 2], r: [f32; 4]) -> bool {
    p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
}

fn draw_button(draw: &mut dyn DrawContext, rect: [f32; 4], label: &str, hovered: bool) {
    let sprite = if hovered {
        "gui/sprites/widget/button_highlighted"
    } else {
        "gui/sprites/widget/button"
    };
    if !draw.sprite(sprite, [0.0, 0.0, 200.0, 20.0], rect, None) {
        draw.fill(rect, 0xFF4A4A4A);
        draw.fill([rect[0], rect[1], rect[2], 1.0], 0xFF8A8A8A);
        draw.fill([rect[0], rect[1] + rect[3] - 1.0, rect[2], 1.0], 0xFF242424);
    }
    let tw = draw.text_width(label);
    let tx = (rect[0] + (rect[2] - tw) / 2.0).floor();
    let ty = rect[1] + ((rect[3] - 8.0) / 2.0).floor();
    draw.text(label, [tx, ty], 0xFFFF_FFFF, true);
}

fn draw_slider(draw: &mut dyn DrawContext, rect: [f32; 4], ratio: f32, label: &str, hovered: bool, dragging: bool) {
    let track = if dragging {
        "gui/sprites/widget/slider_highlighted"
    } else {
        "gui/sprites/widget/slider"
    };
    if !draw.sprite(track, [0.0, 0.0, 200.0, 20.0], rect, None) {
        draw.fill(rect, 0xFF3A3A3A);
    }
    let handle = if hovered || dragging {
        "gui/sprites/widget/slider_handle_highlighted"
    } else {
        "gui/sprites/widget/slider_handle"
    };
    let hx = rect[0] + ratio * (rect[2] - 8.0);
    draw.sprite(handle, [0.0, 0.0, 8.0, 20.0], [hx, rect[1], 8.0, rect[3]], None);
    let tw = draw.text_width(label);
    let tx = (rect[0] + (rect[2] - tw) / 2.0).floor();
    let ty = rect[1] + ((rect[3] - 8.0) / 2.0).floor();
    draw.text(label, [tx, ty], 0xFFFF_FFFF, true);
}

fn draw_screen(state: &mut ScreenState, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
    let [w, h] = draw.size();
    state.size = [w, h];
    draw.fill([0.0, 0.0, w, h], DIM);

    let title = "MaLiLib Configs";
    let tw = draw.text_width(title);
    draw.text(title, [((w - tw) / 2.0).floor(), 10.0], HUD_COLOR, true);

    let px = ((w - gui::PANEL_WIDTH) / 2.0).floor();

    // Search field.
    draw.fill([px, 24.0, gui::PANEL_WIDTH, 14.0], 0xFF202020);
    draw.fill([px, 24.0, gui::PANEL_WIDTH, 1.0], 0xFF4A4A4A);
    if state.search.is_empty() {
        draw.text("Search...", [px + 4.0, 27.0], 0xFF808080, false);
    } else {
        let text = format!("{}_", state.search);
        draw.text(&text, [px + 4.0, 27.0], 0xFFFF_FFFF, false);
    }

    let rows = visible_options(&state.reg, &state.search);
    let total = rows.len();
    let pages = gui::pages(total);
    if state.page >= pages {
        state.page = pages - 1;
    }
    let start = state.page * gui::ROWS_PER_PAGE;
    for i in 0..gui::ROWS_PER_PAGE {
        let Some((name, value)) = rows.get(start + i) else {
            break;
        };
        let ry = gui::TOP + i as f32 * gui::ROW_HEIGHT;
        draw.text(name, [px, ry + 5.0], 0xFFFF_FFFF, false);
        let ctrl = [px + 186.0, ry, 116.0, 18.0];
        let hovered = hit(mouse, ctrl);
        match gui::ratio(name, value) {
            Some(r) => draw_slider(draw, ctrl, r, &gui::value_text(value), hovered, state.dragging.as_deref() == Some(name.as_str())),
            None => draw_button(draw, ctrl, &gui::value_text(value), hovered),
        }
        let reset = [px + 304.0, ry, 18.0, 18.0];
        draw_button(draw, reset, "R", hit(mouse, reset));
    }

    let footer_y = gui::TOP + gui::ROWS_PER_PAGE as f32 * gui::ROW_HEIGHT + 6.0;
    let page_text = if total == 0 {
        "No matches".to_owned()
    } else {
        format!("Page {} / {}", state.page + 1, pages)
    };
    let tw = draw.text_width(&page_text);
    draw.text(&page_text, [((w - tw) / 2.0).floor(), footer_y + 5.0], 0xFFFF_FFFF, false);
    let prev = [px, footer_y, 60.0, 18.0];
    let next = [px + gui::PANEL_WIDTH - 60.0, footer_y, 60.0, 18.0];
    draw_button(draw, prev, "< Prev", hit(mouse, prev));
    draw_button(draw, next, "Next >", hit(mouse, next));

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
