# Tabby 终端抗闪烁指南

本仓库在 upstream DeepSeek-TUI 基础上增加了 **Tabby / Electron 终端** 自动缓解逻辑。

## 自动行为（无需配置）

在 Tabby、VS Code 终端、Hyper、Cursor 等环境中启动时，运行时会：

- 强制 `low_motion` + 关闭 `fancy_animations`
- 启用 `calm_mode`、关闭 `paste_burst_detection`
- **禁用 DEC 2026 同步输出**（Electron 上该特性常导致闪屏）
- 降低页脚动画刷新频率

实现见 `crates/tui/src/terminal_compat.rs`。

## 推荐启动

```bash
./start-tabby.sh
```

## Tabby 应用内设置

Settings → Window → Hacks：

1. 勾选 **Disable GPU acceleration**
2. 关闭 **Acrylic** 毛玻璃背景

## 从源码运行（包含 Tabby 修复）

```bash
cargo install --path crates/cli --locked
cargo install --path crates/tui --locked
export DEEPSEEK_TABBY_MODE=1
deepseek --skip-onboarding --no-mouse-capture
```
