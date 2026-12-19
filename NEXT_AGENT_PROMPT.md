# 给下一位接手者的提示词（可直接粘贴给下一个 agent）

---

你在 Windows 机器上接手项目 **「把 masa 系模组（MaLiLib 等）移植成 Horizon 的 native mod」**。工作目录 `D:\dsh-project`。

**开工前先读**（按顺序）：

1. `D:\dsh-project\horizon-malilib\HANDOFF.md` —— 交接文档，项目全貌、决策、环境、踩过的坑。
2. `D:\dsh-project\horizon-malilib\src\` 全部源码（当前 0.1.7：lib.rs、catalog.rs、config.rs、registry.rs、hotkeys.rs、horizon_keys.rs、gui.rs、json.rs、lang.rs）。
3. 上游 Java 参考：`D:\dsh-project\tmp\masa\malilib`（sakura-ryoko，LTS/26.3）；其它模组在 `tmp\masa\{litematica,syncmatica,tweakeroo,minihud,itemscroller}`。
4. Horizon mod 文档：`D:\dsh-project\horizon\docs\modding`；SDK API 源码：`D:\dsh-project\horizon-malilib\.horizon\sdk\api`。

**硬约束**

- 这是 Horizon **native mod**，钉死 SDK build **7ec3f5b46c2cd06bff377e8080bffef3e7edff19**（MC 26.3，protocol 777）。不要擅自升级 pin。
- 许可证 **LGPL-3.0**。每个模组单独一个 GitHub 仓库（`WuDaojl818/horizon-malilib`、`horizon-litematica`、`horizon-syncmatica` 已建）。
- 用户要求：Java 版 `malilib.json` 直接复制就能用（读写同格式、保留未知成员）。
- **不要给 CI 加 push/PR 触发**——用户担心 Actions 用量被封号；`.github/workflows/ci.yml` 只能 `workflow_dispatch`。不要随手触发 Actions。
- gh 已登录账号 **WuDaojl818**。`git push` 连 github.com 常失败（用户梯子 TUN 不稳）；用已修复 CRLF 上传问题的 `D:\dsh-project\tmp\gh-api-push.ps1` 走 API 推送（先读它，确认 `D:\dsh-project\tmp\gh-last-synced.txt` 是上次同步的本地 commit）。推完不仅核对 `gh api repos/WuDaojl818/horizon-malilib/branches/main --jq .commit.sha`，还要核对远端 commit 的 `.tree.sha` 等于本地 `git rev-parse HEAD^{tree}`——只比 branch SHA 或文字内容不够，旧助手曾把 CRLF 工作区原始字节上传导致 tree 不一致；详情见 HANDOFF 第 5 节。
- 若手动触发 CI：`gh workflow run ci.yml --repo WuDaojl818/horizon-malilib --ref main`，然后 `gh run watch <run-id> --repo WuDaojl818/horizon-malilib --exit-status` **等到 conclusion 出来再汇报**，不要只说“已排队”。
- 本地构建：先套 MSVC `vcvars64.bat`（见 HANDOFF 第 4 节）；`cargo test`、`cargo horizon-mod check`、`cargo horizon-mod build`；build 先打印 `Built`，末尾那条 `missing SDK assets … windows-msvc.tar.xz` 是已知环境缺 windows-msvc 资产；0.1.7 实测 `build` 退出码是 1（不是 0），但 `.hmod` 已写出，需检查产物时间、内嵌版本、zip 清单与哈希，详见 HANDOFF 第 4 节。
- 用户在自己机器上用启动器跑游戏（实例 `C:\Users\liu\AppData\Roaming\horizon\instances\horizon-2`，mod 放 `horizon-native-mods\malilib.hmod`，`horizon-mods.txt` 有 `mod.malilib:true`）。我们**不能直接运行游戏**：构建好新 `.hmod` 后覆盖到 `dist\malilib.hmod` **和实例目录**，再让用户在启动器里重新构建、进世界后按 A+C 测试（标题界面打不开 mod 屏幕；F3 要关）。
- 汇报用中文；先结论；区分“验证过（测试/CI/用户实机反馈）”与“只是推测/未实测”。

**当前状态（0.1.7，已推 GitHub、本地测试通过 47 项、check 158 API items portable；0.1.7 待用户实机验收）**

- 已有：Gson 兼容配置模型（config.rs，含 Color/ColorList/StringList/OptionList/OptionValues）、注册表按类型解释与 clamp（registry.rs）、选项目录（catalog.rs）、热键字符串解析（hotkeys.rs）、Horizon 键名映射 + 按下跟踪（horizon_keys.rs）、筛选/编辑逻辑（gui.rs）、无依赖 JSON（json.rs）、中文译文（lang.rs）。
- 屏幕：黑底、左上标题、右上 `MaLiLib ▼`、**可点击分类标签** `全部/通用/调试/测试/测试快捷键/实验性功能`，搜索按当前分类同时过滤；左对齐行、滚轮滚动、滚动条；布尔/热键/枚举/数字文本与滑块/纯字符串/颜色/字符串列表/颜色列表/重置，成功改动写回 `config/malilib.json` 并保留未知成员。
- 已注册 49 项：Generic 16、Debug 7、TestOptions 17、TestHotkeys 6、Experimental 3。未支持/未注册的 debug-only 测试类型与限制见 HANDOFF 第 7 节。

**下一步（按优先级）**

1. 先让用户实机验收 0.1.7 的标签筛选与新编辑器（本地只有单测/静态检查）。
2. 按需要继续补全 MaLiLib：TestOptions 的方块状态/锁定列表/ConfigTable、TestEnum 两组、上游独立颜色/列表编辑页、tooltip、完整 KeybindSettings、真实翻译资源加载。
3. 之后按 HANDOFF 第 1 节的顺序推进 `horizon-litematica`（读 .litematic 并渲染）→ `horizon-syncmatica`（自定义 payload 协议，字节级兼容现有 Java 服务端）→ Tweakeroo → MiniHUD + ItemScroller → 后期 Tweakermore。

做完一步就 `cargo test` + `cargo horizon-mod check`，更新 HANDOFF.md 的“当前版本/状态”，提交并通过 API 推送到 `WuDaojl818/horizon-malilib`。
