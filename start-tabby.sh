#!/usr/bin/env bash
# Tabby / Electron 终端：启用内核级抗闪烁检测（见 crates/tui/src/terminal_compat.rs）
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export NO_ANIMATIONS=1
export DEEPSEEK_TABBY_MODE=1
export TERM="${TERM:-xterm-256color}"
# 若 Tabby 未设置 TERM_PROGRAM，显式标记以便 Rust 运行时识别
export TERM_PROGRAM="${TERM_PROGRAM:-Tabby}"
exec "${ROOT}/start.sh" "$@"
