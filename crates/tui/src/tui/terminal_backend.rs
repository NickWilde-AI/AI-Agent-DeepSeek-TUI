//! Shared terminal backend type aliases for the interactive TUI.

use std::io::{BufWriter, Stdout};

use ratatui::Terminal;

use super::color_compat::ColorCompatBackend;
use super::defer_flush::DeferFlushWriter;

pub(crate) type TerminalWriter = DeferFlushWriter<BufWriter<Stdout>>;
pub(crate) type AppTerminal = Terminal<ColorCompatBackend<TerminalWriter>>;
