//! MaLiLib for Horizon — proof of concept.
//!
//! Reads the Java Edition MaLiLib config file (`malilib.json`, the Gson layout
//! that MaLiLib writes) through Horizon's mod-bound config file service and
//! draws a one-line HUD report. This vertical slice proves three things: the
//! native mod builds, a Java config file is readable, and the HUD can be drawn.

use mod_api::{ClientHost, ConfigPath, GuiRenderPostEvent, Hooks};

mod json_count;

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

fn status_line(host: &dyn ClientHost) -> String {
    let Ok(path) = ConfigPath::new("malilib.json") else {
        return "MaLiLib: invalid config path".to_owned();
    };
    match host.config_files().read(&path) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            match json_count::count_keys_in_object(&text, "Generic") {
                Some(n) => format!("MaLiLib for Horizon: malilib.json loaded, {n} Generic options"),
                None => "MaLiLib for Horizon: malilib.json loaded (no Generic object)".to_owned(),
            }
        }
        Err(_) => "MaLiLib for Horizon: config/malilib.json not found".to_owned(),
    }
}
