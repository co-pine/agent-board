# 配图清单

`panel.png`、`board.png`、`settings.png`、`notification-settings.jpg` 已用示例数据生成（浏览器预览加 `?shot` 参数会隐藏调试工具栏）。只剩可选的 `notification.png` 需要手动截。

README 里引用的图片放在这个目录。优先使用 Retina（2x）浅色截图；不要露出真实的私人项目名、提示词或路径，建议用 `pnpm dev` 的示例数据截图（浏览器预览底部的调试工具栏可以切换面板 / 看板和深浅色）。

| 文件 | 用在 | 内容 | 建议尺寸 |
|---|---|---|---|
| `panel.png` | README 顶部主图 | 菜单栏展开的面板：几个“等你处理”、“运行中”、“已完成”，能看出不同工具图标和项目标签；最好带上方菜单栏和图标旁的数字 | 宽 760px（面板 380pt） |
| `board.png` | “支持的工具”之后 | 看板窗口三列，每列几张卡片 | 约 2240×1440px（窗口 1120×720pt） |
| `settings.png` | “使用”一节 | 设置页上半部分：工具接入列表（已连接 / 未连接）和“显示”开关 | 宽 760px |
| `notification-settings.jpg` | “通知”一节 | 通知开关和“发一条测试通知”入口 | 只截通知设置区 |
| `notification.png`（可选） | “通知”一节 | 一条 macOS 通知横幅，例如“Claude 在等你” | 只截横幅 |

放好 `notification.png` 后，可把横幅放到两份 README 的通知设置图旁边。

可选：做一张 1280×640 的社交预览图（GitHub 仓库 Settings → Social preview），图标 + 名称 + 面板截图。
