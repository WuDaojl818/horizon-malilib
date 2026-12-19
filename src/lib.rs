//! MaLiLib for Horizon — proof of concept.
//!
//! Reads the Java Edition MaLiLib config file (`malilib.json`, the Gson layout
//! that MaLiLib writes) through Horizon's mod-bound config file service and
//! draws a one-line HUD report. The config model lives in `config.rs` and the
//! dependency-free JSON reader in `json.rs`.

use mod_api::{ClientHost, ConfigPath, GuiRenderPostEvent, Hooks};

mod config;
mod json;

use config::{ConfigDocument, ConfigValue};
use json::Json;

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
            match Json::parse(&text) {
                Ok(doc) => match ConfigDocument::from_json(&doc) {
                    Some(cfg) => {
                        let generic = cfg.group("Generic").map(|g| g.len()).unwrap_or(0);
                        let mut line = format!(
                            "MaLiLib for Horizon: {} groups, {} options (Generic {generic})",
                            cfg.groups.len(),
                            cfg.total_options()
                        );
                        if let Some(ConfigValue::Hotkey(hk)) = cfg.option("Generic", "openGuiConfigs") {
                            line.push_str(&format!("; openGuiConfigs = {}", hk.keys));
                        }
                        line
                    }
                    None => "MaLiLib for Horizon: malilib.json is not a JSON object".to_owned(),
                },
                Err(e) => format!("MaLiLib: malilib.json parse error: {e}"),
            }
        }
        Err(_) => "MaLiLib for Horizon: config/malilib.json not found".to_owned(),
    }
}
