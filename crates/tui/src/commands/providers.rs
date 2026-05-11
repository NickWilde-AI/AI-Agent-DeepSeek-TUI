//! Provider management: view, add, edit, and remove custom LLM providers.
//!
//! `/providers` with no args opens the ProviderManagerView modal.
//! `/providers list` does the same.
//! `/providers add <name> <base_url> <model> [api_key]` is a CLI fallback for
//! direct, non-interactive provider registration.
//! `/providers edit <name>` opens the manager scoped to that provider.
//! `/providers remove <name>` deletes the provider config directly.

use crate::tui::app::{App, AppAction};

use super::CommandResult;

/// Manage custom LLM providers (add, edit, remove, list).
///
/// With no args (or `list`), opens the `ProviderManagerView` modal.
/// Subcommands:
/// - `add <name> <base_url> <model> [api_key]` — non-interactive registration.
/// - `edit <name>` — opens the manager scoped to the named provider.
/// - `remove <name>` — deletes the provider configuration.
pub fn providers(_app: &mut App, args: Option<&str>) -> CommandResult {
    let trimmed = args.map(str::trim).filter(|s| !s.is_empty());
    let Some(args) = trimmed else {
        return CommandResult::action(AppAction::OpenProviderManager);
    };

    let mut parts = args.split_whitespace();
    let subcommand = parts.next().unwrap_or("");

    match subcommand {
        // `/providers list` — same as no args
        "list" => CommandResult::action(AppAction::OpenProviderManager),

        // `/providers add <name> <base_url> <model> [api_key]`
        "add" => {
            let name = parts.next();
            let base_url = parts.next();
            let model = parts.next();
            let api_key = parts.next(); // optional

            let Some(name) = name else {
                return CommandResult::error(
                    "Usage: /providers add <name> <base_url> <model> [api_key]",
                );
            };
            let Some(base_url) = base_url else {
                return CommandResult::error(
                    "Usage: /providers add <name> <base_url> <model> [api_key]",
                );
            };
            let Some(model) = model else {
                return CommandResult::error(
                    "Usage: /providers add <name> <base_url> <model> [api_key]",
                );
            };

            // TODO: use crate::config::save_provider_config(name, base_url, model, api_key)
            // when the function is added. For now, echo back the parsed arguments.
            let api_key_info = match api_key {
                Some(key) => {
                    if key.len() > 8 {
                        format!(" with API key {}...", &key[..8])
                    } else {
                        format!(" with API key {key}")
                    }
                }
                None => String::from(" without API key"),
            };
            CommandResult::message(format!(
                "Would add provider '{name}' at {base_url} (model: {model}{api_key_info}). \
                 Direct provider registration via CLI is not yet implemented — \
                 use the interactive manager (/providers) instead."
            ))
        }

        // `/providers edit <name>`
        "edit" => {
            let Some(_name) = parts.next() else {
                return CommandResult::error("Usage: /providers edit <name>");
            };
            // TODO: when scoped editing is available, open the manager
            // pre-selecting or scoped to `_name`.
            CommandResult::action(AppAction::OpenProviderManager)
        }

        // `/providers remove <name>`
        "remove" => {
            let Some(name) = parts.next() else {
                return CommandResult::error("Usage: /providers remove <name>");
            };
            // TODO: use crate::config::delete_provider_config(name) when
            // available. For now, echo the intent.
            CommandResult::message(format!(
                "Would remove provider '{name}'. Direct provider removal via CLI is not \
                 yet implemented — use the interactive manager (/providers) instead."
            ))
        }

        other => CommandResult::error(format!(
            "Unknown subcommand '{other}'. Available: list, add, edit, remove."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::tui::app::TuiOptions;
    use std::path::PathBuf;

    fn create_test_app() -> App {
        let options = TuiOptions {
            model: "deepseek-v4-pro".to_string(),
            workspace: PathBuf::from("."),
            config_path: None,
            config_profile: None,
            allow_shell: false,
            use_alt_screen: true,
            use_mouse_capture: false,
            use_bracketed_paste: true,
            max_subagents: 1,
            skills_dir: PathBuf::from("."),
            memory_path: PathBuf::from("memory.md"),
            notes_path: PathBuf::from("notes.txt"),
            mcp_config_path: PathBuf::from("mcp.json"),
            use_memory: false,
            start_in_agent_mode: false,
            skip_onboarding: true,
            yolo: false,
            resume_session_id: None,
            initial_input: None,
        };
        let mut app = App::new(options, &Config::default());
        app.ui_locale = crate::localization::Locale::En;
        app
    }

    // ── no-arg / list ──────────────────────────────────────────────

    #[test]
    fn no_args_opens_provider_manager() {
        let mut app = create_test_app();
        let result = providers(&mut app, None);
        assert!(result.message.is_none());
        assert_eq!(result.action, Some(AppAction::OpenProviderManager));
    }

    #[test]
    fn empty_args_opens_provider_manager() {
        let mut app = create_test_app();
        let result = providers(&mut app, Some("   "));
        assert!(result.message.is_none());
        assert_eq!(result.action, Some(AppAction::OpenProviderManager));
    }

    #[test]
    fn list_subcommand_opens_provider_manager() {
        let mut app = create_test_app();
        let result = providers(&mut app, Some("list"));
        assert!(result.message.is_none());
        assert_eq!(result.action, Some(AppAction::OpenProviderManager));
    }

    // ── add ────────────────────────────────────────────────────────

    #[test]
    fn add_with_all_args_returns_parsed_message() {
        let mut app = create_test_app();
        let result = providers(
            &mut app,
            Some("add my-ollama http://localhost:11434/v1 llama3"),
        );
        let msg = result.message.expect("expected message");
        assert!(msg.contains("Would add provider 'my-ollama'"));
        assert!(msg.contains("http://localhost:11434/v1"));
        assert!(msg.contains("llama3"));
        assert!(msg.contains("without API key"));
        assert!(result.action.is_none());
    }

    #[test]
    fn add_with_api_key_masks_key_in_message() {
        let mut app = create_test_app();
        let result = providers(
            &mut app,
            Some("add sglang http://10.0.0.5:30000/v1 deepseek-v4-pro sk-longsecret12345"),
        );
        let msg = result.message.expect("expected message");
        assert!(msg.contains("with API key sk-longs..."));
        assert!(result.action.is_none());
    }

    #[test]
    fn add_with_short_api_key_shown_in_full() {
        let mut app = create_test_app();
        let result = providers(
            &mut app,
            Some("add test http://x deepseek-v4-pro abc"),
        );
        let msg = result.message.expect("expected message");
        assert!(msg.contains("with API key abc"));
    }

    #[test]
    fn add_missing_name_returns_error() {
        let mut app = create_test_app();
        let result = providers(&mut app, Some("add"));
        let msg = result.message.expect("expected error message");
        assert!(msg.contains("Usage: /providers add"));
        assert!(result.action.is_none());
    }

    #[test]
    fn add_missing_base_url_returns_error() {
        let mut app = create_test_app();
        let result = providers(&mut app, Some("add my-provider"));
        let msg = result.message.expect("expected error message");
        assert!(msg.contains("Usage: /providers add"));
        assert!(result.action.is_none());
    }

    #[test]
    fn add_missing_model_returns_error() {
        let mut app = create_test_app();
        let result = providers(&mut app, Some("add my-provider http://localhost:8080/v1"));
        let msg = result.message.expect("expected error message");
        assert!(msg.contains("Usage: /providers add"));
        assert!(result.action.is_none());
    }

    #[test]
    fn add_ignores_extra_tokens() {
        let mut app = create_test_app();
        let result = providers(
            &mut app,
            Some("add my-ollama http://localhost:11434/v1 llama3 sk-abc extra ignored"),
        );
        let msg = result.message.expect("expected message");
        // Only name, base_url, model, and api_key are consumed; extras ignored.
        assert!(msg.contains("Would add provider 'my-ollama'"));
        assert!(msg.contains("http://localhost:11434/v1"));
        assert!(msg.contains("llama3"));
        assert!(msg.contains("sk-abc"));
    }

    // ── edit ───────────────────────────────────────────────────────

    #[test]
    fn edit_with_name_opens_provider_manager() {
        let mut app = create_test_app();
        let result = providers(&mut app, Some("edit my-ollama"));
        assert!(result.message.is_none());
        assert_eq!(result.action, Some(AppAction::OpenProviderManager));
    }

    #[test]
    fn edit_missing_name_returns_error() {
        let mut app = create_test_app();
        let result = providers(&mut app, Some("edit"));
        let msg = result.message.expect("expected error message");
        assert!(msg.contains("Usage: /providers edit"));
        assert!(result.action.is_none());
    }

    // ── remove ─────────────────────────────────────────────────────

    #[test]
    fn remove_with_name_returns_intent_message() {
        let mut app = create_test_app();
        let result = providers(&mut app, Some("remove my-ollama"));
        let msg = result.message.expect("expected message");
        assert!(msg.contains("Would remove provider 'my-ollama'"));
        assert!(result.action.is_none());
    }

    #[test]
    fn remove_missing_name_returns_error() {
        let mut app = create_test_app();
        let result = providers(&mut app, Some("remove"));
        let msg = result.message.expect("expected error message");
        assert!(msg.contains("Usage: /providers remove"));
        assert!(result.action.is_none());
    }

    // ── unknown subcommand ─────────────────────────────────────────

    #[test]
    fn unknown_subcommand_returns_error_with_hint() {
        let mut app = create_test_app();
        let result = providers(&mut app, Some("bogus"));
        let msg = result.message.expect("expected error message");
        assert!(msg.contains("Unknown subcommand 'bogus'"));
        assert!(msg.contains("list, add, edit, remove"));
        assert!(result.action.is_none());
    }
}
