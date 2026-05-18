# Tabby 终端抗闪烁指南

本 fork 在 [Hmbown/DeepSeek-TUI](https://github.com/Hmbown/DeepSeek-TUI)（当前上游 **v0.8.39**）基础上，针对 **Tabby / Electron / xterm.js** 终端做了额外渲染优化。

## 与上游的关系

| 项目 | 说明 |
|------|------|
| 上游官方 | https://github.com/Hmbown/DeepSeek-TUI |
| 上游已有修复 | v0.8.39 去掉 origin-reset 与 clear 之间的 `flush` |
| 本 fork 额外修复 | Tabby 检测、帧级 flush 合并、禁用 DEC 2026 同步输出、256KB 写缓冲 |

**必须使用本仓库编译的二进制**（`./install.sh`），npm 预编译包仍是上游版本，不含 Tabby 补丁。

## 推荐启动

```bash
./install.sh      # 从源码编译 v0.8.30+
./start-tabby.sh  # 设置 DEEPSEEK_TABBY_MODE=1 并启动
```

## Tabby 应用内设置（中文版）

**设置 → 窗口**：

1. 关闭 **Vibrancy / 活力效果 / 半透明**（macOS 毛玻璃）
2. **不透明度** 设为 **100%**
3. **黑客 / Hacks** → 勾选 **禁用 GPU 加速**

改完后 **完全退出 Tabby（⌘Q）** 再打开。

## 技术说明

实现见：

- `crates/tui/src/terminal_compat.rs` — 检测 Tabby（含父进程名 `ps`）
- `crates/tui/src/tui/defer_flush.rs` — 每帧只 flush 一次
- `crates/tui/src/tui/color_compat.rs` — Electron 下 clear 不中途 flush

## 验证版本

```bash
deepseek --version   # 应显示 0.8.30 且为本地 cargo 编译
```
