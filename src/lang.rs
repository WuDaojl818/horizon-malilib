//! Chinese (zh_cn) display names for registered MaLiLib options and categories,
//! taken from upstream assets/malilib/lang/zh_cn.json (LTS/26.3).

/// Display name of a registered option in Chinese; unknown keys fall back to the key.
pub fn option_name(key: &str) -> &str {
    match key {
        // Generic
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
        "translationLanguage" => "翻译语言",
        "translationMode" => "翻译模式",
        "translationOverrides" => "翻译覆盖",
        // Debug
        "debugMessages" => "调试信息",
        "configElementDebug" => "配置元素调试",
        "inputCancellationDebugging" => "输入取消调试",
        "keybindDebugging" => "按键调试",
        "keybindDebuggingIngame" => "游戏内按键调试",
        "mouseScrollDebug" => "鼠标滚动调试",
        "printTranslationKeys" => "翻译键输出",
        // TestOptions
        "testBoolean" => "布尔值测试",
        "testBooleanHotkeyed" => "带快捷键的布尔测试",
        "testColor" => "颜色测试",
        "testColorList" => "颜色列表测试",
        "testDouble" => "双精度测试",
        "testFloat" => "浮点测试",
        "testInteger" => "整数测试",
        "testOptionList" => "选项列表测试",
        "testConfigOptionValues" => "测试配置选项值",
        "testString" => "字符串测试",
        "testStringList" => "字符串列表测试",
        "testBundlePreviewWidth" => "容器预览宽度测试",
        "testInventoryOverlay" => "容器显示测试",
        "testInventoryOverlayOG" => "原版容器显示测试",
        "testDateTimeList" => "日期时间列表测试",
        "testDurationList" => "持续时间列表测试",
        "testTextAlignment" => "测试文本对齐",
        // TestHotkeys
        "testHotkey" => "testHotkey /X",
        "testInventoryOverlayToggle" => "容器显示切换测试/X",
        "testGuiKeybind" => "GUI键位绑定测试",
        "testGuiEditorKeybind" => "测试 GUI 编辑器快捷键绑定 /X",
        "testGuiFileBrowserKeybind" => "测试 GUI 文件浏览器快捷键绑定 /X",
        "testRunDateTimeTest" => "运行日期时间测试/X",
        // Experimental
        "sortConfigsByName" => "按名称排序",
        "sortExtensionModOptions" => "扩展模组排序",
        "activeConfigProfile" => "激活配置方案",
        _ => key,
    }
}

/// Chinese tab caption for a config group, matching upstream GUI titles.
pub fn category_name(category: &str) -> &str {
    match category {
        "Generic" => "通用",
        "Debug" => "调试",
        "TestOptions" => "测试",
        "TestHotkeys" => "测试快捷键",
        "TestEnum" => "枚举测试",
        "Experimental" => "实验性功能",
        _ => category,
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
    pub const TITLE: &str = "MaLiLib 配置界面 - 0.1.7";
    pub const SEARCH_HINT: &str = "搜索...";
    pub const NO_MATCHES: &str = "无匹配项";
    pub const RESET: &str = "重置";
    pub const YES: &str = "是";
    pub const NO: &str = "否";
    pub const NONE: &str = "无";
    pub const TAB_ALL: &str = "全部";
    pub const TAB_GENERIC: &str = "通用";
    pub const EDIT_TEXT_HINT: &str = "输入文本，Enter 提交（Esc 取消）";
    pub const EDIT_COLOR_HINT: &str = "输入 #AARRGGBB 或 0xAARRGGBB，Enter 提交（Esc 取消）";
    pub const EDIT_LIST_HINT: &str = "多个值用英文逗号分隔；含逗号、引号或首尾空格时用双引号包住，Enter 提交（Esc 取消）";
    pub const EDIT_COLOR_LIST_HINT: &str = "多个颜色用英文逗号分隔（#AARRGGBB），Enter 提交（Esc 取消）";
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

    #[test]
    fn every_registered_option_in_every_category_has_an_upstream_chinese_name() {
        let reg = crate::catalog::defaults();
        assert_eq!(reg.total(), 49);
        for category in &reg.categories {
            assert_ne!(category_name(&category.name), category.name, "missing tab caption for {}", category.name);
            for option in &category.options {
                assert_ne!(
                    option_name(&option.name),
                    option.name,
                    "missing zh_cn name for {}.{}",
                    category.name,
                    option.name
                );
            }
        }
    }

    #[test]
    fn category_names_follow_upstream_gui_titles_and_fall_back_to_the_key() {
        assert_eq!(category_name("Generic"), "通用");
        assert_eq!(category_name("Debug"), "调试");
        assert_eq!(category_name("TestOptions"), "测试");
        assert_eq!(category_name("TestHotkeys"), "测试快捷键");
        assert_eq!(category_name("Experimental"), "实验性功能");
        assert_eq!(category_name("ExtensionMod"), "ExtensionMod");
        assert_eq!(text::TITLE, "MaLiLib 配置界面 - 0.1.7");
    }
}
