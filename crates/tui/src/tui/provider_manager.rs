//! `/providers` management modal — list, add, edit, and delete provider
//! configurations without leaving the TUI.
//!
//! Two states:
//! 1. **List** — shows all configured providers with name, base_url, model,
//!    API key status, and active marker. Enter edits, `a` adds, `d` deletes
//!    (with confirmation), `s` switches the active provider.
//! 2. **Form** — a four-field form for editing or adding a provider:
//!    name (read-only in edit mode), base_url, model, api_key (masked).
//!    Tab/Shift+Tab moves focus, Enter saves, Esc cancels.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    prelude::Stylize,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Widget},
};

use crate::palette;
use crate::tui::app::App;
use crate::tui::views::{ModalKind, ModalView, ViewAction, ViewEvent};

// ── Types ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ManagerStage {
    List,
    Form,
    DeleteConfirm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FormField {
    Name,
    BaseUrl,
    Model,
    ApiKey,
}

impl FormField {
    fn next(self) -> Self {
        match self {
            Self::Name => Self::BaseUrl,
            Self::BaseUrl => Self::Model,
            Self::Model => Self::ApiKey,
            Self::ApiKey => Self::Name,
        }
    }

    fn prev(self) -> Self {
        match self {
            Self::Name => Self::ApiKey,
            Self::BaseUrl => Self::Name,
            Self::Model => Self::BaseUrl,
            Self::ApiKey => Self::Model,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::BaseUrl => "Base URL",
            Self::Model => "Model",
            Self::ApiKey => "API Key",
        }
    }
}

#[derive(Debug, Clone)]
struct ProviderEntry {
    name: String,
    base_url: String,
    model: String,
    has_api_key: bool,
    is_active: bool,
    #[allow(dead_code)]
    is_builtin: bool,
}

#[derive(Debug, Clone)]
struct FormState {
    name: String,
    name_readonly: bool,
    base_url: String,
    model: String,
    api_key: String,
    api_key_was_set: bool,
    focused: FormField,
    is_add: bool,
}

// ── View ──────────────────────────────────────────────────────────────────

pub struct ProviderManagerView {
    stage: ManagerStage,
    providers: Vec<ProviderEntry>,
    selected_idx: usize,
    form: Option<FormState>,
    #[allow(dead_code)]
    active_provider: String,
    status: Option<String>,
}

impl ProviderManagerView {
    #[must_use]
    pub fn new(app: &App) -> Self {
        let active = app.api_provider.as_str().to_string();
        let providers = Self::load_providers(&active);
        Self {
            stage: ManagerStage::List,
            providers,
            selected_idx: 0,
            form: None,
            active_provider: active,
            status: None,
        }
    }

    fn load_providers(active: &str) -> Vec<ProviderEntry> {
        let mut providers: Vec<ProviderEntry> = crate::config::ApiProvider::all()
            .iter()
            .map(|p| {
                let name = p.as_str().to_string();
                let (base_url, model) = Self::builtin_defaults(*p);
                ProviderEntry {
                    is_active: name == active,
                    name,
                    base_url,
                    model,
                    has_api_key: false, // populated below
                    is_builtin: true,
                }
            })
            .collect();

        // Enrich with live config data
        if let Ok(configs) = crate::config::list_provider_configs() {
            for (cfg_name, cfg_base_url, cfg_model, cfg_has_key) in &configs {
                if let Some(entry) = providers.iter_mut().find(|e| e.name == *cfg_name) {
                    if !cfg_base_url.is_empty() {
                        entry.base_url = cfg_base_url.clone();
                    }
                    if !cfg_model.is_empty() {
                        entry.model = cfg_model.clone();
                    }
                    entry.has_api_key = *cfg_has_key;
                } else {
                    // Custom provider not in built-in list
                    providers.push(ProviderEntry {
                        name: cfg_name.clone(),
                        base_url: cfg_base_url.clone(),
                        model: cfg_model.clone(),
                        has_api_key: *cfg_has_key,
                        is_active: *cfg_name == active,
                        is_builtin: false,
                    });
                }
            }
        }

        // Fallback: check env vars for API keys
        for entry in &mut providers {
            if !entry.has_api_key {
                entry.has_api_key = has_env_key_for(&entry.name);
            }
        }

        providers
    }

    fn builtin_defaults(provider: crate::config::ApiProvider) -> (String, String) {
        use crate::config::ApiProvider;
        let base_url = match provider {
            ApiProvider::Deepseek | ApiProvider::DeepseekCN => {
                crate::config::DEFAULT_DEEPSEEK_BASE_URL.to_string()
            }
            ApiProvider::NvidiaNim => crate::config::DEFAULT_NVIDIA_NIM_BASE_URL.to_string(),
            ApiProvider::Openai => crate::config::DEFAULT_OPENAI_BASE_URL.to_string(),
            ApiProvider::Openrouter => crate::config::DEFAULT_OPENROUTER_BASE_URL.to_string(),
            ApiProvider::Novita => crate::config::DEFAULT_NOVITA_BASE_URL.to_string(),
            ApiProvider::Fireworks => crate::config::DEFAULT_FIREWORKS_BASE_URL.to_string(),
            ApiProvider::Sglang => crate::config::DEFAULT_SGLANG_BASE_URL.to_string(),
            ApiProvider::Vllm => crate::config::DEFAULT_VLLM_BASE_URL.to_string(),
            ApiProvider::Ollama => crate::config::DEFAULT_OLLAMA_BASE_URL.to_string(),
        };
        let model = match provider {
            ApiProvider::Ollama => crate::config::DEFAULT_OLLAMA_MODEL.to_string(),
            _ => "deepseek-v4-pro".to_string(),
        };
        (base_url, model)
    }

    fn current_entry(&self) -> Option<&ProviderEntry> {
        self.providers.get(self.selected_idx)
    }

    fn open_form(&mut self, is_add: bool) {
        if is_add {
            self.form = Some(FormState {
                name: String::new(),
                name_readonly: false,
                base_url: "http://localhost:11434/v1".to_string(),
                model: String::new(),
                api_key: String::new(),
                api_key_was_set: false,
                focused: FormField::Name,
                is_add: true,
            });
        } else if let Some(entry) = self.current_entry() {
            self.form = Some(FormState {
                name: entry.name.clone(),
                name_readonly: true,
                base_url: entry.base_url.clone(),
                model: entry.model.clone(),
                api_key: String::new(),
                api_key_was_set: entry.has_api_key,
                focused: FormField::BaseUrl,
                is_add: false,
            });
        }
        self.stage = ManagerStage::Form;
        self.status = None;
    }

    // ── Rendering ──────────────────────────────────────────────────────

    fn render_list(&self, area: Rect, buf: &mut Buffer) {
        let outer = Block::default()
            .title(Line::from(Span::styled(
                " Provider Manager ",
                Style::default()
                    .fg(palette::DEEPSEEK_SKY)
                    .add_modifier(Modifier::BOLD),
            )))
            .title_bottom(Line::from(vec![
                Span::styled(" ↑↓ ", Style::default().fg(palette::TEXT_MUTED)),
                Span::raw("move "),
                Span::styled(" Enter ", Style::default().fg(palette::TEXT_MUTED)),
                Span::raw("edit "),
                Span::styled(" a ", Style::default().fg(palette::TEXT_MUTED)),
                Span::raw("add "),
                Span::styled(" d ", Style::default().fg(palette::TEXT_MUTED)),
                Span::raw("del "),
                Span::styled(" s ", Style::default().fg(palette::TEXT_MUTED)),
                Span::raw("switch "),
                Span::styled(" Esc ", Style::default().fg(palette::TEXT_MUTED)),
                Span::raw("close "),
            ]))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(palette::BORDER_COLOR))
            .style(Style::default());
        let inner = outer.inner(area);
        outer.render(area, buf);

        let mut lines: Vec<Line> = Vec::with_capacity(self.providers.len() + 2);
        // Header
        lines.push(Line::from(vec![Span::styled(
            "  Name            Base URL                          Model              Key",
            Style::default().fg(palette::TEXT_MUTED),
        )]));
        lines.push(Line::from(""));

        for (idx, entry) in self.providers.iter().enumerate() {
            let is_selected = idx == self.selected_idx;
            let label_style = if is_selected {
                Style::default()
                    .fg(palette::SELECTION_TEXT)
                    .bg(palette::SELECTION_BG)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(palette::TEXT_PRIMARY)
            };
            let hint_style = if is_selected {
                Style::default()
                    .fg(palette::SELECTION_TEXT)
                    .bg(palette::SELECTION_BG)
            } else {
                Style::default().fg(palette::TEXT_MUTED)
            };

            let marker = if is_selected { "▸" } else { " " };
            let active = if entry.is_active { "*" } else { " " };
            let key_status = if entry.has_api_key { "✓" } else { "✗" };
            let key_color = if entry.has_api_key {
                palette::STATUS_SUCCESS
            } else {
                palette::STATUS_WARNING
            };
            let key_span = Span::styled(key_status, Style::default().fg(key_color));

            let base_url_trunc = truncate_str(&entry.base_url, 30);
            let model_trunc = truncate_str(&entry.model, 16);

            lines.push(Line::from(vec![
                Span::raw(" "),
                Span::styled(marker, label_style),
                Span::raw(" "),
                Span::styled(
                    format!("{:<15}", truncate_str(&entry.name, 15)),
                    label_style,
                ),
                Span::styled(active, label_style),
                Span::raw(" "),
                Span::styled(format!("{:<30}", base_url_trunc), hint_style),
                Span::raw("  "),
                Span::styled(format!("{:<16}", model_trunc), hint_style),
                Span::raw("  "),
                key_span,
            ]));
        }

        Paragraph::new(lines).render(inner, buf);

        // Status message if any
        if let Some(ref status) = self.status {
            let status_area = Rect {
                x: area.x + 2,
                y: area.y + area.height.saturating_sub(2),
                width: area.width.saturating_sub(4),
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                status,
                Style::default().fg(palette::DEEPSEEK_SKY),
            )))
            .render(status_area, buf);
        }
    }

    fn render_form(&self, area: Rect, buf: &mut Buffer) {
        let title = if self.form.as_ref().is_some_and(|f| f.is_add) {
            " Add Provider "
        } else {
            " Edit Provider "
        };
        let outer = Block::default()
            .title(Line::from(Span::styled(
                title,
                Style::default()
                    .fg(palette::DEEPSEEK_SKY)
                    .add_modifier(Modifier::BOLD),
            )))
            .title_bottom(Line::from(vec![
                Span::styled(" Tab ", Style::default().fg(palette::TEXT_MUTED)),
                Span::raw("next "),
                Span::styled(" Enter ", Style::default().fg(palette::TEXT_MUTED)),
                Span::raw("save "),
                Span::styled(" Esc ", Style::default().fg(palette::TEXT_MUTED)),
                Span::raw("cancel "),
            ]))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(palette::BORDER_COLOR))
            .style(Style::default());
        let inner = outer.inner(area);
        outer.render(area, buf);

        let Some(ref form) = self.form else {
            return;
        };

        let fields: [(FormField, &str, bool); 4] = [
            (FormField::Name, &form.name, form.name_readonly),
            (FormField::BaseUrl, &form.base_url, false),
            (FormField::Model, &form.model, false),
            (FormField::ApiKey, &form.api_key, false),
        ];

        let mut lines: Vec<Line> = Vec::new();
        for (field, value, readonly) in &fields {
            let is_focused = *field == form.focused;
            let field_style = if is_focused {
                Style::default()
                    .fg(palette::DEEPSEEK_SKY)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(palette::TEXT_MUTED)
            };
            let value_style = if is_focused {
                Style::default()
                    .fg(palette::SELECTION_TEXT)
                    .bg(palette::SELECTION_BG)
            } else if *readonly {
                Style::default().fg(palette::TEXT_MUTED)
            } else {
                Style::default().fg(palette::TEXT_PRIMARY)
            };

            let display_value = if *field == FormField::ApiKey && !value.is_empty() {
                mask_key(value)
            } else if value.is_empty() && is_focused {
                "(type here)".to_string()
            } else if value.is_empty() {
                "(not set)".to_string()
            } else {
                value.to_string()
            };

            let cursor = if is_focused { "▎" } else { " " };
            lines.push(Line::from(vec![
                Span::styled(format!("  {:<10}", field.label()), field_style),
                Span::styled(format!("{cursor} {display_value}"), value_style),
            ]));
            lines.push(Line::from(""));
        }

        Paragraph::new(lines).render(inner, buf);
    }

    fn render_delete_confirm(&self, area: Rect, buf: &mut Buffer) {
        let entry = self.current_entry();
        let name = entry.map(|e| e.name.as_str()).unwrap_or("?");
        let outer = Block::default()
            .title(Line::from(Span::styled(
                " Delete Provider ",
                Style::default().fg(palette::STATUS_WARNING).bold(),
            )))
            .title_bottom(Line::from(vec![
                Span::styled(" Enter ", Style::default().fg(palette::TEXT_MUTED)),
                Span::raw("confirm "),
                Span::styled(" Esc ", Style::default().fg(palette::TEXT_MUTED)),
                Span::raw("cancel "),
            ]))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(palette::STATUS_WARNING))
            .style(Style::default());
        let inner = outer.inner(area);
        outer.render(area, buf);

        let lines = vec![
            Line::from(Span::styled(
                format!("  Delete provider \"{name}\"?"),
                Style::default().fg(palette::TEXT_PRIMARY),
            )),
            Line::from(""),
            Line::from(Span::styled(
                "  This cannot be undone. The config file will be updated.",
                Style::default().fg(palette::TEXT_MUTED),
            )),
        ];
        Paragraph::new(lines).render(inner, buf);
    }

    // ── Navigation ─────────────────────────────────────────────────────

    fn move_up(&mut self) {
        if self.selected_idx > 0 {
            self.selected_idx -= 1;
        }
    }

    fn move_down(&mut self) {
        if self.selected_idx + 1 < self.providers.len() {
            self.selected_idx += 1;
        }
    }

    fn cycle_focus(&mut self, forward: bool) {
        if let Some(ref mut form) = self.form {
            form.focused = if forward {
                form.focused.next()
            } else {
                form.focused.prev()
            };
        }
    }

    #[allow(dead_code)]
    fn form_field_mut(&mut self, field: FormField) -> Option<&mut String> {
        self.form.as_mut().map(|f| match field {
            FormField::Name => &mut f.name,
            FormField::BaseUrl => &mut f.base_url,
            FormField::Model => &mut f.model,
            FormField::ApiKey => &mut f.api_key,
        })
    }

    fn insert_char_at_focus(&mut self, ch: char) {
        let Some(ref mut form) = self.form else { return };
        if form.focused == FormField::Name && form.name_readonly {
            return;
        }
        match form.focused {
            FormField::Name => form.name.push(ch),
            FormField::BaseUrl => form.base_url.push(ch),
            FormField::Model => form.model.push(ch),
            FormField::ApiKey => form.api_key.push(ch),
        }
    }

    fn backspace_at_focus(&mut self) {
        let Some(ref mut form) = self.form else { return };
        if form.focused == FormField::Name && form.name_readonly {
            return;
        }
        match form.focused {
            FormField::Name => { form.name.pop(); }
            FormField::BaseUrl => { form.base_url.pop(); }
            FormField::Model => { form.model.pop(); }
            FormField::ApiKey => { form.api_key.pop(); }
        }
    }

    fn submit_form(&mut self) -> ViewAction {
        let Some(form) = self.form.take() else {
            return ViewAction::None;
        };
        self.stage = ManagerStage::List;
        self.status = Some("Provider saved.".to_string());

        let api_key = if form.api_key.is_empty() && form.api_key_was_set {
            // Keep existing key — send empty to signal "don't change"
            String::new()
        } else {
            form.api_key.clone()
        };

        ViewAction::Emit(ViewEvent::ProviderManagerApplied {
            provider: form.name.clone(),
            base_url: form.base_url.clone(),
            model: form.model.clone(),
            api_key,
        })
    }
}

// ── ModalView impl ────────────────────────────────────────────────────────

impl ModalView for ProviderManagerView {
    fn kind(&self) -> ModalKind {
        ModalKind::ProviderManager
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn handle_paste(&mut self, text: &str) -> bool {
        if self.stage == ManagerStage::Form {
            let sanitized: String = text.chars().filter(|c| !c.is_control()).collect();
            if !sanitized.is_empty() {
                let Some(ref mut form) = self.form else { return false };
                if form.focused == FormField::Name && form.name_readonly {
                    return false;
                }
                match form.focused {
                    FormField::Name => form.name.push_str(&sanitized),
                    FormField::BaseUrl => form.base_url.push_str(&sanitized),
                    FormField::Model => form.model.push_str(&sanitized),
                    FormField::ApiKey => form.api_key.push_str(&sanitized),
                }
            }
            true
        } else {
            false
        }
    }

    fn handle_key(&mut self, key: KeyEvent) -> ViewAction {
        match self.stage {
            ManagerStage::List => match key.code {
                KeyCode::Esc => ViewAction::Close,
                KeyCode::Up => {
                    self.move_up();
                    ViewAction::None
                }
                KeyCode::Down => {
                    self.move_down();
                    ViewAction::None
                }
                KeyCode::Enter => {
                    self.open_form(false);
                    ViewAction::None
                }
                KeyCode::Char('a') => {
                    self.open_form(true);
                    ViewAction::None
                }
                KeyCode::Char('d') => {
                    if self.current_entry().is_some() {
                        self.stage = ManagerStage::DeleteConfirm;
                    }
                    ViewAction::None
                }
                KeyCode::Char('s') => {
                    if let Some(entry) = self.current_entry() {
                        let name = entry.name.clone();
                        self.status = Some(format!("Switched to {name}."));
                        return ViewAction::Emit(ViewEvent::ProviderManagerSwitchTo {
                            provider: name,
                        });
                    }
                    ViewAction::None
                }
                _ => ViewAction::None,
            },
            ManagerStage::Form => match key.code {
                KeyCode::Esc => {
                    self.form = None;
                    self.stage = ManagerStage::List;
                    ViewAction::None
                }
                KeyCode::Tab => {
                    self.cycle_focus(true);
                    ViewAction::None
                }
                KeyCode::BackTab => {
                    self.cycle_focus(false);
                    ViewAction::None
                }
                KeyCode::Enter => self.submit_form(),
                KeyCode::Backspace => {
                    self.backspace_at_focus();
                    ViewAction::None
                }
                KeyCode::Char('h') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.backspace_at_focus();
                    ViewAction::None
                }
                KeyCode::Char(ch)
                    if !key.modifiers.contains(KeyModifiers::CONTROL) && !ch.is_control() =>
                {
                    self.insert_char_at_focus(ch);
                    ViewAction::None
                }
                _ => ViewAction::None,
            },
            ManagerStage::DeleteConfirm => match key.code {
                KeyCode::Esc => {
                    self.stage = ManagerStage::List;
                    ViewAction::None
                }
                KeyCode::Enter => {
                    if let Some(entry) = self.current_entry() {
                        let name = entry.name.clone();
                        self.stage = ManagerStage::List;
                        self.status = Some(format!("Deleted {name}."));
                        return ViewAction::Emit(ViewEvent::ProviderManagerDelete {
                            provider: name,
                        });
                    }
                    ViewAction::None
                }
                _ => ViewAction::None,
            },
        }
    }

    fn render(&self, area: Rect, buf: &mut Buffer) {
        let popup_width = 74.min(area.width.saturating_sub(4)).max(50);
        let popup_height = match self.stage {
            ManagerStage::List => 18,
            ManagerStage::Form => 15,
            ManagerStage::DeleteConfirm => 9,
        }
        .min(area.height.saturating_sub(4))
        .max(8);
        let popup_area = Rect {
            x: area.x + (area.width.saturating_sub(popup_width)) / 2,
            y: area.y + (area.height.saturating_sub(popup_height)) / 2,
            width: popup_width,
            height: popup_height,
        };

        Clear.render(popup_area, buf);

        match self.stage {
            ManagerStage::List => self.render_list(popup_area, buf),
            ManagerStage::Form => self.render_form(popup_area, buf),
            ManagerStage::DeleteConfirm => self.render_delete_confirm(popup_area, buf),
        }
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────

fn truncate_str(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => format!("{}…", &s[..idx]),
        None => s.to_string(),
    }
}

fn mask_key(input: &str) -> String {
    let trimmed = input.trim();
    let len = trimmed.chars().count();
    if len == 0 {
        return String::new();
    }
    if len <= 4 {
        return "*".repeat(len);
    }
    let visible: String = trimmed
        .chars()
        .rev()
        .take(4)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    format!("{}{}", "*".repeat(len - 4), visible)
}

fn has_env_key_for(provider_name: &str) -> bool {
    let var_name = match provider_name {
        "deepseek" | "deepseek-cn" => "DEEPSEEK_API_KEY",
        "nvidia-nim" => "NVIDIA_API_KEY",
        "openai" => "OPENAI_API_KEY",
        "openrouter" => "OPENROUTER_API_KEY",
        "novita" => "NOVITA_API_KEY",
        "fireworks" => "FIREWORKS_API_KEY",
        "sglang" => "SGLANG_API_KEY",
        "vllm" => "VLLM_API_KEY",
        "ollama" => "OLLAMA_API_KEY",
        _ => return false,
    };
    std::env::var(var_name).is_ok_and(|v| !v.trim().is_empty())
}

// ── Tests ─────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_key_hides_most_chars() {
        let masked = mask_key("sk-1234567890abcdef");
        assert!(masked.starts_with("*********"));
        assert!(masked.ends_with("cdef"));
        assert!(!masked.contains("sk-1234567890"));
    }

    #[test]
    fn mask_key_short_input_all_stars() {
        assert_eq!(mask_key("ab"), "**");
        assert_eq!(mask_key(""), "");
    }

    #[test]
    fn truncate_str_adds_ellipsis() {
        assert_eq!(truncate_str("hello world", 5), "hello…");
        assert_eq!(truncate_str("hi", 10), "hi");
        assert_eq!(truncate_str("", 5), "");
    }

    #[test]
    fn form_field_cycle() {
        assert_eq!(FormField::Name.next(), FormField::BaseUrl);
        assert_eq!(FormField::ApiKey.next(), FormField::Name);
        assert_eq!(FormField::Name.prev(), FormField::ApiKey);
    }
}
