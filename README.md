<p align="center">
  <img src="assets/icon.png" width="112" alt="Agent Board 图标">
</p>

<h1 align="center">Agent Board</h1>

<p align="center">
  一个 macOS 菜单栏小工具：把 Claude、Codex、Cursor、DSH 里所有 agent 会话的状态放在一处，<br>
  谁在等你、谁跑完了一眼就知道，点一下回到对应会话。
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue" alt="License: GPL-3.0"></a>
  <img src="https://img.shields.io/badge/platform-macOS%2012%2B-lightgrey" alt="macOS 12+">
  ·
  <b>中文</b> | <a href="README.en.md">English</a>
</p>

<!-- 配图 1（主图，最重要）：docs/images/panel.png
     内容：从菜单栏展开的面板，最好有 2~3 个“等你处理”、几个“运行中”和“已完成”，
           能看到不同工具的图标和不同颜色的项目标签。
     规格：Retina 截图，宽约 760px（面板本身 380pt），带上方一截菜单栏和图标旁的数字角标；
           浅色模式；去掉真实的私人项目名和提示词（可以用 `pnpm dev` 的示例数据截图）。 -->
<p align="center">
  <img src="docs/images/panel.png" width="436" alt="菜单栏面板">
</p>

## 为什么需要它

同时开着好几个 agent 时，最浪费时间的是“它是不是在等我批准？”和“那个跑完了没有？”。
每个工具各自弹通知、各自在不同窗口里，切来切去很容易漏掉。

Agent Board 只做一件事：**把所有会话的状态汇总到菜单栏**。

- **等你处理**：需要你批准权限、回答问题或确认计划的会话排在最前面，菜单栏图标旁显示数量。
- **运行中 / 已完成**：完成的会话保留 24 小时，附带 agent 最后一句回复。
- **一键回到会话**：点击会话或通知，直接跳到 Claude、Codex 的那个对话，或把对应终端、编辑器窗口切到前台。
- **统一的通知**：一套通知替代各工具自带的通知，可以按工具静音、设置勿扰，正在用那个 app 时自动不打扰。
- **只读**：不读账号凭证，不会替你批准、发送任何内容。

## 支持的工具

| 工具 | “在等你”提醒 | 点击跳转 |
|---|---|---|
| Claude 桌面版（Code 标签页） | 准确 | 直达会话 |
| Claude Code CLI | 准确 | 切到所在终端 |
| Codex app | 准确 | 直达对话 |
| Codex CLI | 准确 | 切到所在终端 |
| Cursor | 推断：45 秒没有动静视为在等你，界面上标注“推断” | 打开项目窗口 |
| [DSH（DeepSeek Harness）](https://github.com/deepseek-ai/deepseek-harness) | 准确 | 切到 DSH 或所在终端 |

Cursor 的权限类 hook 把空输出当成“拒绝”，为了不影响 Cursor 的正常使用，Agent Board 不注册这类 hook，所以只能推断它是否在等你。

不是你自己开的会话（Codex 的子任务、后台任务、`codex exec` / `claude -p` 这类脚本调用）会被识别出来并打上标记，默认隐藏，可以在设置里打开。

<!-- 配图 2：docs/images/board.png
     内容：看板窗口（三列：等你处理 / 运行中 / 已完成），每列有几张卡片。
     规格：Retina 截图，窗口约 1120×720pt；浅色模式；用示例数据。 -->
<p align="center">
  <img src="docs/images/board.png" width="760" alt="看板窗口">
</p>

## 安装

> 要求 macOS 12 或更新版本。预编译版本目前只提供 Apple Silicon（M 系列芯片）版；Intel Mac 请[从源码构建](#开发)。

1. 从 [Releases](https://github.com/co-pine/agent-board/releases) 下载最新的 `Agent Board_<版本>_aarch64.dmg`，把 Agent Board 拖进“应用程序”。
2. 安装包没有经过 Apple 公证，第一次打开时 macOS 会拦截。任选一种方式放行：
   - 在“应用程序”里**右键** Agent Board → **打开** → 再点 **打开**；
   - 或在终端执行：

     ```bash
     xattr -dr com.apple.quarantine "/Applications/Agent Board.app"
     ```

## 使用

1. 打开后，菜单栏出现 Agent Board 图标。点击图标或按 <kbd>⌘</kbd><kbd>L</kbd> 打开面板。
2. 进入 **设置 → 工具接入**，给要用的工具点 **连接**。Agent Board 会先把原配置备份到 `~/.agent-board/backups/`，再写入几条只读的状态回调；点 **断开** 会原样移除。
3. **Codex 需要多一步**：连接后要在 Codex 里信任一次这些 hook。命令行里输入 `/hooks`，或在 Codex app 的 **设置 › Hooks** 中信任。信任完成后设置页的提示会自动消失。
4. 确认通知正常后（设置页里可以“发一条测试通知”），可以关掉各 agent 自带的通知，避免重复。

<!-- 配图 3：docs/images/settings.png
     内容：设置页上半部分，“工具接入”列表（几个已连接、一个未连接）以及“显示”区域的开关。
     规格：Retina 截图，面板尺寸；浅色模式。 -->
<p align="center">
  <img src="docs/images/settings.png" width="436" alt="设置页">
</p>

### 快捷键

<kbd>⌘</kbd><kbd>L</kbd> 在任何 app 里打开/收起面板，可以在 **设置 → 快捷键** 修改或关闭。

面板内：

| 按键 | 作用 |
|---|---|
| 直接打字 | 搜索（打开面板时焦点就在搜索框） |
| <kbd>↑</kbd> <kbd>↓</kbd> | 选择会话 |
| <kbd>↩</kbd> | 跳到会话 |
| <kbd>⌘</kbd><kbd>⌫</kbd> | 移除已完成的会话 |
| <kbd>⌘</kbd><kbd>1</kbd>–<kbd>⌘</kbd><kbd>4</kbd> | 切换筛选（全部 / 等你 / 运行中 / 已完成） |
| <kbd>⌘</kbd><kbd>F</kbd> | 选中搜索内容 |
| <kbd>⌘</kbd><kbd>,</kbd> | 打开设置 |
| <kbd>Esc</kbd> | 清除搜索，或关闭面板 |

### 通知

<!-- 配图 4（可选）：docs/images/notification.png
     内容：一条 macOS 通知横幅，标题如“Claude 在等你”，正文是需要批准的内容和会话标题。
     规格：Retina 截图，只截通知横幅本身即可。 -->

- 会话开始等你、或完成时提醒（都可以单独关闭）；推断出来的等待默认不提醒。
- 点击通知直接跳到对应会话。
- 正在使用该 agent 所在的 app 时不提醒；可以按工具静音，或开启勿扰。

<p align="center">
  <img src="docs/images/notification-settings.jpg" width="378" alt="通知设置与发一条测试通知入口">
</p>

## 工作原理与隐私

```
Claude / Codex / Cursor ──hook──▶ agent-board-hook ──追加一行──▶ ~/.agent-board/events.jsonl ──▶ Agent Board
DSH ──────────────────Cordis 插件─────────────────────────────▶ 同上
```

- 连接某个工具时，Agent Board 在它的配置文件里加入几条 hook，让它在会话开始、提交提示、请求权限、完成等时刻运行一个很小的程序 `agent-board-hook`（DSH 则是加载一个被动的 Cordis 插件）。
- 这个程序只把**会话 ID、工作目录、简短的文字预览（最多 400 字）**追加到本机的 `~/.agent-board/events.jsonl`，然后立刻退出（约 3 毫秒）。它总是返回成功，除了 Cursor 要求的一条放行回复外不输出任何内容，不会阻塞或改变 agent 的行为。
- 不记录工具的输入输出，不读取任何账号凭证。所有数据只在本机，不联网、不上报。
- 事件文件超过 5 MB 时只保留最近 48 小时的记录。
- 为了判断 Codex 会话是不是子任务或后台任务，Agent Board 会以只读方式查询 Codex 本地的线程数据库（`~/.codex/state_*.sqlite`）中该会话的来源字段。
- 应用会在本机写一份诊断日志，不含提示词、会话内容和路径，详见 [docs/diagnostics.md](docs/diagnostics.md)。

`~/.agent-board/` 里的内容：

| 路径 | 用途 |
|---|---|
| `events.jsonl` | hook 写入的事件 |
| `bin/agent-board-hook` | hook 程序（每次启动时与应用内版本同步） |
| `backups/` | 连接、断开前各工具配置文件的备份 |
| `settings.json` | 设置 |
| `diagnostics.jsonl` | 诊断日志（最多 2 MB） |
| `dsh-plugin/` | DSH 的桥接插件（仅连接 DSH 时） |
| `icons/` | 各工具 app 图标的缓存 |

## 卸载

1. 在 **设置 → 工具接入** 里把所有工具 **断开**（会从各工具配置里移除 Agent Board 的条目）。
2. 退出 Agent Board，删除“应用程序”里的 Agent Board。
3. 删除数据目录：

   ```bash
   rm -rf ~/.agent-board
   ```

## 常见问题

**Codex 一直提示“还需在 Codex 里信任一次”？**
在 Codex 里输入 `/hooks`（或 app 的 设置 › Hooks）把 Agent Board 的 hook 全部信任。Agent Board 通过 `~/.codex/config.toml` 里的信任记录判断，全部信任后提示会消失。

**Cursor 的会话显示“推断”是什么意思？**
Cursor 不会告诉外部程序它在等你确认，所以 Agent Board 在它 45 秒没有任何动静时推测它在等你。可能误判，默认不为推断的等待发通知。

**看不到某个会话？**
检查设置 → 显示：子任务、后台任务和脚本调用默认是隐藏的，面板底部会提示隐藏了几个。

**会影响 agent 的速度或行为吗？**
不会。hook 程序只追加一行日志就退出；Codex 的 hook 以异步方式注册，Claude 的 hook 设置了 5 秒超时，任何异常都直接忽略。

## 开发

需要 [Rust](https://rustup.rs/)（stable）、Node.js 20+ 和 [pnpm](https://pnpm.io/)。

```bash
pnpm install
```

```bash
pnpm dev            # 在浏览器里预览界面（示例数据，带调试工具栏）
```

```bash
pnpm app:dev        # 运行桌面应用
```

```bash
pnpm app:build      # 构建 .app / .dmg
```

```bash
cargo test --workspace
```

设置 `AGENT_BOARD_HOME=/some/dir` 可以让应用和 hook 程序改用另一个数据目录，方便测试时不影响自己的数据。

每次发布前更新版本号（版本号显示在设置页底部）：

```bash
pnpm version:bump 0.3.0
```

### 目录结构

```
crates/board-hook   各工具调用的 hook 程序：写一行 events.jsonl 后立刻退出
crates/board-core   与平台无关的核心：事件模型、状态引擎、各工具适配器、安全的配置读写
  adapters/         每个工具一个文件；新增工具 = 在这里加一个文件，并在 all() 里加一行
src-tauri           macOS 外壳；所有系统相关代码在 platform.rs
src                 界面（React）：菜单栏面板、看板窗口、设置
```

想接入新的 agent 工具，参考 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 参与贡献

欢迎提 Issue 和 Pull Request，详见 [CONTRIBUTING.md](CONTRIBUTING.md)。安全问题请按 [SECURITY.md](SECURITY.md) 私下报告。

## 许可证

Copyright © 2026 [co松柏](https://github.com/co-pine)

本项目以 [GPL-3.0-or-later](LICENSE) 授权。

Agent Board 与 Anthropic、OpenAI、Anysphere（Cursor）、DeepSeek 均无关联。文中提到的产品名称和图标归各自所有者所有。
