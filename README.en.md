<p align="center">
  <img src="assets/icon.png" width="112" alt="Agent Board icon">
</p>

<h1 align="center">Agent Board</h1>

<p align="center">
  A macOS menu bar app that shows every agent session from Claude, Codex, Cursor and DSH in one place.<br>
  See at a glance which agent is waiting for you and which has finished, and click to jump back.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue" alt="License: GPL-3.0"></a>
  <img src="https://img.shields.io/badge/platform-macOS%2012%2B-lightgrey" alt="macOS 12+">
  ·
  <a href="README.md">中文</a> | <b>English</b>
</p>

<!-- Image: docs/images/panel.png. See docs/images/README.md -->
<p align="center">
  <img src="docs/images/panel.png" width="436" alt="Menu bar panel">
</p>

> The UI is currently in Chinese only.

## Why

When several agents run at once, the time sink is "is it waiting for my approval?" and "has that one finished?". Each tool notifies on its own, in its own window.

Agent Board does one thing: **it collects the state of every session in your menu bar.**

- **Waiting for you**: sessions that need a permission, an answer or a plan approval come first, with a count next to the menu bar icon.
- **Running / Done**: finished sessions stay for 24 hours with the agent's last reply.
- **Jump back**: click a session or a notification to go straight to that Claude or Codex conversation, or bring its terminal or editor to front.
- **One set of notifications**: it replaces each tool's own notifications. You can mute per tool and use Do Not Disturb, and it stays quiet while you're already in that app.
- **Read-only**: it never reads account credentials and never approves or sends anything for you.

## Supported tools

| Tool | "Waiting for you" | Click to jump |
|---|---|---|
| Claude desktop (Code tab) | Exact | Straight to the session |
| Claude Code CLI | Exact | Brings its terminal to front |
| Codex app | Exact | Straight to the thread |
| Codex CLI | Exact | Brings its terminal to front |
| Cursor | Inferred after 45 s of inactivity, and labelled as inferred | Opens the project's window |
| [DSH (DeepSeek Harness)](https://github.com/deepseek-ai/deepseek-harness) | Exact | Brings DSH or its terminal to front |

Cursor treats empty output from its permission hooks as a denial. So Agent Board never registers those hooks, and it can only infer whether Cursor is waiting.

Some sessions are not ones you started yourself: Codex subagents, background jobs, and scripted runs such as `codex exec` or `claude -p`. Agent Board recognises and labels them. They are hidden by default, and you can show them in Settings.

<!-- Image: docs/images/board.png -->
<p align="center">
  <img src="docs/images/board.png" width="760" alt="Board window">
</p>

## Install

> Needs macOS 12 or later. Prebuilt downloads are Apple Silicon only. On an Intel Mac, [build from source](#development).

1. Download the latest `Agent Board_<version>_aarch64.dmg` from [Releases](https://github.com/co-pine/agent-board/releases) and drag Agent Board into Applications.
2. The app isn't notarized by Apple, so macOS blocks it on first launch. To allow it, do either of these:
   - **Right-click** Agent Board in Applications, choose **Open**, then **Open** again.
   - Or run:

     ```bash
     xattr -dr com.apple.quarantine "/Applications/Agent Board.app"
     ```

## Usage

1. Agent Board shows an icon in the menu bar. Click it or press <kbd>⌘</kbd><kbd>L</kbd> to open the panel.
2. In **Settings → 工具接入 (tool connections)**, click **连接 (Connect)** for each tool you use.
   - Agent Board first backs up the tool's config to `~/.agent-board/backups/`, then adds a few read-only status hooks.
   - **断开 (Disconnect)** removes them again.
3. **Codex needs one more step:** trust the hooks once in Codex. In the CLI, run `/hooks`. In the app, go to **Settings › Hooks**. The note in Settings disappears once they're trusted.
4. Settings can send a test notification. Once notifications work, you can turn off each agent's own notifications to avoid duplicates.

<!-- Image: docs/images/settings.png -->
<p align="center">
  <img src="docs/images/settings.png" width="436" alt="Settings">
</p>

### Keyboard

<kbd>⌘</kbd><kbd>L</kbd> toggles the panel from any app. You can change it or turn it off in **Settings → 快捷键 (shortcuts)**.

| Key | Action |
|---|---|
| Just type | Search (the search field has focus when the panel opens) |
| <kbd>↑</kbd> <kbd>↓</kbd> | Select a session |
| <kbd>↩</kbd> | Jump to the session |
| <kbd>⌘</kbd><kbd>⌫</kbd> | Remove a finished session |
| <kbd>⌘</kbd><kbd>1</kbd>–<kbd>⌘</kbd><kbd>4</kbd> | Switch filter |
| <kbd>⌘</kbd><kbd>F</kbd> | Select the search text |
| <kbd>⌘</kbd><kbd>,</kbd> | Open settings |
| <kbd>Esc</kbd> | Clear the search, or close the panel |

### Notifications

Agent Board can notify you when a session needs your input or finishes. Click a notification to return to the session.

<p align="center">
  <img src="docs/images/notification-settings.jpg" width="378" alt="Notification settings with the Send a test notification button">
</p>

## How it works and privacy

```
Claude / Codex / Cursor ──hook──▶ agent-board-hook ──append──▶ ~/.agent-board/events.jsonl ──▶ Agent Board
DSH ───────────────────Cordis plugin───────────────────────▶ same file
```

- Connecting a tool adds a few hooks to its config. Each hook runs the tiny `agent-board-hook` program at lifecycle points: session start, prompt submitted, permission requested, finished. For DSH, a passive Cordis plugin does the same job.
- `agent-board-hook` appends only the session id, the working directory and short text previews (at most 400 characters) to `~/.agent-board/events.jsonl`, then exits in about 3 ms.
  - It always succeeds and prints nothing, except the pass-through answer Cursor requires.
  - It never blocks or changes what the agent does.
- Tool inputs and outputs are not recorded. Account credentials are never read.
- Everything stays on your Mac. There is no network access and no telemetry.
- When the event file passes 5 MB, only the last 48 hours are kept.
- To tell whether a Codex session is a subagent or a background job, Agent Board reads that thread's source fields from Codex's local thread database (`~/.codex/state_*.sqlite`), read-only.
- The app keeps a local diagnostics log. It contains no prompts, conversation content or paths. See [docs/diagnostics.md](docs/diagnostics.md) (Chinese).

## Uninstall

1. Disconnect every tool in **Settings → 工具接入**. This removes Agent Board's entries from each tool's config.
2. Quit Agent Board and delete it from Applications.
3. Delete its data:

   ```bash
   rm -rf ~/.agent-board
   ```

## Development

You need [Rust](https://rustup.rs/) (stable), Node.js 20 or later, and [pnpm](https://pnpm.io/).

```bash
pnpm install
```

```bash
pnpm dev            # preview the UI in a browser with mock data and a debug toolbar
```

```bash
pnpm app:dev        # run the desktop app
```

```bash
pnpm app:build      # build the .app / .dmg
```

```bash
cargo test --workspace
```

Set `AGENT_BOARD_HOME=/some/dir` to point both the app and the hook program at a separate data directory.

Bump the version before each release. It is shown at the bottom of Settings.

```bash
pnpm version:bump 0.3.0
```

```
crates/board-hook   The hook program tools call: appends one line to events.jsonl and exits
crates/board-core   Platform-independent core: event model, state engine, adapters, safe config editing
  adapters/         One file per tool. To add a tool, add a file here and a line in all()
src-tauri           The macOS shell. OS-specific code lives in platform.rs
src                 UI (React): menu bar panel, board window, settings
```

## Contributing

Issues and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md). Report security issues privately as described in [SECURITY.md](SECURITY.md).

## License

Copyright © 2026 [co松柏](https://github.com/co-pine)

Licensed under [GPL-3.0-or-later](LICENSE).

Agent Board is not affiliated with Anthropic, OpenAI, Anysphere (Cursor) or DeepSeek. Product names and icons belong to their respective owners.
