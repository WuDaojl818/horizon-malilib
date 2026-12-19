# MaLiLib for Horizon — 交接文档

最后更新：2026-12-19 · 当前版本 **0.1.6** · 作者：WuDaojl818（gh-auth 已登录）

## 1. 项目是什么

把 masa 系 Java 版 Minecraft 客户端模组（MaLiLib、Litematica、Syncmatica、Tweakeroo、MiniHUD、ItemScroller，后期 Tweakermore）的 **Minecraft 26.3** 版本（上游 [sakura-ryoko](https://github.com/sakura-ryoko) fork 的 `LTS/26.3` 分支）移植到 **Horizon**（Minecraft Java Edition 26.3 的 Rust 原生重写），做成 **native mod**。

用户已拍板的路线：

- 只做**行为等价**，不逐行翻译 Java；MaLiLib 最小骨架重写 + 其它按功能重写
- **Java 版配置文件直接复制能用**（双向同格式读写同一份 malilib.json）
- **native mod**（WASM 沙箱没有渲染/屏幕 API）
- 完整移植 MaLiLib GUI 控件系统（最终目标）
- 验收：功能清单打到**配置项级别**
- 每个模组**单独一个 GitHub 仓库**，public，**LGPL-3.0**，README 记上游 commit
- 顺序：MaLiLib + Litematica → 共享投影（Syncmatica，先做客户端、兼容 Java 服务端）→ Tweakeroo → MiniHUD + ItemScroller → 后期 Tweakermore

## 2. 仓库与账号

GitHub 账号 **WuDaojl818**（`gh auth status` 显示 keyring 已登录，repo/workflow/read:org scope）。之前另一个账号 ljlisverygood 已被 GitHub 停用。

| 仓库 | 状态 | 上游 (LTS/26.3) |
|---|---|---|
| https://github.com/WuDaojl818/horizon-malilib | **进行中 0.1.6** | sakura-ryoko/malilib @ `0ede174e94153fcefdb247e2c1d7733643562954` |
| https://github.com/WuDaojl818/horizon-litematica | 只有 README/LICENSE/.gitignore | sakura-ryoko/litematica @ `64832e24096d428c3c661d26a6c88a92d5153cb7` |
| https://github.com/WuDaojl818/horizon-syncmatica | 只有 README/LICENSE/.gitignore | sakura-ryoko/syncmatica @ `37a969e571aa4f7c5cc25ab80c49cca4e8a51cc7`（上游 CC0-1.0） |

本地目录：`D:\dsh-project\horizon-malilib`（git 仓库，main 分支）。
上游 Java 源码浅克隆：`D:\dsh-project\tmp\masa\{malilib,litematica,syncmatica,tweakeroo,minihud,itemscroller}`。
Horizon 本体浅克隆：`D:\dsh-project\horizon`（main @ 2026-12-13，带 docs、launcher 源码）。

## 3. 钉死的版本

- Minecraft **26.3**，protocol 777
- mod SDK build **7ec3f5b46c2cd06bff377e8080bffef3e7edff19**（名称 “7ec3f5b46c”，SDK date 2026-12-13，2026-12-14 发布；工具链 Rust 1.99.1）
- `horizon-mod.toml` 的 `[native]`：`game = "26.3"`，`horizon = 7ec3f5b…`，`mixins = 4b21053b491513f3991272cca1898e39889de06c`
- content api 0.2；mod id `malilib`，`side = "client"`，`capabilities = ["registries"]`（manifest schema 强制）
- SDK 解包在 `horizon-malilib/.horizon/sdk/`（不入 git，`cargo horizon-mod` 命令会自动拉取）

## 4. 工具链与命令

本机：Windows，rustc 1.98.1（host）/ SDK 自身要 1.99.1；MSVC BuildTools 14.44 在 `C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools`；JDK 25；Python 3.15；已装 `wasm32-unknown-unknown` target。

- `cargo-horizon-mod` 已安装：`C:\Users\liu\.cargo\bin\cargo-horizon-mod.exe`（`cargo install --locked --git https://github.com/horizon-rust/horizon cargo-horizon-mod`，本机 release 编译花了 112 分钟）
- 构建前套 vcvars（否则可能报 link.exe 相关错误）：

```sh
$vc = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
cmd /c "`"$vc`" >nul 2>&1 && cd /d D:\dsh-project\horizon-malilib && cargo test"
cargo horizon-mod check   # 包规则 + host/wasm32 编译检查 + API 使用报告
cargo horizon-mod build   # 产出 target/horizon-mod/malilib.hmod
```

- 已知无害现象：本地 `build` 末尾会打印 `error: sdk-7ec3f5b…: missing SDK assets: runtime-x86_64-pc-windows-msvc.tar.xz, api-x86_64-pc-windows-msvc.tar.xz`，但退出码 0 且 `.hmod` 已生成（SDK release 只发 windows-gnu 资产）。
- 交付副本：`D:\dsh-project\dist\malilib.hmod`；打包结果在 `target\horizon-mod\malilib.hmod`。

## 5. GitHub 推送与 Actions（踩过的坑）

**不要开自动 CI。** 用户明确担心 Actions 频率导致封号，`workflow_dispatch` 之前是 push/PR 触发，已改成只剩 `on: workflow_dispatch`。别改回去。

- 手动跑 CI：`gh workflow run ci.yml --repo WuDaojl818/horizon-malilib --ref main`，取 run 编号后 `gh run watch <id> --repo WuDaojl818/horizon-malilib --exit-status`，**等到结束再汇报**（用户在意是否真盯了）。
- `git push` 走 github.com:443 经常 `Failed to connect` / `Connection was reset`（用户机器的梯子 TUN 时开时不开）；api.github.com 一直通。
- 当前推送办法：`D:\dsh-project\tmp\gh-api-push.ps1`（gh token + REST API：blobs → tree → commit → PATCH ref）。它读 `D:\dsh-project\tmp\gh-last-synced.txt`（上次已同步的本地 commit）算 diff，成功后写入当前本地 HEAD。最新的同步记录以该文件为准。
- API 生成的 commit 与本地 commit 元数据（时间/时区）不同 → **远端 SHA ≠ 本地 SHA，内容一致**。git 通时 `git fetch origin && git reset --hard origin/main` 对齐。
- 每次推完核对 `gh api repos/WuDaojl818/horizon-malilib/branches/main --jq .commit.sha` 与 `gh run list` 的 headSha：曾因 `git push | Select -Last 1` 静默失败，CI 跑的仍是旧提交。
- device-flow 登录可用 `gh auth login --web`（之前是 REST device code + 后台轮询写 token）。

## 6. 测试环境（用户机器）

- 实例目录 `C:\Users\liu\AppData\Roaming\horizon\instances\horizon-2`
  - native mod 放 `horizon-native-mods\malilib.hmod`
  - 启用：`horizon-mods.txt` 里 `mod.malilib:true`（已有）
  - 配置 `config\malilib.json`（当前是用户测试配置：actionbarHudTicks=50；三个枚举值已由大写旧值改为小写：temp_and_rename / qwerty / vanilla；备份 `D:\dsh-project\tmp\hmod-backup\malilib.json.bak`）
- 游戏必须是 build `7ec3f5b` 对应的 nightly（SDK 日期 2026-12-13）；启动器 settings 里原来选的是 nightly-2026-12-03，已让用户切换。
- 我们找不到 launcher 可执行文件，构建/启动由用户自己在启动器里点；我们负责把新 `.hmod` 拷进实例目录，然后告诉用户重新构建再玩。
- 测试步骤：**进世界后**（标题界面 `mod_screen_open` 返回 false）按住 `A` + `C` 打开配置屏，`Esc` 关；F3 调试字会盖住界面，测前关掉。

## 7. 代码现状（0.1.6）

| 文件 | 作用 | 单测 |
|---|---|---|
| `src/lib.rs` | hooks 接线、屏幕绘制/输入、HUD 状态行、默认注册表 | — |
| `src/config.rs` | Gson 兼容配置模型（ConfigValue / Hotkey / ConfigGroup / ConfigDocument） | 7 |
| `src/registry.rs` | ConfigRegistry / ConfigCategory / ConfigOptionDef（注册默认值、load、save、reset） | 5 |
| `src/hotkeys.rs` | 上游 ScanCodes 292 个键名 + 旧名别名，Keybind::parse / is_pressed_with | 5 |
| `src/horizon_keys.rs` | Horizon `key.keyboard.*` → MaLiLib 名映射，PressedKeys | 6 |
| `src/gui.rs` | 布局函数（ctrl_x/ctrl_w/rows_per_page）、click_value、cycle_option、滑块 range/ratio/slider_value、value_text | 8 |
| `src/json.rs` | 无依赖 JSON 解析/序列化（保序 Object，Number 原样保留） | — |
| `src/lang.rs` | **0.1.6**：15 个 Generic 选项中文名（上游 zh_cn.json）、UI 文案常量、matches_search | 3 |
| `tests/fixtures/malilib.json` | 手写样例（字段名/默认值来自上游；枚举小写；float 5.0） | — |
| `.github/workflows/ci.yml` | 仅 `workflow_dispatch` | — |

**hooks 实现**

- `gui_render_post`：左上状态行 `MaLiLib for Horizon: N/15 registered options loaded; actionbarHudTicks = X; openGuiConfigs = A + C [HELD]; screen = …; last_open = …`；**配置屏打开时不画**（0.1.5 修）
- `input_key`：物理键 → PRESSED；openGuiConfigs 组合成立且无 mod 屏幕时 → `host.mod_screen_open("malilib")`，结果记入 LAST_OPEN（1 ok / 2 refused）
- `screen_render_post`、`screen_mouse_button_pressed_pre`、`screen_mouse_dragged_pre`、`screen_mouse_button_released_pre`、`screen_mouse_scrolled_pre`、`screen_char_typed_pre`、`screen_key_pressed_pre`

**界面（0.1.4 起按用户给的 Java 截图布局）**：纯黑全屏；左上标题 `MaLiLib 配置界面 - 0.1.6`；右上 `MaLiLib ▼`（装饰）；标签 `全部 / 通用`（**装饰，点不动**）；搜索框（真实过滤：英文 key 或中文名，Backspace 删除）；左对齐行（标签中文名 + 值控件 + 小模式按钮 + `重置`）；滚轮滚动 + 右侧滚动条。

**值编辑**：Boolean 点切换（是-绿 / 否-红）；BooleanHotkeyed = `[是/否][键位]`（点键位进入 `按下按键以绑定 X（Esc 取消）`，下一键写绑定）；选项列表循环（configWriteMethod / keyboardType / translationMode，小写枚举串）；有 range 的数字：默认深色文本框，点击进入输入（数字/小数点/负号，Enter 提交 clamp，Esc 取消），旁边小图标按钮（矢量画的滑块/文本框）切滑块，滑块可拖动，松手写回；`重置` 恢复默认；所有改动写回 `config/malilib.json`（保留未知成员）。

**验证**：`cargo test` 34 passed；`cargo horizon-mod check` → 146 API items、`Made for 7ec3f5b`、`portable`。0.1.4 实机截图确认能打开；0.1.5/0.1.6 未再实机确认。

**未做/限制**

- 没有在本机跑游戏，实机验证全靠用户
- HUD 状态行还是英文
- 标签页、右上角下拉是摆设；只有 Generic 一组；Debug/Experimental 未注册；无 tooltip；无 Booleans 热键捕获按钮；小图标是矢量画的
- 只注册了 15 个 Generic 选项、几种值类型；ConfigColor / ConfigStringList 等未做
- 枚举合法值写死为 3 个选项（依据上游枚举 configString 字段）
- 数值 range 仅 `actionbarHudTicks` 1..240、`inGameMessageTimeout` 0.5..15
- 0.1.4 之前曾用大写枚举（TEMP_AND_RENAME/QWERTY/FOLLOW_VANILLA）写过 fixture；真实 Java 是小写。现仓库 fixture 与小写一致

## 8. 上游参考

- MaLiLib 配置 JSON：顶层分组（Generic/Debug/TestOptions/TestHotkeys/Experimental）；组内 key=配置名；bool→JSON bool，int/float→number，ConfigOptionList/Values→字符串（枚举 configString，小写），ConfigHotkey→`{"keys":"…"}`（`settings` 可选），ConfigBooleanHotkeyed→`{"enabled":bool,"hotkey":{…}}`。见 `ConfigUtils.writeConfigBase/readConfigBase`、`IConfigBase`。
- MaLiLib 配置界面（用户截图 2026-12-19，Tweakeroo）：纯黑背景、左上标题、右上 mod 下拉、标签行、搜索、左对齐行（控件列约从宽度 17% 起、宽 ~23%，小图标按钮，重置）；数值默认文本字段 + 图标按钮切滑块；布尔 是(绿)/否(红)；BooleanHotkeyed 两段按钮；右侧滚动条。
- 上游规模：malilib 592 文件 76.4k 行（72 mixin 文件）；litematica 316 / 62.9k / 53；tweakeroo 159 / 20k / 105；minihud 232 / 32k / 38；syncmatica 91 / 7.6k；servux 204 / 30k。
- Horizon：`docs/modding/`（本地）、SDK 解包 `.horizon/sdk/api`。屏幕 API：`ClientHost::mod_screen_open(mod_id)` / `mod_screen()` / `mod_screen_close`；官方示例 `docs/modding/examples/src/widget_screen.rs`；`mod_api::client::widgets`（Button/TextField/Widgets）；DrawContext：`fill/text/sprite/text_width/size`；vanilla 按钮贴图 `gui/sprites/widget/button[_highlighted]`、滑块 `gui/sprites/widget/slider[_highlighted]` + `slider_handle[_highlighted]`。

## 9. 下一步建议

1. 让 `全部/通用` 标签可用（按类别筛选；补 Debug/Experimental 等类别注册）
2. 补全 MaLiLib 其它配置类型与更多选项，接入更多上游 zh_cn 译文
3. 按第 1 节顺序推进 `horizon-litematica`（读 .litematic、渲染）→ `horizon-syncmatica`（自定义 payload 协议兼容 Java 服务端）等
