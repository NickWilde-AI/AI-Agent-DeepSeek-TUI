//! Terminal capability probes for Electron-based emulators (Tabby, VS Code, Hyper, …).
//!
//! These terminals often cannot sustain 120 FPS ratatui redraws and may mishandle
//! DEC 2026 synchronized output, which shows up as visible flicker during streaming.

/// Terminals that should use the 30 FPS low-motion cap and disable fancy animations.
#[must_use]
pub fn should_force_low_motion() -> bool {
    if env_truthy("NO_ANIMATIONS") || env_truthy("DEEPSEEK_LOW_MOTION") {
        return true;
    }
    electron_like_terminal()
}

/// Electron / webview-backed terminals where DEC 2026 batching tends to flicker.
#[must_use]
pub fn electron_like_terminal() -> bool {
    if env_truthy("DEEPSEEK_TABBY_MODE") || env_truthy("DEEPSEEK_ELECTRON_TERMINAL") {
        return true;
    }

    for (key, value) in [
        ("TERM_PROGRAM", std::env::var("TERM_PROGRAM").ok()),
        ("LC_TERMINAL", std::env::var("LC_TERMINAL").ok()),
    ] {
        if let Some(v) = value
            && electron_like_term_name(&v)
        {
            tracing::debug!(%key, term = %v, "electron-like terminal detected");
            return true;
        }
    }

    // Tabby historically did not always set TERM_PROGRAM; common session hints.
    for key in [
        "TABBY_CONFIG_DIRECTORY",
        "TABBY_PLUGINS",
        "TABBY_SESSION",
    ] {
        if std::env::var_os(key).is_some() {
            tracing::debug!(env = key, "electron-like terminal detected via Tabby env");
            return true;
        }
    }

    if parent_process_is_electron_host() {
        tracing::debug!("electron-like terminal detected via parent process name");
        return true;
    }

    false
}

/// macOS/Linux: Tabby often runs shells without setting `TERM_PROGRAM=Tabby`.
#[must_use]
fn parent_process_is_electron_host() -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::process::parent_id;
        let ppid = parent_id();
        if ppid <= 1 {
            return false;
        }
        let output = std::process::Command::new("ps")
            .args(["-o", "comm=", "-p", &ppid.to_string()])
            .output();
        if let Ok(out) = output {
            let name = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            return [
                "tabby", "electron", "code helper", "cursor", "hyper",
            ]
            .iter()
            .any(|needle| name.contains(needle));
        }
    }
    false
}

/// Whether to emit DEC 2026 synchronized-update wrappers around full frames.
#[must_use]
pub fn supports_synchronized_output() -> bool {
    !electron_like_terminal()
}

/// Whether viewport resets can interleave a `flush()` between the origin-reset
/// escape and the following `terminal.clear()`. Electron / webview-backed
/// terminals (Tabby, VS Code, Hyper, Cursor, …) do NOT tolerate this — the
/// intermediate flush forces a visible blank frame before the clear can act.
///
/// When this returns `false`, callers should skip the `TERMINAL_ORIGIN_RESET +
/// flush` preamble and rely solely on ratatui's diff-based `terminal.clear()`.
/// On the alt-screen buffer this is safe because no child-process scroll-region
/// leakage can persist across frames.
#[must_use]
pub fn use_viewport_reset_with_flush() -> bool {
    !electron_like_terminal()
}

/// Footer/status animation tick interval (ms). Slower on Electron terminals.
#[must_use]
pub fn status_animation_interval_ms() -> u64 {
    if should_force_low_motion() {
        200
    } else {
        80
    }
}

fn electron_like_term_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    [
        "vscode",
        "tabby",
        "hyper",
        "electron",
        "cursor",
        "windterm", // some builds identify as windterm in TERM_PROGRAM
    ]
    .iter()
    .any(|needle| n.contains(needle))
}

fn env_truthy(key: &str) -> bool {
    match std::env::var(key) {
        Ok(v) => matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        ),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_guard() -> std::sync::MutexGuard<'static, ()> {
        crate::test_support::lock_test_env()
    }

    fn clear_electron_env() {
        for key in [
            "NO_ANIMATIONS",
            "DEEPSEEK_LOW_MOTION",
            "DEEPSEEK_TABBY_MODE",
            "DEEPSEEK_ELECTRON_TERMINAL",
            "TERM_PROGRAM",
            "LC_TERMINAL",
            "TABBY_CONFIG_DIRECTORY",
            "TABBY_PLUGINS",
            "TABBY_SESSION",
        ] {
            // SAFETY: tests serialise env mutation through env_guard().
            unsafe {
                std::env::remove_var(key);
            }
        }
    }

    #[test]
    fn tabby_term_program_forces_low_motion_profile() {
        let _g = env_guard();
        clear_electron_env();
        // SAFETY: serialised by env_guard.
        unsafe {
            std::env::set_var("TERM_PROGRAM", "Tabby");
        }
        assert!(electron_like_terminal());
        assert!(should_force_low_motion());
        assert!(!supports_synchronized_output());
        assert_eq!(status_animation_interval_ms(), 200);
        clear_electron_env();
    }

    #[test]
    fn tabby_session_env_is_detected() {
        let _g = env_guard();
        clear_electron_env();
        // SAFETY: serialised by env_guard.
        unsafe {
            std::env::set_var("TABBY_SESSION", "1");
        }
        assert!(electron_like_terminal());
        clear_electron_env();
    }

    #[test]
    fn wezterm_is_not_electron_like() {
        let _g = env_guard();
        clear_electron_env();
        // SAFETY: serialised by env_guard.
        unsafe {
            std::env::set_var("TERM_PROGRAM", "WezTerm");
        }
        assert!(!electron_like_terminal());
        assert!(supports_synchronized_output());
        clear_electron_env();
    }

    #[test]
    fn electron_terminals_skip_viewport_flush() {
        let _g = env_guard();
        clear_electron_env();
        // SAFETY: serialised by env_guard.
        unsafe {
            std::env::set_var("TERM_PROGRAM", "Tabby");
        }
        // Tabby should NOT use the viewport-reset-with-flush pattern.
        assert!(!use_viewport_reset_with_flush());
        clear_electron_env();

        // WezTerm (non-Electron) SHOULD use it.
        assert!(use_viewport_reset_with_flush());
    }
}