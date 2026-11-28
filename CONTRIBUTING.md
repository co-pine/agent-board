# 参与贡献

感谢你愿意改进 Agent Board！Issue 和 Pull Request 用中文或英文都可以。

## 开始之前

- 修 bug、改文案这类小改动可以直接提 PR。
- 新功能、接入新工具或较大的改动，先开一个 Issue 说明想法，避免白做。

## 本地开发

```bash
pnpm install
pnpm dev          # 浏览器里预览界面（示例数据）
pnpm app:dev      # 运行桌面应用
```

开发时建议设置一个独立的数据目录，避免改动影响你自己正在用的配置：

```bash
AGENT_BOARD_HOME=/tmp/agent-board-dev pnpm app:dev
```

## 提交 PR 前

```bash
cargo test -p board-core -p agent-board-hook
pnpm build        # TypeScript 类型检查 + 前端构建
```

- 一个 PR 只做一件事，说明改了什么、为什么改、怎么验证的。
- 改了界面的，附一张前后对比截图。
- 用户能感知到的改动，在 [CHANGELOG.md](CHANGELOG.md) 的“未发布”下加一行。

## 几条不能破坏的约定

这个项目的代码运行在别人的 agent 里，改动时请特别注意：

1. **hook 程序（`crates/board-hook`）绝不能影响 agent**：总是以 0 退出、不输出内容（工具明确要求的放行回复除外）、尽快退出、不发起网络请求。
2. **只存必要的信息**：会话 ID、工作目录、简短预览。不记录工具的输入输出、文件内容或任何凭证。
3. **修改别人的配置文件要可逆**：先备份，只增删自己的条目（用标记识别），断开时原样恢复。参考 `crates/board-core/src/hookfile.rs`。
4. **不替用户做决定**：不自动批准权限、不发送消息。

## 接入一个新的 agent 工具

1. 在 `crates/board-core/src/adapters/` 新建一个文件，实现 `Adapter` trait：
   - `hooks()`：要注册哪些事件；
   - `map()`：每个事件对应什么状态变化（运行中 / 在等你 / 完成）；
   - `jump()`：点击后怎么回到会话（深链接最好，其次是打开项目窗口或切换 app）。
2. 在 `adapters/mod.rs` 的 `all()` 里加一行。
3. 在 `crates/board-core/src/tests.rs` 里加测试，覆盖一次完整的会话流程。
4. 如果需要 app 图标，在 `src-tauri/src/lib.rs` 的 `tool_bundle` 里加上它的 bundle id。

## 发布（维护者）

1. `pnpm version:bump x.y.z`（新功能升中间位，修 bug 升末位），把 CHANGELOG 的“未发布”改成这个版本。
2. 构建时去掉本机路径、使用 ad-hoc 签名：

   ```bash
   RUSTFLAGS="--remap-path-prefix=$HOME/.cargo/registry/src=/cargo --remap-path-prefix=$HOME/.cargo/git/checkouts=/cargo-git --remap-path-prefix=$HOME/.rustup=/rustup --remap-path-prefix=$PWD=/agent-board" APPLE_SIGNING_IDENTITY=- pnpm app:build
   ```

3. 把 `target/release/bundle/dmg/` 下的 dmg 上传到 GitHub Release。

## 许可

提交贡献即表示你同意以 [GPL-3.0-or-later](LICENSE) 授权你的代码。
