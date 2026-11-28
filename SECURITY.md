# 安全策略 / Security Policy

Agent Board 会修改 Claude、Codex、Cursor、DSH 的配置文件，并在这些 agent 运行时执行 hook 程序，所以安全问题对我们很重要。

Agent Board edits the config files of several agent tools and runs a hook program inside them, so we take security issues seriously.

## 报告漏洞 / Reporting a vulnerability

**请不要在公开 Issue 里报告安全问题。** 请通过 GitHub 的 [私密漏洞报告](https://github.com/co-pine/agent-board/security/advisories/new) 提交，内容包括：

- 影响的版本，以及问题所在的组件（hook 程序、配置读写、应用本身）；
- 复现步骤；
- 可能造成的影响。

我们会尽快确认，并在修复发布后致谢（如果你愿意）。

**Please do not report security issues in public issues.** Use GitHub's [private vulnerability reporting](https://github.com/co-pine/agent-board/security/advisories/new) instead.

## 范围 / Scope

我们特别关心这几类问题 / We especially care about:

- hook 程序可能阻塞、改变或泄露 agent 的行为和数据 / the hook altering, blocking or leaking agent behaviour or data
- 配置文件被破坏、无法恢复，或被写入非预期内容 / corrupting other tools' config files or writing unexpected content to them
- 事件、诊断日志里记录了不应记录的敏感信息 / sensitive data ending up in the event or diagnostics logs
