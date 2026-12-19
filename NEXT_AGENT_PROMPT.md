# 给下一位接手者的提示词（可直接粘贴给下一个 agent）

---

你在 Windows 机器上接手项目 **「把 masa 系模组（MaLiLib 等）移植成 Horizon 的 native mod」**。工作目录 `D:\dsh-project`。

**开工前先读**（按顺序）：

1. `D:\dsh-project\horizon-malilib\HANDOFF.md` —— 交接文档，项目全貌、决策、环境、踩过的坑。
2. `D:\dsh-project\horizon-malilib\src\` 全部源码（当前 0.1.6：lib.rs、config.rs、registry.rs、hotkeys.rs、horizon_keys.rs、gui.rs、json.rs、lang.rs）。
3. 上游 Java 参考：`D:\dsh-project\tmp\masa\malilib`（sakura-ryoko，LTS/26.3）；其它模组在 `tmp\masa\{litematica,syncmatica,tweakeroo,minihud,itemscroller}`。
4. Horizon mod 文档：`D:\dsh-project\horizon\docs\modding`；SDK API 源码：`D:\dsh-project\horizon-malilib\.horizon\sdk\api`。

**硬约束**

- 这是 Horizon **native mod**，钉死 SDK build **7ec3f5b46c2cd06bff377e8080bffef3e7edff19**（MC 26.3，protocol 777）。不要擅自升级 pin。
- 许可证 **LGPL-3.0**。每个模组单独一个 GitHub 仓库（`WuDaojl818/horizon-malilib`、`horizon-litematica`、`horizon-syncmatica` 已建）。
- 用户要求：Java 版 `malilib.json` 直接复制就能用（读写同格式、保留未知成员）。
- **不要给 CI 加 push/PR 触发**——用户担心 Actions 用量被封号；`.github/workflows/ci.yml` 只能 `workflow_dispatch`。不要随手触发 Actions。
- gh 已登录账号 **WuDaojl818**。`git push` 连 github.com 常失败（用户梯子 TUN 不稳）；用 `D:\dsh-project\tmp\gh-api-push.ps1` 走 API 推送（先读它，确认 `D:\dsh-project\tmp\gh-last-synced.txt` 是上次同步的本地 commit）。推完必须核对 `gh api repos/WuDaojl818/horizon-malilib/branches/main --jq .commit.sha` = 最新提交内容，别让 CI 跑旧提交。
- 若手动触发 CI：`gh workflow run ci.yml --repo WuDaojl818/horizon-malilib --ref main`，然后 `gh run watch <run-id> --repo WuDaojl818/horizon-malilib --exit-status` **等到 conclusion 出来再汇报**，不要只说“已排队”。
- 本地构建：先套 MSVC `vcvars64.bat`（见 HANDOFF 第 4 节）；`cargo test`、`cargo horizon-mod check`、`cargo horizon-mod build`；build 末尾那条 `missing SDK assets … windows-msvc.tar.xz` 是已知无害报错，退出码 0。
- 用户在自己机器上用启动器跑游戏（实例 `C:\Users\liu\AppData\Roaming\horizon\instances\horizon-2`，mod 放 `horizon-native-mods\malilib.hmod`，`horizon-mods.txt` 有 `mod.malilib:true`）。我们**不能直接运行游戏**：构建好新 `.hmod` 后覆盖到 `dist\malilib.hmod` **和实例目录**，再让用户在启动器里重新构建、进世界后按 A+C 测试（标题界面打不开 mod 屏幕；F3 要关）。
- 汇报用中文；先结论；区分“验证过（测试/CI/用户实机反馈）”与“只是推测/未实测”。

**当前状态（0.1.6，均已推 GitHub、本地测试通过 34 项、check 146 API items portable）**

- 已有：Gson 兼容配置模型（config.rs）、配置注册表（registry.rs）、热键字符串解析（hotkeys.rs）、Horizon 键名映射 + 按下跟踪（horizon_keys.rs）、布局/点击逻辑（gui.rs）、无依赖 JSON（json.rs）、中文译文（lang.rs）。
- 屏幕：黑底、左上标题、右上 `MaLiLib ▼`、标签 `全部/通用`、搜索框、左对齐行（中文名 + 控件 + 小矢量图标按钮 + 重置）、滚轮滚动、滚动条；布尔/选项循环/数字文本输入/滑块/热键重绑/重置，改完写回 `config/malilib.json`。
- 只注册了 15 个 Generic 选项。

**下一步（按优先级）**

1. 把 `全部 / 通用` 等标签页做成真正可点击的分类筛选；补注册 Debug / Experimental 等类别（上游 `MaLiLibConfigs` 其它分组）。
2. 补全 MaLiLib 其它配置类型（ConfigColor、ConfigStringList、ConfigOptionValues 等）与更多选项、上游 zh_cn 译文。
3. 之后按 HANDOFF 第 1 节的顺序推进 `horizon-litematica`（读 .litematic 并渲染）→ `horizon-syncmatica`（自定义 payload 协议，字节级兼容现有 Java 服务端）→ Tweakeroo → MiniHUD + ItemScroller → 后期 Tweakermore。

做完一步就 `cargo test` + `cargo horizon-mod check`，更新 HANDOFF.md 的“当前版本/状态”，提交并通过 API 推送到 `WuDaojl818/horizon-malilib`。
