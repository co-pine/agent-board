# 更新日志

格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

## [未发布]

## [0.2.0]

### 新增
- 识别不是你自己开的会话：Codex 的子任务和审批审核员、Codex 的自动化和后台任务，以及 `codex exec`、`claude -p` 这类脚本调用，分别打上标记。
- 这些会话默认隐藏，不显示也不发通知；可以在 设置 → 显示 中按类型打开。
- Claude Code 的子任务请求批准时，提示是哪个子任务在等你。
- 设置页底部显示版本号。

### 修复
- 打开看板窗口白屏。
- 已经在 Codex 里信任过 hook 后，设置页仍一直提示“还需在 Codex 里信任一次”。

### 变更
- 新的应用图标和菜单栏图标。

## [0.1.0]

首个版本：菜单栏面板和看板窗口，支持 Claude（桌面版和 CLI）、Codex（app 和 CLI）、Cursor、DSH；统一通知；全局快捷键 ⌘L。
