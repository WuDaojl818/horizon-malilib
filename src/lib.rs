//! MaLiLib for Horizon — work in progress.
//!
//! Reads the Java Edition MaLiLib config file (malilib.json) through Horizon's
//! mod-bound config file service, loads the registered built-in options from it
//! with MaLiLib's defaults, draws a one-line HUD report, tracks physical keys
//! through input_key and opens an editable config screen on the openGuiConfigs
//! combo. Edits are written back to malilib.json, keeping unknown members.
#![allow(dead_code)]

use mod_api::{
    ClientHost, ConfigPath, DrawContext, Flow, GuiRenderPostEvent, Hooks, InputKeyEvent, KeyAction,
    ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent,
    ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent,
    ScreenRenderPostEvent,
};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

mod config;
mod catalog;
mod gui;
mod horizon_keys;
mod hotkeys;
mod json;
mod lang;
mod registry;

use config::{ConfigDocument, ConfigValue};
use gui::{EditKind, OptionKey};
use horizon_keys::PressedKeys;
use hotkeys::Keybind;
use registry::ConfigRegistry;

const HUD_COLOR: u32 = 0xFFFF_FFFF;
const MOD_ID: &str = "malilib";
const CATEGORY: &str = "Generic";
const GREEN: u32 = 0xFF55_FF55;
const RED: u32 = 0xFFFF_5555;

/// The physical keys currently held, fed by input_key and read by the HUD.
static PRESSED: Mutex<PressedKeys> = Mutex::new(PressedKeys::new());

/// Result of the last mod_screen_open attempt: 0 none, 1 opened, 2 refused.
static LAST_OPEN: AtomicU8 = AtomicU8::new(0);

/// State of the open config screen.
static SCREEN: Mutex<Option<ScreenState>> = Mutex::new(None);

struct ScreenState {
    reg: ConfigRegistry,
    doc: ConfigDocument,
    size: [f32; 2],
    /// Selected tab: `None` = All, otherwise a registry category name.
    category: Option<String>,
    /// Tab hit boxes measured while drawing, reused by mouse input.
    tabs: Vec<(Option<String>, [f32; 4])>,
    /// First visible option index into the filtered list.
    scroll: usize,
    /// Numeric options currently shown as sliders (the rest show text fields).
    slider_mode: Vec<OptionKey>,
    dragging: Option<OptionKey>,
    editing_hotkey: Option<OptionKey>,
    /// Inline editor used by numbers, text, colours and lists.
    editing_text: Option<TextEditor>,
    search: String,
}

#[derive(Clone, Debug)]
struct TextEditor {
    key: OptionKey,
    buf: String,
    kind: EditKind,
}

#[derive(Default)]
struct MaLiLib;

#[mod_api::horizon_mod]
impl Hooks for MaLiLib {
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        // The status line would overlap the config screen's own title.
        if event.gui_hidden || !event.focused || host.mod_screen().is_some() {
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

    /// Clicks: category tabs, rows, small mode buttons and reset buttons.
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
        let cx = gui::ctrl_x(w);
        let cw = gui::ctrl_w(w);
        let small_x = cx + cw + 4.0;
        let reset_x = small_x + 18.0;
        let bw = 56.0_f32.min(cw * 0.4);
        let rows = gui::visible_options(&state.reg, state.category.as_deref(), &state.search);
        let rpp = gui::rows_per_page(state.size[1]);

        // Any click outside a text field ends the edit without saving.
        state.editing_text = None;

        for (category, rect) in state.tabs.clone() {
            if hit(at, rect) {
                state.category = category;
                state.scroll = 0;
                state.editing_hotkey = None;
                state.dragging = None;
                return Flow::Cancel;
            }
        }

        for i in 0..rpp {
            let Some(row) = rows.get(state.scroll + i).cloned() else {
                break;
            };
            let key = row.key;
            let value = &row.value;
            let ry = gui::LIST_TOP + i as f32 * gui::ROW_HEIGHT;
            let ctrl = [cx, ry + 1.0, cw, 18.0];
            let reset = [reset_x, ry + 1.0, 34.0, 18.0];

            if hit(at, reset) {
                state.editing_hotkey = None;
                state.dragging = None;
                state.reg.reset_option(&key.category, &key.name);
                write_back(host, state);
                return Flow::Cancel;
            }

            match &value {
                ConfigValue::Boolean(_) => {
                    if hit(at, ctrl) {
                        state.editing_hotkey = None;
                        apply_click(host, state, &key, value, false);
                    }
                }
                ConfigValue::BooleanHotkeyed { .. } => {
                    let b = [cx, ry + 1.0, bw, 18.0];
                    let hk = [cx + bw + 2.0, ry + 1.0, cw - bw - 2.0, 18.0];
                    if hit(at, b) {
                        state.editing_hotkey = None;
                        apply_click(host, state, &key, value, false);
                    } else if hit(at, hk) {
                        state.editing_hotkey = Some(key.clone());
                    }
                }
                ConfigValue::Hotkey(_) => {
                    if hit(at, ctrl) {
                        state.editing_hotkey = Some(key.clone());
                    }
                }
                ConfigValue::Integer(_) | ConfigValue::Float(_) if gui::range(&key.name).is_some() => {
                    let sb = [small_x, ry + 2.0, 16.0, 16.0];
                    if hit(at, sb) {
                        state.editing_hotkey = None;
                        if let Some(pos) = state.slider_mode.iter().position(|k| k == &key) {
                            state.slider_mode.remove(pos);
                        } else {
                            state.slider_mode.push(key.clone());
                        }
                        return Flow::Cancel;
                    }
                    if hit(at, ctrl) {
                        state.editing_hotkey = None;
                        if state.slider_mode.iter().any(|k| k == &key) {
                            let r = ((at[0] - (ctrl[0] + 4.0)) / (ctrl[2] - 8.0)).clamp(0.0, 1.0);
                            if let Some(new_value) = gui::slider_value(&key.name, r) {
                                if let Some(def) = state.reg.option_mut(&key.category, &key.name) {
                                    def.value = new_value;
                                }
                            }
                            state.dragging = Some(key.clone());
                        } else {
                            state.editing_text = Some(TextEditor {
                                key: key.clone(),
                                buf: gui::edit_buffer(value),
                                kind: EditKind::Number,
                            });
                        }
                        return Flow::Cancel;
                    }
                }
                ConfigValue::String(_) | ConfigValue::Color(_) | ConfigValue::StringList(_) | ConfigValue::ColorList(_) => {
                    if hit(at, ctrl) {
                        state.editing_hotkey = None;
                        if let Some(kind) = EditKind::for_value(value) {
                            state.editing_text = Some(TextEditor {
                                key: key.clone(),
                                buf: gui::edit_buffer(value),
                                kind,
                            });
                        }
                        return Flow::Cancel;
                    }
                }
                _ => {
                    if hit(at, ctrl) {
                        state.editing_hotkey = None;
                        let right_half = at[0] > cx + cw * 0.5;
                        apply_click(host, state, &key, value, right_half);
                    }
                }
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
        let Some(key) = state.dragging.clone() else {
            return Flow::Cancel;
        };
        let [w, _h] = state.size;
        let cx = gui::ctrl_x(w);
        let cw = gui::ctrl_w(w);
        let r = ((event.screen.mouse[0] - (cx + 4.0)) / (cw - 8.0)).clamp(0.0, 1.0);
        if let Some(new_value) = gui::slider_value(&key.name, r) {
            if let Some(def) = state.reg.option_mut(&key.category, &key.name) {
                def.value = new_value;
            }
        }
        Flow::Cancel
    }

    /// Releasing the mouse ends a slider drag and writes the file.
    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        _event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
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

    /// The wheel scrolls the list by one row per notch.
    fn screen_mouse_scrolled_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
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
        let rows = gui::visible_options(&state.reg, state.category.as_deref(), &state.search);
        let rpp = gui::rows_per_page(state.size[1]);
        let max_scroll = rows.len().saturating_sub(rpp);
        let dy = event.scroll[1];
        if dy != 0.0 {
            let step: isize = if dy > 0.0 { -1 } else { 1 };
            state.scroll = (state.scroll as isize + step).clamp(0, max_scroll as isize) as usize;
        }
        Flow::Cancel
    }

    /// Typing goes into a focused inline editor or the search field.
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
        if let Some(edit) = state.editing_text.as_mut() {
            let c = event.c;
            if edit.kind.accepts(c) && edit.buf.chars().count() < edit.kind.max_chars() {
                edit.buf.push(c);
            }
            return Flow::Cancel;
        }
        if !event.c.is_control() && state.search.chars().count() < 32 {
            state.search.push(event.c);
            state.scroll = 0;
        }
        Flow::Cancel
    }

    /// Keys: a hotkey row waits for one key; an inline editor takes Enter,
    /// Backspace and Esc; otherwise Backspace edits the search text.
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

        if let Some(edit) = state.editing_text.clone() {
            match event.key {
                "key.keyboard.backspace" => {
                    let mut b = edit.buf;
                    b.pop();
                    state.editing_text = Some(TextEditor { buf: b, ..edit });
                }
                "key.keyboard.enter" => {
                    let new_value = state
                        .reg
                        .get(&edit.key.category, &edit.key.name)
                        .and_then(|current| gui::commit_edit(&edit.key.name, current, edit.kind, &edit.buf));
                    if let Some(new_value) = new_value {
                        if let Some(def) = state.reg.option_mut(&edit.key.category, &edit.key.name) {
                            def.value = new_value;
                        }
                        write_back(host, state);
                    }
                    state.editing_text = None;
                }
                "key.keyboard.escape" => {
                    state.editing_text = None;
                }
                _ => {}
            }
            return Flow::Cancel;
        }

        let Some(key) = state.editing_hotkey.clone() else {
            if event.key == "key.keyboard.backspace" && !state.search.is_empty() {
                state.search.pop();
                state.scroll = 0;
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
        if let Some(def) = state.reg.option_mut(&key.category, &key.name) {
            match &mut def.value {
                ConfigValue::Hotkey(hk) => hk.keys = malilib,
                ConfigValue::BooleanHotkeyed { hotkey, .. } => hotkey.keys = malilib,
                _ => {}
            }
        }
        state.editing_hotkey = None;
        write_back(host, state);
        Flow::Cancel
    }
}

fn apply_click(host: &dyn ClientHost, state: &mut ScreenState, key: &OptionKey, value: &ConfigValue, right_half: bool) {
    if let Some(new_value) = gui::click_value(&key.name, value, right_half) {
        if let Some(def) = state.reg.option_mut(&key.category, &key.name) {
            def.value = new_value;
        }
        write_back(host, state);
    }
}

fn load_config(host: &dyn ClientHost) -> Option<ConfigRegistry> {
    let path = ConfigPath::new("malilib.json").ok()?;
    let bytes = host.config_files().read(&path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let mut reg = catalog::defaults();
    reg.load_str(&text).ok()?;
    Some(reg)
}

fn load_screen_state(host: &dyn ClientHost) -> Option<ScreenState> {
    let mut reg = catalog::defaults();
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
        size: [0.0, 0.0],
        category: Some(CATEGORY.to_owned()),
        tabs: Vec::new(),
        scroll: 0,
        slider_mode: Vec::new(),
        dragging: None,
        editing_hotkey: None,
        editing_text: None,
        search: String::new(),
    })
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

fn hit(p: [f32; 2], r: [f32; 4]) -> bool {
    p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
}

fn draw_button(draw: &mut dyn DrawContext, rect: [f32; 4], label: &str, hovered: bool) {
    draw_button_colored(draw, rect, label, 0xFFFF_FFFF, hovered);
}

fn draw_button_colored(draw: &mut dyn DrawContext, rect: [f32; 4], label: &str, color: u32, hovered: bool) {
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
    draw.text(label, [tx, ty], color, true);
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

/// The small button beside a numeric option: a slider glyph while the field is
/// showing text (click to switch to the slider), a text-field glyph while the
/// slider is showing (click to go back to the field).
fn draw_mode_button(draw: &mut dyn DrawContext, rect: [f32; 4], slider_mode: bool, hovered: bool) {
    let sprite = if hovered {
        "gui/sprites/widget/button_highlighted"
    } else {
        "gui/sprites/widget/button"
    };
    if !draw.sprite(sprite, [0.0, 0.0, 200.0, 20.0], rect, None) {
        draw.fill(rect, 0xFF4A4A4A);
    }
    let cx = rect[0] + rect[2] / 2.0;
    let cy = rect[1] + rect[3] / 2.0;
    let white = 0xFFFF_FFFF;
    if slider_mode {
        // A tiny text field: outlined box.
        draw.fill([cx - 4.0, cy - 4.0, 9.0, 1.0], white);
        draw.fill([cx - 4.0, cy + 4.0, 9.0, 1.0], white);
        draw.fill([cx - 4.0, cy - 4.0, 1.0, 9.0], white);
        draw.fill([cx + 4.0, cy - 4.0, 1.0, 9.0], white);
    } else {
        // A tiny slider: track and knob.
        draw.fill([cx - 5.0, cy, 11.0, 1.0], white);
        draw.fill([cx - 1.0, cy - 3.0, 3.0, 7.0], white);
    }
}

fn draw_text_field(draw: &mut dyn DrawContext, rect: [f32; 4], text: &str) {
    draw.fill(rect, 0xFF15_1515);
    draw.fill([rect[0], rect[1], rect[2], 1.0], 0xFF3A_3A3A);
    draw.fill([rect[0], rect[1] + rect[3] - 1.0, rect[2], 1.0], 0xFF3A_3A3A);
    draw.text(text, [rect[0] + 5.0, rect[1] + 5.0], 0xFFFF_FFFF, false);
}

fn draw_screen(state: &mut ScreenState, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
    let [w, h] = draw.size();
    state.size = [w, h];
    draw.fill([0.0, 0.0, w, h], 0xFF00_0000);

    // Title, top-left.
    draw.text(lang::text::TITLE, [10.0, 10.0], HUD_COLOR, true);

    // Mod switcher, top-right.
    let dd = [w - 130.0, 8.0, 120.0, 18.0];
    draw_button(draw, dd, "MaLiLib ▼", hit(mouse, dd));

    // Tabs below the title.
    let mut tx = 10.0;
    state.tabs.clear();
    for tab in gui::tabs(&state.reg) {
        let tw = draw.text_width(&tab.label);
        let r = [tx, 30.0, tw + 12.0, 18.0];
        let active = state.category == tab.category;
        let color = if active { 0xFFFF_FF55 } else { 0xFFFF_FFFF };
        draw_button_colored(draw, r, &tab.label, color, hit(mouse, r));
        state.tabs.push((tab.category, r));
        tx += tw + 16.0;
    }

    // Search field below the tabs.
    draw.fill([10.0, 54.0, 220.0, 14.0], 0xFF15_1515);
    draw.fill([10.0, 54.0, 220.0, 1.0], 0xFF3A_3A3A);
    if state.search.is_empty() {
        draw.text(lang::text::SEARCH_HINT, [14.0, 58.0], 0xFF80_8080, false);
    } else {
        draw.text(&format!("{}_", state.search), [14.0, 58.0], 0xFFFF_FFFF, false);
    }

    let rows = gui::visible_options(&state.reg, state.category.as_deref(), &state.search);
    let total = rows.len();
    let rpp = gui::rows_per_page(h);
    let max_scroll = total.saturating_sub(rpp);
    if state.scroll > max_scroll {
        state.scroll = max_scroll;
    }

    let cx = gui::ctrl_x(w);
    let cw = gui::ctrl_w(w);
    let small_x = cx + cw + 4.0;
    let reset_x = small_x + 18.0;
    let bw = 56.0_f32.min(cw * 0.4);

    for i in 0..rpp {
        let Some(row) = rows.get(state.scroll + i) else {
            break;
        };
        let key = &row.key;
        let name = &key.name;
        let value = &row.value;
        let ry = gui::LIST_TOP + i as f32 * gui::ROW_HEIGHT;
        draw.text(lang::option_name(name), [10.0, ry + 6.0], 0xFFFF_FFFF, false);
        let ctrl = [cx, ry + 1.0, cw, 18.0];
        let hovered = hit(mouse, ctrl);
        match value {
            ConfigValue::Boolean(b) => {
                let (label, color) = if *b { (lang::text::YES, GREEN) } else { (lang::text::NO, RED) };
                draw_button_colored(draw, ctrl, label, color, hovered);
            }
            ConfigValue::BooleanHotkeyed { enabled, hotkey } => {
                let b = [cx, ry + 1.0, bw, 18.0];
                let (label, color) = if *enabled { (lang::text::YES, GREEN) } else { (lang::text::NO, RED) };
                draw_button_colored(draw, b, label, color, hit(mouse, b));
                let hk = [cx + bw + 2.0, ry + 1.0, cw - bw - 2.0, 18.0];
                let hk_label = if hotkey.keys.is_empty() { lang::text::NONE.to_owned() } else { hotkey.keys.clone() };
                draw_button(draw, hk, &hk_label, hit(mouse, hk));
            }
            ConfigValue::Integer(_) | ConfigValue::Float(_) if gui::range(name).is_some() => {
                let slider_on = state.slider_mode.iter().any(|k| k == key);
                if slider_on {
                    let r = gui::ratio(name, value).unwrap_or(0.0);
                    draw_slider(draw, ctrl, r, &gui::value_text(value), hovered, state.dragging.as_ref() == Some(key));
                } else {
                    let text = match &state.editing_text {
                        Some(edit) if &edit.key == key => format!("{}_", edit.buf),
                        _ => gui::value_text(value),
                    };
                    draw_text_field(draw, ctrl, &text);
                }
                let sb = [small_x, ry + 2.0, 16.0, 16.0];
                draw_mode_button(draw, sb, slider_on, hit(mouse, sb));
            }
            ConfigValue::String(_) => {
                let text = match &state.editing_text {
                    Some(edit) if &edit.key == key => format!("{}_", edit.buf),
                    _ => gui::value_text(value),
                };
                draw_text_field(draw, ctrl, &text);
            }
            ConfigValue::Color(color) => {
                draw_button(draw, ctrl, &gui::value_text(value), hovered);
                draw.fill([ctrl[0] + 4.0, ctrl[1] + 4.0, 12.0, 10.0], color.0);
            }
            _ => {
                draw_button(draw, ctrl, &gui::value_text(value), hovered);
            }
        }
        let reset = [reset_x, ry + 1.0, 34.0, 18.0];
        draw_button(draw, reset, lang::text::RESET, hit(mouse, reset));
    }

    if total == 0 {
        draw.text(lang::text::NO_MATCHES, [10.0, gui::LIST_TOP + 4.0], 0xFF80_8080, false);
    }

    // Scrollbar at the right edge.
    if total > rpp {
        let track_x = w - 8.0;
        let area_y = gui::LIST_TOP;
        let area_h = rpp as f32 * gui::ROW_HEIGHT;
        draw.fill([track_x, area_y, 4.0, area_h], 0xFF2A_2A2A);
        let thumb_h = (area_h * rpp as f32 / total as f32).max(12.0);
        let t = if max_scroll > 0 { state.scroll as f32 / max_scroll as f32 } else { 0.0 };
        let ty = area_y + t * (area_h - thumb_h);
        draw.fill([track_x, ty, 4.0, thumb_h], 0xFFC0_C0C0);
    }

    if let Some(edit) = &state.editing_text {
        let hint = match edit.kind {
            EditKind::Number => None,
            EditKind::Text => Some(lang::text::EDIT_TEXT_HINT),
            EditKind::Color => Some(lang::text::EDIT_COLOR_HINT),
            EditKind::StringList => Some(lang::text::EDIT_LIST_HINT),
            EditKind::ColorList => Some(lang::text::EDIT_COLOR_LIST_HINT),
        };
        if let Some(hint) = hint {
            let tw = draw.text_width(hint);
            draw.text(hint, [((w - tw) / 2.0).floor(), h - 20.0], 0xFFFF_FF55, true);
        }
    } else if let Some(key) = &state.editing_hotkey {
        let hint = format!("按下按键以绑定 {}（Esc 取消）", lang::option_name(&key.name));
        let tw = draw.text_width(&hint);
        draw.text(&hint, [((w - tw) / 2.0).floor(), h - 20.0], 0xFFFF_FF55, true);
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
            let mut reg = catalog::defaults();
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
