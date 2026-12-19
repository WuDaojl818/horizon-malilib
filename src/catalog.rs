//! Built-in MaLiLib config definitions registered by the mod.
//!
//! Defaults, enum spellings and numeric ranges come from the LTS/26.3
//! upstream `MaLiLibConfigs.java`, `TestHotkeys.java` and the enum/value
//! classes they reference. TestOptions only registers the value types the
//! native GUI can edit; unsupported block-state/table/locked-list entries
//! stay untouched in the user's document.

use crate::config::{Color, ConfigValue, Hotkey};
use crate::registry::ConfigRegistry;

/// Translations shipped in upstream `assets/malilib/lang`; the same set an
/// installed Java build discovers for `translationLanguage`.
pub const TRANSLATION_LANGUAGES: &[&str] = &[
    "en_us", "es_es", "fr_fr", "it_it", "ja_jp", "ko_kr", "lzh", "nl_nl", "ru_ru", "sv_se",
    "uk_ua", "zh_cn", "zh_tw",
];
const FILE_WRITE_VALUES: &[&str] = &["normal_write", "temp_and_rename"];
const KEYBOARD_VALUES: &[&str] = &["qwerty", "azerty"];
const TRANSLATION_MODES: &[&str] = &["vanilla", "malilib", "independent", "off"];
const TEST_OPTION_LIST: &[&str] = &["test1", "test2"];
const TEST_OPTION_VALUES: &[&str] = &[
    "test_option_1", "test_option_2", "test_option_3", "test_option_4",
];
const TIME_FORMATS: &[&str] = &[
    "regular", "iso_local", "iso_offset", "formatted", "rfc1123", "time_only", "time_am_pm",
    "day_am_pm", "date_am_pm", "date_only",
];
const DURATION_FORMATS: &[&str] = &["regular", "pretty", "iso_extended", "formatted"];
const HUD_ALIGNMENTS: &[&str] = &[
    "top_left", "top_center", "top_right", "center_left", "center", "center_right",
    "bottom_left", "bottom_center", "bottom_right",
];

/// Valid serialized strings for a known MaLiLib option enum.
pub fn allowed_values(name: &str) -> &'static [&'static str] {
    match name {
        "configWriteMethod" => FILE_WRITE_VALUES,
        "keyboardType" => KEYBOARD_VALUES,
        "translationLanguage" => TRANSLATION_LANGUAGES,
        "translationMode" => TRANSLATION_MODES,
        "testOptionList" => TEST_OPTION_LIST,
        "testConfigOptionValues" => TEST_OPTION_VALUES,
        "testDateTimeList" => TIME_FORMATS,
        "testDurationList" => DURATION_FORMATS,
        "testTextAlignment" => HUD_ALIGNMENTS,
        _ => &[],
    }
}

/// Upstream slider/count limits for registered numeric options.
pub fn number_range(name: &str) -> Option<(f64, f64)> {
    match name {
        "actionbarHudTicks" => Some((1.0, 240.0)),
        "inGameMessageTimeout" => Some((0.5, 15.0)),
        "testDouble" | "testFloat" => Some((0.0, 15.0)),
        "testInteger" => Some((1.0, 10.0)),
        "testBundlePreviewWidth" => Some((6.0, 9.0)),
        _ => None,
    }
}

fn no_hotkey() -> Hotkey {
    Hotkey { keys: String::new(), settings: None }
}

fn hotkey(keys: &str) -> Hotkey {
    Hotkey { keys: keys.to_owned(), settings: None }
}

fn boolean_hotkeyed(enabled: bool, keys: &str) -> ConfigValue {
    ConfigValue::BooleanHotkeyed { enabled, hotkey: hotkey(keys) }
}

fn option_list(name: &str, default: &str) -> ConfigValue {
    let allowed = allowed_values(name);
    debug_assert!(allowed.iter().any(|v| v.eq_ignore_ascii_case(default)), "{name}: bad default {default}");
    ConfigValue::OptionList {
        value: default.to_owned(),
        allowed: allowed.iter().map(|v| (*v).to_owned()).collect(),
    }
}

fn option_values(name: &str, default: &str) -> ConfigValue {
    let allowed = allowed_values(name);
    debug_assert!(allowed.iter().any(|v| v.eq_ignore_ascii_case(default)), "{name}: bad default {default}");
    ConfigValue::OptionValues {
        value: default.to_owned(),
        allowed: allowed.iter().map(|v| (*v).to_owned()).collect(),
    }
}

/// Every built-in option currently editable by the native config screen.
pub fn defaults() -> ConfigRegistry {
    let mut reg = ConfigRegistry::new();

    reg.category("Generic")
        .option("actionbarHudTicks", ConfigValue::Integer(60))
        .option("configWriteMethod", option_values("configWriteMethod", "temp_and_rename"))
        .option("enableActionbarMessages", boolean_hotkeyed(true, ""))
        .option("enableChestDataTracker", boolean_hotkeyed(false, ""))
        .option("enableConfigSwitcher", boolean_hotkeyed(true, ""))
        .option("enableDataTagErrorMessages", boolean_hotkeyed(true, ""))
        .option("enableNetworkStatusMessages", boolean_hotkeyed(false, ""))
        .option("enableLargeBarrelPreview", boolean_hotkeyed(false, ""))
        .option("keyboardType", option_list("keyboardType", "qwerty"))
        .option("ignoredKeys", ConfigValue::Hotkey(no_hotkey()))
        .option("inGameMessageTimeout", ConfigValue::Float(5.0))
        .option("openGuiConfigs", ConfigValue::Hotkey(hotkey("A,C")))
        .option("realmsCommonConfig", ConfigValue::Boolean(true))
        .option("translationLanguage", option_list("translationLanguage", "en_us"))
        .option("translationMode", option_list("translationMode", "vanilla"))
        .option("translationOverrides", boolean_hotkeyed(true, ""));

    reg.category("Debug")
        .option("debugMessages", ConfigValue::Boolean(false))
        .option("configElementDebug", ConfigValue::Boolean(false))
        .option("inputCancellationDebugging", ConfigValue::Boolean(false))
        .option("keybindDebugging", ConfigValue::Boolean(false))
        .option("keybindDebuggingIngame", ConfigValue::Boolean(false))
        .option("mouseScrollDebug", ConfigValue::Boolean(false))
        .option("printTranslationKeys", ConfigValue::Boolean(false));

    // Upstream marks these test options as debug-build-only. Keeping the
    // value types that have native editors lets the GUI exercise them (and
    // round-trip real Java test configs) without inventing Minecraft types.
    reg.category("TestOptions")
        .option("testBoolean", ConfigValue::Boolean(false))
        .option("testBooleanHotkeyed", boolean_hotkeyed(false, "A,K"))
        .option("testColor", ConfigValue::Color(Color(0x3022_FFFF)))
        .option("testColorList", ConfigValue::ColorList(vec![Color(0xFF00_0000), Color::WHITE]))
        .option("testDouble", ConfigValue::Float(0.5))
        .option("testFloat", ConfigValue::Float(0.5))
        .option("testInteger", ConfigValue::Integer(5))
        .option("testOptionList", option_list("testOptionList", "test1"))
        .option("testConfigOptionValues", option_values("testConfigOptionValues", "test_option_1"))
        .option("testString", ConfigValue::String("testString".to_owned()))
        .option("testStringList", ConfigValue::StringList(vec![
            "testString1".to_owned(), "testString2".to_owned(),
        ]))
        .option("testBundlePreviewWidth", ConfigValue::Integer(9))
        .option("testInventoryOverlay", boolean_hotkeyed(false, "LEFT_ALT"))
        .option("testInventoryOverlayOG", boolean_hotkeyed(false, ""))
        .option("testDateTimeList", option_list("testDateTimeList", "rfc1123"))
        .option("testDurationList", option_list("testDurationList", "pretty"))
        .option("testTextAlignment", option_list("testTextAlignment", "top_left"));

    reg.category("TestHotkeys")
        .option("testHotkey", ConfigValue::Hotkey(no_hotkey()))
        .option("testInventoryOverlayToggle", ConfigValue::Hotkey(hotkey("MOUSE_MIDDLE")))
        .option("testGuiKeybind", ConfigValue::Hotkey(no_hotkey()))
        .option("testGuiEditorKeybind", ConfigValue::Hotkey(no_hotkey()))
        .option("testGuiFileBrowserKeybind", ConfigValue::Hotkey(no_hotkey()))
        .option("testRunDateTimeTest", ConfigValue::Hotkey(no_hotkey()));

    reg.category("Experimental")
        .option("sortConfigsByName", ConfigValue::Boolean(false))
        .option("sortExtensionModOptions", ConfigValue::Boolean(false))
        .option("activeConfigProfile", ConfigValue::String(String::new()));

    reg
}
