//! Chinese (zh_cn) display names for the MaLiLib Generic options, taken from
//! the upstream assets/malilib/lang/zh_cn.json (sakura-ryoko/malilib LTS/26.3).

/// Display name of a Generic option in Chinese; unknown keys fall back to the key.
pub fn option_name(key: &str) -> &str {
    match key {
        "actionbarHudTicks" => "动作条HudTicks",
        "configWriteMethod" => "配置写入方式",
        "enableActionbarMessages" => "动作栏消息",
        "enableChestDataTracker" => "箱子数据追踪器",
        "enableConfigSwitcher" => "配置切换器",
        "enableDataTagErrorMessages" => "数据标签错误消息",
        "enableNetworkStatusMessages" => "网络状态消息",
        "enableLargeBarrelPreview" => "大木桶容器预览",
        "keyboardType" => "键盘布局类型",
        "ignoredKeys" => "忽略按键",
        "inGameMessageTimeout" => "游戏内消息时限",
        "openGuiConfigs" => "打开配置界面",
        "realmsCommonConfig" => "Realms通用配置",
        "translationMode" => "翻译模式",
        "translationOverrides" => "翻译覆盖",
        _ => key,
    }
}

/// Whether an option (its key or its Chinese name) contains the search text.
pub fn matches_search(key: &str, needle_lower: &str) -> bool {
    needle_lower.is_empty()
        || key.to_lowercase().contains(needle_lower)
        || option_name(key).to_lowercase().contains(needle_lower)
}

/// UI strings that are not option names.
pub mod text {
    pub const TITLE: &str = "MaLiLib 配置界面 - 0.1.6";
    pub const SEARCH_HINT: &str = "搜索...";
    pub const NO_MATCHES: &str = "无匹配项";
    pub const RESET: &str = "重置";
    pub const YES: &str = "是";
    pub const NO: &str = "否";
    pub const NONE: &str = "无";
    pub const TAB_ALL: &str = "全部";
    pub const TAB_GENERIC: &str = "通用";
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: [&str; 15] = [
        "actionbarHudTicks",
        "configWriteMethod",
        "enableActionbarMessages",
        "enableChestDataTracker",
        "enableConfigSwitcher",
        "enableDataTagErrorMessages",
        "enableNetworkStatusMessages",
        "enableLargeBarrelPreview",
        "keyboardType",
        "ignoredKeys",
        "inGameMessageTimeout",
        "openGuiConfigs",
        "realmsCommonConfig",
        "translationMode",
        "translationOverrides",
    ];

    #[test]
    fn every_registered_generic_option_has_a_chinese_name() {
        for key in KEYS {
            assert_ne!(option_name(key), key, "missing zh_cn name for {key}");
        }
    }

    #[test]
    fn unknown_names_fall_back_to_the_key() {
        assert_eq!(option_name("noSuchOption"), "noSuchOption");
    }

    #[test]
    fn search_matches_keys_and_chinese_names() {
        assert!(matches_search("openGuiConfigs", "gui"));
        assert!(matches_search("openGuiConfigs", "配置"));
        assert!(!matches_search("openGuiConfigs", "keyboard"));
        assert!(matches_search("anything", ""));
    }
}
