//! Coalesce `flush()` calls for Electron/xterm.js terminals (Tabby, VS Code, …).
//!
//! Crossterm/ratatui may call `flush()` multiple times per frame; xterm.js repaints
//! on every flush boundary, which reads as flicker. While deferral is enabled,
//! `flush()` becomes a no-op and `commit()` performs one real flush.

use std::cell::Cell;
use std::io::{self, Write};
use std::rc::Rc;

#[derive(Debug, Clone)]
pub(crate) struct FlushGate(Rc<Cell<bool>>);

impl FlushGate {
    #[must_use]
    pub fn new() -> Self {
        Self(Rc::new(Cell::new(false)))
    }

    pub fn mark_pending(&self) {
        self.0.set(true);
    }

    pub fn take_pending(&self) -> bool {
        let pending = self.0.get();
        if pending {
            self.0.set(false);
        }
        pending
    }
}

#[derive(Debug)]
pub(crate) struct DeferFlushWriter<W: Write> {
    inner: W,
    gate: FlushGate,
    defer: bool,
}

impl<W: Write> DeferFlushWriter<W> {
    pub fn new(inner: W, defer: bool, gate: FlushGate) -> Self {
        Self { inner, gate, defer }
    }

    pub fn commit(&mut self) -> io::Result<()> {
        if self.defer && self.gate.take_pending() {
            self.inner.flush()
        } else if !self.defer {
            self.inner.flush()
        } else {
            Ok(())
        }
    }
}

impl<W: Write> Write for DeferFlushWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.defer {
            self.gate.mark_pending();
            Ok(())
        } else {
            self.inner.flush()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write as _};

    #[test]
    fn deferred_flush_batches_until_commit() {
        let gate = FlushGate::new();
        let mut buf = Cursor::new(Vec::new());
        let mut writer = DeferFlushWriter::new(&mut buf, true, gate.clone());
        write!(writer, "hello").unwrap();
        writer.flush().unwrap();
        assert!(gate.0.get());
        writer.commit().unwrap();
        assert!(!gate.0.get());
        assert_eq!(buf.get_ref(), b"hello");
    }
}
