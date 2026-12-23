use std::collections::HashSet;
use std::io::stdout;
use std::path::PathBuf;

use crossterm::{
    event::KeyCode,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
    Frame, Terminal,
};

use crate::config::{extract_tool_section, replace_tool_section, AgmConfig, Config};
use crate::editor;
use crate::linker::{self, LinkStatus};
use crate::paths::{contract_tilde, expand_tilde};
use crate::skills;

// ---------------------------------------------------------------------------
// Data model
// ---------------------------------------------------------------------------

/// Which agm config field a row represents
#[derive(Debug, Clone, PartialEq)]
pub enum AgmField {
    Prompt,
    Skills,
    Agents,
    Commands,
    Source,
}

/// Which linkable field a tool row represents
#[derive(Debug, Clone, PartialEq)]
pub enum LinkField {
    Prompt,
    Skills,
    Agents,
    Commands,
}

impl LinkField {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "prompt" => Some(LinkField::Prompt),
            "skills" => Some(LinkField::Skills),
            "agents" => Some(LinkField::Agents),
            "commands" => Some(LinkField::Commands),
            _ => None,
        }
    }

    /// The central path this field links to, and whether it is a directory link.
    pub fn target(&self, config: &Config) -> (PathBuf, bool) {
        let (raw, is_dir) = match self {
            LinkField::Prompt => (&config.agm.prompt_source, false),
            LinkField::Skills => (&config.agm.skills_source, true),
            LinkField::Agents => (&config.agm.agents_source, true),
            LinkField::Commands => (&config.agm.commands_source, true),
        };
        (expand_tilde(raw), is_dir)
    }

    /// The **Feature** key used in config (`agm.disabled`, `resolved_link_path`).
    pub fn key(&self) -> &'static str {
        match self {
            LinkField::Prompt => "prompt",
            LinkField::Skills => "skills",
            LinkField::Agents => "agents",
            LinkField::Commands => "commands",
        }
    }
}

impl AgmField {
    /// The **Feature** key, or `""` for the source directory (not a Feature).
    pub fn feature_key(&self) -> &'static str {
        match self {
            AgmField::Prompt => "prompt",
            AgmField::Skills => "skills",
            AgmField::Agents => "agents",
            AgmField::Commands => "commands",
            AgmField::Source => "",
        }
    }
}

/// Which file-group type a row represents
#[derive(Debug, Clone, PartialEq)]
pub enum FileGroup {
    Settings,
    Auth,
    Mcp,
}

/// A single row in the tool TUI list
#[derive(Debug, Clone)]
pub enum ToolRow {
    AgmHeader,
    AgmItem(AgmField),
    ToolHeader {
        key: String,
        name: String,
        installed: bool,
    },
    StatusHeader {
        tool_key: String,
    },
    LinkItem {
        tool_key: String,
        field: LinkField,
    },
    FileGroupHeader {
        tool_key: String,
        group: FileGroup,
    },
    FileItem {
        tool_key: String,
        group: FileGroup,
        index: usize,
    },
}

fn group_key_suffix(group: &FileGroup) -> &'static str {
    match group {
        FileGroup::Settings => "settings",
        FileGroup::Auth => "auth",
        FileGroup::Mcp => "mcp",
    }
}

fn group_label(group: &FileGroup) -> &'static str {
    match group {
        FileGroup::Settings => "settings",
        FileGroup::Auth => "auth",
        FileGroup::Mcp => "mcp",
    }
}

/// Build the flat list of rows from config state and expanded sections.
pub fn build_rows(config: &Config, expanded: &HashSet<String>) -> Vec<ToolRow> {
    let mut rows = Vec::new();

    // agm section
    rows.push(ToolRow::AgmHeader);
    if expanded.contains("agm") {
        rows.push(ToolRow::AgmItem(AgmField::Source));
        rows.push(ToolRow::AgmItem(AgmField::Prompt));
        rows.push(ToolRow::AgmItem(AgmField::Skills));
        rows.push(ToolRow::AgmItem(AgmField::Agents));
        rows.push(ToolRow::AgmItem(AgmField::Commands));
    }

    // Tool sections — BTreeMap gives alphabetical order
    for (key, tool) in &config.tools {
        let installed = tool.is_installed();
        rows.push(ToolRow::ToolHeader {
            key: key.clone(),
            name: tool.name.clone(),
            installed,
        });
        if expanded.contains(key) {
            // Status sub-group (links)
            rows.push(ToolRow::StatusHeader {
                tool_key: key.clone(),
            });
            let status_key = format!("{}:status", key);
            if expanded.contains(&status_key) {
                let all_fields = [
                    LinkField::Prompt,
                    LinkField::Skills,
                    LinkField::Agents,
                    LinkField::Commands,
                ];
                for field in &all_fields {
                    let label = field.key();
                    if tool.is_field_configured(label) {
                        rows.push(ToolRow::LinkItem {
                            tool_key: key.clone(),
                            field: field.clone(),
                        });
                    }
                }
            }
            // File groups
            for (files, group) in [
                (&tool.settings, FileGroup::Settings),
                (&tool.auth, FileGroup::Auth),
                (&tool.mcp, FileGroup::Mcp),
            ] {
                if !files.is_empty() {
                    rows.push(ToolRow::FileGroupHeader {
                        tool_key: key.clone(),
                        group: group.clone(),
                    });
                    if files.len() > 1 {
                        let gk = format!("{}:{}", key, group_key_suffix(&group));
                        if expanded.contains(&gk) {
                            for i in 0..files.len() {
                                rows.push(ToolRow::FileItem {
                                    tool_key: key.clone(),
                                    group: group.clone(),
                                    index: i,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    rows
}

// ---------------------------------------------------------------------------
// Popup state
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct LinkContext {
    tool_key: String,
    field: LinkField,
}

pub enum PopupState {
    Log(super::popup::ScrollablePopup),
    Info {
        popup: super::popup::ScrollablePopup,
        editor_path: Option<PathBuf>,
        link_context: Option<LinkContext>,
        agm_field: Option<AgmField>,
    },
    PathEditor {
        field: AgmField,
        input: super::text_input::TextInput,
    },
    ConfirmCreate {
        path: PathBuf,
    },
    ConfirmToggleFeature {
        feature: String,
        enabling: bool,
        tool_count: usize,
    },
}

// ---------------------------------------------------------------------------
// App state
// ---------------------------------------------------------------------------

pub struct ToolApp {
    config: Config,
    config_path: Option<PathBuf>,
    rows: Vec<ToolRow>,
    cursor: usize,
    scroll_offset: usize,
    expanded: HashSet<String>,
    /// Filesystem-derived status, recomputed in `rebuild_rows` so rendering does no I/O.
    status_cache: StatusCache,
    log: super::log::LogBuffer,
    status_message: super::style::StatusLine,
    popup: Option<PopupState>,
    help: Option<super::help::HelpPopup>,
    should_quit: bool,
    pending_editor_path: Option<PathBuf>,
}

impl ToolApp {
    pub(crate) fn new(config: Config, config_path: Option<PathBuf>) -> Self {
        let mut expanded = HashSet::new();
        expanded.insert("agm".to_string());
        let rows = build_rows(&config, &expanded);
        let status_cache = StatusCache::compute(&config);
        Self {
            config,
            config_path,
            rows,
            cursor: 0,
            scroll_offset: 0,
            status_cache,
            expanded,
            log: super::log::LogBuffer::new(500),
            status_message: super::style::StatusLine::new(),
            popup: None,
            help: None,
            should_quit: false,
            pending_editor_path: None,
        }
    }

    pub(crate) fn config(&self) -> &Config {
        &self.config
    }

    pub(crate) fn is_modal(&self) -> bool {
        self.help.is_some() || self.popup.is_some()
    }

    pub(crate) fn should_quit(&self) -> bool {
        self.should_quit
    }

    pub(crate) fn drain_pending_editor(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    ) {
        if let Some(path) = self.pending_editor_path.take() {
            self.open_in_editor(terminal, &[path]);
        }
    }

    fn rebuild_rows(&mut self) {
        self.status_cache = StatusCache::compute(&self.config);
        self.rows = build_rows(&self.config, &self.expanded);
        if self.cursor >= self.rows.len() {
            self.cursor = self.rows.len().saturating_sub(1);
        }
    }

    fn current_row(&self) -> Option<&ToolRow> {
        self.rows.get(self.cursor)
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status_message.set(msg);
    }

    pub(crate) fn clear_expired_status(&mut self) {
        self.status_message.clear_expired();
    }

    fn move_cursor(&mut self, delta: isize) {
        if self.rows.is_empty() {
            return;
        }
        let new = (self.cursor as isize + delta).clamp(0, self.rows.len() as isize - 1);
        self.cursor = new as usize;
    }

    pub(crate) fn ensure_visible(&mut self, area_height: u16) {
        super::style::ensure_visible(self.cursor, &mut self.scroll_offset, area_height);
    }

    fn toggle_expanded(&mut self, key: &str) {
        if self.expanded.contains(key) {
            self.expanded.remove(key);
        } else {
            self.expanded.insert(key.to_string());
        }
        self.rebuild_rows();
    }

    // ------------------------------------------------------------------
    // Key handling
    // ------------------------------------------------------------------

    fn expand_all(&mut self) {
        self.expanded.insert("agm".to_string());
        for key in self.config.tools.keys() {
            self.expanded.insert(key.clone());
            self.expanded.insert(format!("{}:status", key));
            let tool = &self.config.tools[key];
            if tool.settings.len() > 1 {
                self.expanded.insert(format!("{}:settings", key));
            }
            if tool.auth.len() > 1 {
                self.expanded.insert(format!("{}:auth", key));
            }
            if tool.mcp.len() > 1 {
                self.expanded.insert(format!("{}:mcp", key));
            }
        }
        self.rebuild_rows();
    }

    /// Space/Enter: show info or toggle a fold.
    fn primary_action(&mut self) {
        if let Some(row) = self.current_row().cloned() {
            match &row {
                ToolRow::AgmHeader => self.toggle_expanded("agm"),
                ToolRow::ToolHeader { key, .. } => self.toggle_expanded(key),
                ToolRow::StatusHeader { tool_key } => {
                    let sk = format!("{}:status", tool_key);
                    self.toggle_expanded(&sk);
                }
                ToolRow::AgmItem(ref cf) => {
                    self.show_agm_info(cf);
                }
                ToolRow::LinkItem { tool_key, field } => {
                    self.show_link_info(&tool_key.clone(), &field.clone());
                }
                ToolRow::FileGroupHeader { tool_key, group } => {
                    let files = self.get_group_files(tool_key, group);
                    if files.len() <= 1 {
                        self.show_file_info(&tool_key.clone(), &group.clone(), 0);
                    } else {
                        let gk = format!("{}:{}", tool_key, group_key_suffix(group));
                        self.toggle_expanded(&gk);
                    }
                }
                ToolRow::FileItem {
                    tool_key,
                    group,
                    index,
                } => {
                    self.show_file_info(&tool_key.clone(), &group.clone(), *index);
                }
            }
        }
    }

    /// `i`: info popup for the row under the cursor.
    fn info_action(&mut self) {
        if let Some(row) = self.current_row().cloned() {
            match &row {
                ToolRow::AgmItem(ref cf) => {
                    self.show_agm_info(cf);
                }
                ToolRow::LinkItem { tool_key, field } => {
                    self.show_link_info(&tool_key.clone(), &field.clone());
                }
                ToolRow::FileGroupHeader { tool_key, group } => {
                    self.show_file_info(&tool_key.clone(), &group.clone(), 0);
                }
                ToolRow::FileItem {
                    tool_key,
                    group,
                    index,
                } => {
                    self.show_file_info(&tool_key.clone(), &group.clone(), *index);
                }
                _ => {}
            }
        }
    }

    /// `l`: toggle a Feature or link for the row under the cursor.
    fn link_action(&mut self) {
        if let Some(row) = self.current_row().cloned() {
            match &row {
                ToolRow::AgmItem(
                    ref cf @ (AgmField::Prompt
                    | AgmField::Skills
                    | AgmField::Agents
                    | AgmField::Commands),
                ) => {
                    self.show_toggle_feature_confirm(cf);
                }
                ToolRow::StatusHeader { tool_key } => {
                    self.toggle_all_links(&tool_key.clone());
                }
                ToolRow::LinkItem { tool_key, field } => {
                    let feature = field.key();
                    if self.config.agm.is_disabled(feature) {
                        self.set_status(format!("{} is globally disabled", feature));
                    } else {
                        self.toggle_link(&tool_key.clone(), &field.clone());
                    }
                }
                _ => {}
            }
        }
    }

    pub(crate) fn handle_key(
        &mut self,
        code: KeyCode,
        terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
        area_height: u16,
    ) {
        // Help/About popup intercepts all keys when visible (Esc peels one
        // layer — closes the help, not the app).
        if let Some(ref mut help) = self.help {
            if help.handle_key(code) == super::popup::PopupAction::Close {
                self.help = None;
            }
            return;
        }

        if self.popup.is_some() {
            self.handle_popup_key(code, terminal);
            return;
        }

        // Top-level help shortcut.
        if let KeyCode::Char('?') = code {
            self.help = Some(super::help::HelpPopup::new(super::help::HelpSurface::Tool));
            return;
        }

        match code {
            // Navigation
            KeyCode::Up | KeyCode::Char('k') => self.move_cursor(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_cursor(1),
            KeyCode::PageUp => {
                let page = super::style::page_size(area_height) as isize;
                self.move_cursor(-page);
            }
            KeyCode::PageDown => {
                let page = super::style::page_size(area_height) as isize;
                self.move_cursor(page);
            }
            KeyCode::Home => self.move_cursor(-(self.rows.len() as isize)),
            KeyCode::End => self.move_cursor(self.rows.len() as isize),

            // Expand/collapse all
            KeyCode::Char('0') => {
                self.expanded.clear();
                self.rebuild_rows();
            }
            KeyCode::Char('9') => self.expand_all(),

            // Primary action: space/enter — info or toggle fold
            KeyCode::Char(' ') | KeyCode::Enter => self.primary_action(),

            // Info popup alias: i
            KeyCode::Char('i') => self.info_action(),

            // Link/toggle action: l
            KeyCode::Char('l') => self.link_action(),

            // Edit — open editor or path editor
            KeyCode::Char('e') => {
                if let Some(row) = self.current_row().cloned() {
                    match &row {
                        ToolRow::AgmItem(
                            ref cf @ (AgmField::Skills
                            | AgmField::Agents
                            | AgmField::Commands
                            | AgmField::Source),
                        ) => {
                            let current_value = match cf {
                                AgmField::Skills => self.config.agm.skills_source.clone(),
                                AgmField::Agents => self.config.agm.agents_source.clone(),
                                AgmField::Commands => self.config.agm.commands_source.clone(),
                                AgmField::Source => self.config.agm.source_dir.clone(),
                                _ => unreachable!(),
                            };
                            self.popup = Some(PopupState::PathEditor {
                                field: cf.clone(),
                                input: super::text_input::TextInput::with_text(current_value),
                            });
                        }
                        _ => self.handle_edit(&row, terminal),
                    }
                }
            }

            // Log popup
            KeyCode::Char('o') => {
                let lines = self.log.to_lines();
                let mut popup =
                    super::popup::ScrollablePopup::new("Log", lines).with_close_hint("o:close");
                popup.scroll_offset = popup.lines.len().saturating_sub(1);
                self.popup = Some(PopupState::Log(popup));
            }

            // Quit: only `q` quits. Esc peels one layer (clears the status
            // line) but does not exit, matching the Source Manager's Esc
            // semantics (principle 14: Esc = cancel/back, not quit).
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Esc if self.status_message.is_set() => {
                self.status_message.clear();
            }

            _ => {}
        }
    }

    fn handle_popup_key(
        &mut self,
        code: KeyCode,
        terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    ) {
        // Determine popup type first
        let is_log = matches!(&self.popup, Some(PopupState::Log(_)));
        let is_info = matches!(&self.popup, Some(PopupState::Info { .. }));
        let is_path = matches!(&self.popup, Some(PopupState::PathEditor { .. }));
        let is_confirm = matches!(&self.popup, Some(PopupState::ConfirmCreate { .. }));
        let is_confirm_toggle =
            matches!(&self.popup, Some(PopupState::ConfirmToggleFeature { .. }));

        if is_log {
            if let Some(PopupState::Log(ref mut popup)) = self.popup {
                match code {
                    KeyCode::Char('o') | KeyCode::Esc => self.popup = None,
                    _ => {
                        // Like every other scrollable popup, ⏎/␣ close it.
                        if popup.handle_key(code) == super::popup::PopupAction::Close {
                            self.popup = None;
                        }
                    }
                }
            }
        } else if is_info {
            self.handle_info_popup_key(code);
        } else if is_path {
            if let Some(PopupState::PathEditor {
                ref field,
                ref mut input,
            }) = self.popup
            {
                match code {
                    KeyCode::Enter => {
                        let field_clone = field.clone();
                        let value_clone = input.text().to_string();
                        self.popup = None;
                        self.save_agm_path(field_clone, value_clone);
                    }
                    KeyCode::Esc => self.popup = None,
                    other => {
                        input.handle_key(other, crossterm::event::KeyModifiers::NONE);
                    }
                }
            }
        } else if is_confirm {
            match code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                    if let Some(PopupState::ConfirmCreate { ref path }) = self.popup {
                        let path_clone = path.clone();
                        self.popup = None;
                        if let Some(parent) = path_clone.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        if let Err(e) = std::fs::write(&path_clone, "") {
                            self.set_status(format!("Failed to create file: {}", e));
                        } else {
                            self.open_in_editor(terminal, &[path_clone]);
                        }
                    }
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.popup = None;
                }
                _ => {}
            }
        } else if is_confirm_toggle {
            match code {
                KeyCode::Char('y') | KeyCode::Char('Y') => {
                    if let Some(PopupState::ConfirmToggleFeature {
                        feature, enabling, ..
                    }) = self.popup.take()
                    {
                        self.execute_toggle_feature(&feature, enabling);
                    }
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.popup = None;
                }
                _ => {}
            }
        }
    }

    fn handle_info_popup_key(&mut self, code: KeyCode) {
        // Let ScrollablePopup handle scrolling first
        if let Some(PopupState::Info { ref mut popup, .. }) = self.popup {
            match popup.handle_key(code) {
                super::popup::PopupAction::Close => {
                    self.popup = None;
                    return;
                }
                super::popup::PopupAction::Consumed => return,
                super::popup::PopupAction::Ignored => {} // fall through
            }
        }

        // Extract context for action keys
        let (editor_path, link_ctx, agm_ctx) = match &self.popup {
            Some(PopupState::Info {
                editor_path,
                link_context,
                agm_field,
                ..
            }) => (editor_path.clone(), link_context.clone(), agm_field.clone()),
            _ => return,
        };

        match code {
            KeyCode::Char('e') => {
                if let Some(path) = editor_path {
                    self.popup = None;
                    self.pending_editor_path = Some(path);
                }
            }
            KeyCode::Char('i') => {
                // Close info popup
                self.popup = None;
            }
            KeyCode::Char('l') => {
                if let Some(ctx) = link_ctx {
                    let feature = ctx.field.key();
                    if self.config.agm.is_disabled(feature) {
                        self.popup = None;
                        self.set_status(format!("{} is globally disabled", feature));
                    } else {
                        let tk = ctx.tool_key.clone();
                        let f = ctx.field.clone();
                        self.popup = None;
                        self.toggle_link(&tk, &f);
                        self.show_link_info(&tk, &f);
                    }
                } else if let Some(cf) = agm_ctx {
                    self.popup = None;
                    self.show_toggle_feature_confirm(&cf);
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------------
    // Link operations
    // ------------------------------------------------------------------

    fn get_link_paths(
        &self,
        tool_key: &str,
        field: &LinkField,
    ) -> Option<(PathBuf, PathBuf, bool, &'static str)> {
        let tool = self.config.tools.get(tool_key)?;
        if !tool.is_installed() {
            return None;
        }
        let label = field.key();
        let link = tool.resolved_link_path(label)?;
        let (target, is_dir) = field.target(&self.config);
        Some((link, target, is_dir, label))
    }

    /// Link or unlink one feature of one tool. Returns false when it did not fully work; the
    /// status line and the log then say why.
    fn toggle_link(&mut self, tool_key: &str, field: &LinkField) -> bool {
        use super::log::LogLevel;

        let tool = match self.config.tools.get(tool_key) {
            Some(t) => t,
            None => return false,
        };

        if !tool.is_installed() {
            self.set_status(format!("{} is not installed", tool_key));
            return false;
        }

        let (link_path, target, is_dir, label) = match self.get_link_paths(tool_key, field) {
            Some(v) => v,
            None => return false,
        };

        let status = linker::check_link(&link_path, &target, is_dir);
        // Without the central prompt a new link would dangle, so leave the tool as it is.
        if !is_dir && status != LinkStatus::Linked && !target.exists() {
            let msg = format!(
                "{} not linked: {} does not exist",
                label,
                contract_tilde(&target)
            );
            self.log
                .push(LogLevel::Error, format!("[{}] {}", tool_key, msg));
            self.set_status(format!("✗ {}", msg));
            return false;
        }
        match status {
            LinkStatus::Linked => {
                match linker::remove_link_quiet(&link_path, &target, label, is_dir) {
                    Ok((true, msg)) => {
                        self.log
                            .push(LogLevel::Success, format!("[{}] {}", tool_key, msg));
                        let copied = self.recover_after_unlink(tool_key, field, &link_path);
                        self.set_status(if copied {
                            format!("✓ {} {} unlinked", tool_key, label)
                        } else {
                            format!(
                                "✗ {} {} unlinked, but copying it back failed",
                                tool_key, label
                            )
                        });
                        copied
                    }
                    Ok((false, msg)) => {
                        self.set_status(msg);
                        false
                    }
                    Err(e) => {
                        self.log.push(
                            LogLevel::Error,
                            format!("[{}] Unlink {} failed: {}", tool_key, label, e),
                        );
                        self.set_status(format!("✗ {}", e));
                        false
                    }
                }
            }
            LinkStatus::Missing | LinkStatus::Broken => {
                match linker::create_link_quiet(&link_path, &target, label, is_dir) {
                    Ok((true, msg)) => {
                        self.log
                            .push(LogLevel::Success, format!("[{}] {}", tool_key, msg));
                        self.set_status(format!("✓ {} {} linked", tool_key, label));
                        true
                    }
                    Ok((false, msg)) => {
                        self.set_status(msg);
                        false
                    }
                    Err(e) => {
                        self.log.push(
                            LogLevel::Error,
                            format!("[{}] Link {} failed: {}", tool_key, label, e),
                        );
                        self.set_status(format!("✗ {}", e));
                        false
                    }
                }
            }
            LinkStatus::Wrong(_) => {
                if let Err(e) = crate::platform::remove_link(&link_path) {
                    self.log.push(
                        LogLevel::Error,
                        format!("[{}] Failed to remove wrong link: {}", tool_key, e),
                    );
                    self.set_status(format!("✗ Failed to remove wrong link: {}", e));
                    return false;
                }
                match linker::create_link_quiet(&link_path, &target, label, is_dir) {
                    Ok((true, msg)) => {
                        self.log.push(
                            LogLevel::Success,
                            format!("[{}] Repaired: {}", tool_key, msg),
                        );
                        self.set_status(format!("✓ {} {} repaired", tool_key, label));
                        true
                    }
                    Ok((false, msg)) => {
                        self.set_status(msg);
                        false
                    }
                    Err(e) => {
                        self.log.push(
                            LogLevel::Error,
                            format!("[{}] Repair failed: {}", tool_key, e),
                        );
                        self.set_status(format!("✗ {}", e));
                        false
                    }
                }
            }
            LinkStatus::Blocked => {
                self.handle_blocked_link(tool_key, &link_path, &target, is_dir, label)
            }
        }
    }

    fn handle_blocked_link(
        &mut self,
        tool_key: &str,
        link_path: &std::path::Path,
        target: &std::path::Path,
        is_dir: bool,
        label: &str,
    ) -> bool {
        use super::log::LogLevel;

        if is_dir {
            let source_dir = expand_tilde(&self.config.agm.source_dir);
            let prompt_fn = self
                .config
                .tools
                .get(tool_key)
                .map(|t| t.prompt_filename.clone())
                .unwrap_or_default();
            let result = skills::migrate_feature_dir(
                label,
                link_path,
                &source_dir,
                target,
                tool_key,
                &prompt_fn,
            );

            match result {
                Ok((count, msgs)) => {
                    for m in &msgs {
                        self.log
                            .push(LogLevel::Info, format!("[{}] {}", tool_key, m.trim()));
                    }
                    match linker::create_link_quiet(link_path, target, label, true) {
                        Ok((true, msg)) => {
                            self.log.push(
                                LogLevel::Success,
                                format!("[{}] Migrated {} items, {}", tool_key, count, msg),
                            );
                            self.set_status(format!(
                                "✓ {} {} migrated and linked",
                                tool_key, label
                            ));
                            true
                        }
                        Ok((false, msg)) => {
                            self.set_status(msg);
                            false
                        }
                        Err(e) => {
                            self.log.push(
                                LogLevel::Error,
                                format!(
                                    "[{}] Migration succeeded but link failed: {}",
                                    tool_key, e
                                ),
                            );
                            self.set_status(format!("✗ Link failed after migration: {}", e));
                            false
                        }
                    }
                }
                Err(e) => {
                    self.log.push(
                        LogLevel::Error,
                        format!("[{}] Migration failed: {:#}", tool_key, e),
                    );
                    self.set_status(format!("✗ Migration failed: {:#}", e));
                    false
                }
            }
        } else {
            let backup = linker::backup_path(link_path);
            match std::fs::rename(link_path, &backup) {
                Ok(()) => {
                    self.log.push(
                        LogLevel::Info,
                        format!(
                            "[{}] Backed up {} to {}",
                            tool_key,
                            label,
                            contract_tilde(&backup)
                        ),
                    );
                    match linker::create_link_quiet(link_path, target, label, false) {
                        Ok((true, msg)) => {
                            self.log
                                .push(LogLevel::Success, format!("[{}] {}", tool_key, msg));
                            self.set_status(format!(
                                "✓ {} {} backed up and linked",
                                tool_key, label
                            ));
                            true
                        }
                        Ok((false, msg)) => {
                            self.set_status(msg);
                            false
                        }
                        Err(e) => {
                            let msg = match std::fs::rename(&backup, link_path) {
                                Ok(()) => {
                                    format!("[{}] Link failed, restored backup: {}", tool_key, e)
                                }
                                Err(re) => format!(
                                    "[{}] Link failed ({}); backup NOT restored ({}), it is at {}",
                                    tool_key,
                                    e,
                                    re,
                                    contract_tilde(&backup)
                                ),
                            };
                            self.log.push(LogLevel::Error, msg);
                            self.set_status(format!("✗ Link failed: {}", e));
                            false
                        }
                    }
                }
                Err(e) => {
                    self.log.push(
                        LogLevel::Error,
                        format!("[{}] Backup failed: {}", tool_key, e),
                    );
                    self.set_status(format!("✗ Backup failed: {}", e));
                    false
                }
            }
        }
    }

    /// After unlinking, leave the tool with real copies of what AGM was providing
    /// (the same semantics as `agm tool unlink`), so it keeps working without AGM.
    /// Returns false when that failed.
    fn recover_after_unlink(
        &mut self,
        tool_key: &str,
        field: &LinkField,
        link_path: &std::path::Path,
    ) -> bool {
        use super::log::LogLevel;
        let Some((_, target, is_dir, label)) = self.get_link_paths(tool_key, field) else {
            return false;
        };
        match linker::detach_copy(&target, link_path, is_dir) {
            Ok(true) => self.log.push(
                LogLevel::Info,
                format!("[{}] Copied {} back into the tool", tool_key, label),
            ),
            Ok(false) => {}
            Err(e) => {
                self.log.push(
                    LogLevel::Error,
                    format!("[{}] Copying {} back failed: {:#}", tool_key, label, e),
                );
                return false;
            }
        }
        true
    }

    fn toggle_all_links(&mut self, tool_key: &str) {
        let tool = match self.config.tools.get(tool_key) {
            Some(t) => t,
            None => return,
        };
        if !tool.is_installed() {
            self.set_status(format!("{} is not installed", tool_key));
            return;
        }

        // Check current state of enabled links
        let all_fields = [
            LinkField::Prompt,
            LinkField::Skills,
            LinkField::Agents,
            LinkField::Commands,
        ];
        let fields: Vec<&LinkField> = all_fields
            .iter()
            .filter(|f| {
                let name = f.key();
                !self.config.agm.is_disabled(name)
            })
            .collect();

        if fields.is_empty() {
            self.set_status("All features are disabled".to_string());
            return;
        }

        let mut linked_count = 0;
        for f in &fields {
            if let Some((link_path, target, is_dir, _)) = self.get_link_paths(tool_key, f) {
                if matches!(
                    linker::check_link(&link_path, &target, is_dir),
                    LinkStatus::Linked
                ) {
                    linked_count += 1;
                }
            }
        }

        let tk = tool_key.to_string();
        let (mut ok, mut failed) = (0, 0);
        if linked_count == fields.len() {
            // All enabled features linked → unlink all
            for f in &fields {
                if let Some((link_path, target, is_dir, _)) = self.get_link_paths(&tk, f) {
                    if matches!(
                        linker::check_link(&link_path, &target, is_dir),
                        LinkStatus::Linked
                    ) {
                        if self.toggle_link(&tk, f) {
                            ok += 1;
                        } else {
                            failed += 1;
                        }
                    }
                }
            }
        } else {
            // Partially or none linked → link all enabled
            for f in &fields {
                if let Some((link_path, target, is_dir, _)) = self.get_link_paths(&tk, f) {
                    if !matches!(
                        linker::check_link(&link_path, &target, is_dir),
                        LinkStatus::Linked
                    ) {
                        if self.toggle_link(&tk, f) {
                            ok += 1;
                        } else {
                            failed += 1;
                        }
                    }
                }
            }
        }
        // Each toggle overwrites the status line, so a failure would otherwise go unseen.
        if failed > 0 {
            self.set_status(format!(
                "⚠ {}: {} ok, {} failed (see the log)",
                tk, ok, failed
            ));
        }
    }

    fn show_toggle_feature_confirm(&mut self, field: &AgmField) {
        let feature = match field {
            AgmField::Prompt => "prompt",
            AgmField::Skills => "skills",
            AgmField::Agents => "agents",
            AgmField::Commands => "commands",
            _ => return,
        };

        let enabling = self.config.agm.is_disabled(feature);
        let tool_count = self
            .config
            .tools
            .values()
            .filter(|t| t.is_installed())
            .count();

        self.popup = Some(PopupState::ConfirmToggleFeature {
            feature: feature.to_string(),
            enabling,
            tool_count,
        });
    }

    /// Apply one change to config.toml. Re-reads the file first, so edits made
    /// outside AGM survive; on any error neither the file nor `self.config` changes.
    fn update_config(&mut self, change: impl FnOnce(&mut AgmConfig)) -> anyhow::Result<()> {
        let path = self.config_path.clone().unwrap_or_else(Config::config_path);
        let mut config = Config::load_from(Some(path.clone()))?;
        change(&mut config.agm);
        config.save_to(&path)?;
        self.config = config;
        Ok(())
    }

    fn execute_toggle_feature(&mut self, feature: &str, enabling: bool) {
        use super::log::LogLevel;

        if !AgmConfig::TOGGLEABLE_FEATURES.contains(&feature) {
            return;
        }

        let Some(link_field) = LinkField::from_key(feature) else {
            return;
        };

        // Save first: when that fails, no link is touched.
        let saved = self.update_config(|agm| {
            agm.disabled.retain(|d| d != feature);
            if !enabling {
                agm.disabled.push(feature.to_string());
            }
        });
        if let Err(e) = saved {
            self.log
                .push(LogLevel::Error, format!("Failed to save config: {:#}", e));
            self.set_status(format!("✗ Save failed: {}", e));
            return;
        }

        let tool_keys: Vec<String> = self
            .config
            .tools
            .iter()
            .filter(|(_, tc)| tc.is_installed())
            .map(|(k, _)| k.clone())
            .collect();

        let mut success_count = 0;
        let mut fail_count = 0;

        // Bring every installed tool to the wanted state
        for key in &tool_keys {
            if let Some((link_path, target, is_dir, _)) = self.get_link_paths(key, &link_field) {
                let status = linker::check_link(&link_path, &target, is_dir);
                if (status == LinkStatus::Linked) == enabling || self.toggle_link(key, &link_field)
                {
                    success_count += 1;
                } else {
                    fail_count += 1;
                }
            }
        }

        let action = if enabling { "Enabled" } else { "Disabled" };
        if fail_count == 0 {
            self.set_status(format!(
                "✓ {} {} for {} tool(s)",
                action, feature, success_count
            ));
        } else {
            self.set_status(format!(
                "⚠ {} {}: {} ok, {} failed",
                action, feature, success_count, fail_count
            ));
        }

        self.rebuild_rows();
    }

    // ------------------------------------------------------------------
    // Info popups
    // ------------------------------------------------------------------

    fn show_agm_info(&mut self, field: &AgmField) {
        let (title, path, is_dir, is_feature) = match field {
            AgmField::Prompt => {
                let p = expand_tilde(&self.config.agm.prompt_source);
                ("Prompt".to_string(), p, false, true)
            }
            AgmField::Skills => {
                let p = expand_tilde(&self.config.agm.skills_source);
                ("Skills".to_string(), p, true, true)
            }
            AgmField::Agents => {
                let p = expand_tilde(&self.config.agm.agents_source);
                ("Agents".to_string(), p, true, true)
            }
            AgmField::Commands => {
                let p = expand_tilde(&self.config.agm.commands_source);
                ("Commands".to_string(), p, true, true)
            }
            AgmField::Source => {
                let p = expand_tilde(&self.config.agm.source_dir);
                ("Source".to_string(), p, true, false)
            }
        };

        let mut content_lines = vec![Line::from(vec![
            Span::styled("Path: ", Style::default().fg(Color::DarkGray)),
            Span::raw(contract_tilde(&path)),
        ])];

        // Show disabled status for features
        if is_feature {
            let feature_name = field.feature_key();
            if !feature_name.is_empty() {
                let disabled = self.config.agm.is_disabled(feature_name);
                content_lines.push(Line::from(vec![
                    Span::styled("Status: ", Style::default().fg(Color::DarkGray)),
                    if disabled {
                        Span::styled("Disabled", Style::default().fg(Color::Yellow))
                    } else {
                        Span::styled("Enabled", Style::default().fg(Color::Green))
                    },
                ]));
            }
        }
        content_lines.push(Line::from(""));

        if is_dir {
            if path.exists() && path.is_dir() {
                let mut entries = Vec::new();
                if let Ok(rd) = std::fs::read_dir(&path) {
                    for entry in rd.flatten() {
                        entries.push(entry.file_name().to_string_lossy().to_string());
                    }
                }
                entries.sort();
                content_lines.push(Line::from(Span::styled(
                    format!("Contents: {} item(s)", entries.len()),
                    Style::default().fg(Color::DarkGray),
                )));
                for e in &entries {
                    content_lines.push(Line::from(format!("  {}", e)));
                }
            } else {
                content_lines.push(Line::from(Span::styled(
                    "Directory not found",
                    Style::default().fg(Color::Yellow),
                )));
            }
        } else if path.exists() {
            match std::fs::read_to_string(&path) {
                Ok(content) => {
                    for line in content.lines().take(super::popup::MAX_CONTENT_LINES) {
                        content_lines.push(Line::from(line.to_string()));
                    }
                }
                Err(e) => {
                    content_lines.push(Line::from(Span::styled(
                        format!("Error reading file: {}", e),
                        Style::default().fg(Color::Red),
                    )));
                }
            }
        } else {
            content_lines.push(Line::from(Span::styled(
                "File not found",
                Style::default().fg(Color::Yellow),
            )));
        }

        let editor_path = if !is_dir && path.exists() {
            Some(path)
        } else {
            None
        };

        let mut hints = Vec::new();
        hints.push("i/Esc:close");
        if editor_path.is_some() {
            hints.push("e:edit");
        }
        if is_feature {
            hints.push("l:toggle");
        }
        let hint = hints.join("  ");

        let cf_for_popup = if is_feature {
            Some(field.clone())
        } else {
            None
        };

        self.popup = Some(PopupState::Info {
            popup: super::popup::ScrollablePopup::new(&title, content_lines).with_close_hint(&hint),
            editor_path,
            link_context: None,
            agm_field: cf_for_popup,
        });
    }

    fn show_link_info(&mut self, tool_key: &str, field: &LinkField) {
        let tool = match self.config.tools.get(tool_key) {
            Some(t) => t,
            None => return,
        };
        let _config_dir = expand_tilde(&tool.config_dir);
        let (link_path, target, is_dir, label) = match self.get_link_paths(tool_key, field) {
            Some(v) => v,
            None => return,
        };

        let status = linker::check_link(&link_path, &target, is_dir);
        let status_text = match &status {
            LinkStatus::Linked => "✓ Linked",
            LinkStatus::Missing => "✗ Not linked",
            LinkStatus::Broken => "✗ Broken link",
            LinkStatus::Wrong(_) => "✗ Wrong target",
            LinkStatus::Blocked => "✗ Not linked",
        };
        let status_color = match &status {
            LinkStatus::Linked => Color::Green,
            LinkStatus::Missing | LinkStatus::Blocked => Color::Yellow,
            _ => Color::Red,
        };

        let mut lines = vec![
            Line::from(vec![
                Span::styled("Field:  ", Style::default().fg(Color::DarkGray)),
                Span::raw(label),
            ]),
            Line::from(vec![
                Span::styled("Status: ", Style::default().fg(Color::DarkGray)),
                Span::styled(status_text.to_string(), Style::default().fg(status_color)),
            ]),
            Line::from(vec![
                Span::styled("Link:   ", Style::default().fg(Color::DarkGray)),
                Span::raw(contract_tilde(&link_path)),
            ]),
            Line::from(vec![
                Span::styled("Target: ", Style::default().fg(Color::DarkGray)),
                Span::raw(contract_tilde(&target)),
            ]),
            Line::from(""),
        ];

        if is_dir {
            // Directory: show stats
            let dir_path = if matches!(status, LinkStatus::Linked) {
                &target
            } else {
                &link_path
            };
            if dir_path.exists() {
                let mut entries = Vec::new();
                if let Ok(rd) = std::fs::read_dir(dir_path) {
                    for entry in rd.flatten() {
                        entries.push(entry.file_name().to_string_lossy().to_string());
                    }
                }
                entries.sort();
                lines.push(Line::from(Span::styled(
                    format!("Contents: {} item(s)", entries.len()),
                    Style::default().fg(Color::DarkGray),
                )));
                for e in &entries {
                    lines.push(Line::from(format!("  {}", e)));
                }
            } else {
                lines.push(Line::from(Span::styled(
                    "Directory not found",
                    Style::default().fg(Color::Yellow),
                )));
            }
        } else {
            // File: show content
            let file_path = if matches!(status, LinkStatus::Linked) {
                &target
            } else {
                &link_path
            };
            if file_path.exists() {
                match std::fs::read_to_string(file_path) {
                    Ok(content) => {
                        lines.push(Line::from(Span::styled(
                            "Content:",
                            Style::default().fg(Color::DarkGray),
                        )));
                        for line in content.lines().take(super::popup::MAX_CONTENT_LINES) {
                            lines.push(Line::from(line.to_string()));
                        }
                    }
                    Err(e) => {
                        lines.push(Line::from(Span::styled(
                            format!("Error reading: {}", e),
                            Style::default().fg(Color::Red),
                        )));
                    }
                }
            } else {
                lines.push(Line::from(Span::styled(
                    "File not found",
                    Style::default().fg(Color::Yellow),
                )));
            }
        }

        let title = format!("{} — {}", tool_key, label);
        self.popup = Some(PopupState::Info {
            popup: super::popup::ScrollablePopup::new(&title, lines)
                .with_close_hint("i/Esc:close  l:toggle link"),
            editor_path: None,
            link_context: Some(LinkContext {
                tool_key: tool_key.to_string(),
                field: field.clone(),
            }),
            agm_field: None,
        });
    }

    fn show_file_info(&mut self, tool_key: &str, group: &FileGroup, index: usize) {
        let files = self.get_group_files(tool_key, group);
        let path = match files.get(index) {
            Some(p) => p.clone(),
            None => return,
        };

        let mut lines = vec![
            Line::from(vec![
                Span::styled("Path: ", Style::default().fg(Color::DarkGray)),
                Span::raw(contract_tilde(&path)),
            ]),
            Line::from(""),
        ];

        if path.exists() {
            match std::fs::read_to_string(&path) {
                Ok(content) => {
                    for line in content.lines().take(super::popup::MAX_CONTENT_LINES) {
                        lines.push(Line::from(line.to_string()));
                    }
                }
                Err(e) => {
                    lines.push(Line::from(Span::styled(
                        format!("Error reading: {}", e),
                        Style::default().fg(Color::Red),
                    )));
                }
            }
        } else {
            lines.push(Line::from(Span::styled(
                "File not found",
                Style::default().fg(Color::Yellow),
            )));
        }

        let title = format!("{} — {}", tool_key, group_label(group));
        let editor_path = if path.exists() { Some(path) } else { None };
        let hint = if editor_path.is_some() {
            "i/Esc:close  e:edit"
        } else {
            "i/Esc:close"
        };
        self.popup = Some(PopupState::Info {
            popup: super::popup::ScrollablePopup::new(&title, lines).with_close_hint(hint),
            editor_path,
            link_context: None,
            agm_field: None,
        });
    }

    fn get_group_files(&self, tool_key: &str, group: &FileGroup) -> Vec<PathBuf> {
        let tool = match self.config.tools.get(tool_key) {
            Some(t) => t,
            None => return vec![],
        };
        let file_list: &[String] = match group {
            FileGroup::Settings => &tool.settings,
            FileGroup::Auth => &tool.auth,
            FileGroup::Mcp => &tool.mcp,
        };
        file_list.iter().map(|f| tool.resolve_path(f)).collect()
    }

    // ------------------------------------------------------------------
    // Edit
    // ------------------------------------------------------------------

    fn open_in_editor(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
        paths: &[PathBuf],
    ) {
        let _ = disable_raw_mode();
        let _ = stdout().execute(LeaveAlternateScreen);
        let ed = editor::get_editor(&self.config);
        let refs: Vec<&std::path::Path> = paths.iter().map(|p| p.as_path()).collect();
        if let Err(e) = editor::open_files(&ed, &refs) {
            self.log.push(
                super::log::LogLevel::Error,
                format!("Editor '{}' failed: {}", ed, e),
            );
            self.set_status(format!("✗ Editor failed: {}", e));
        }
        let _ = stdout().execute(EnterAlternateScreen);
        let _ = enable_raw_mode();
        let _ = terminal.clear();
    }

    fn handle_edit(
        &mut self,
        row: &ToolRow,
        terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    ) {
        match row {
            ToolRow::ToolHeader { key, .. } => {
                use super::log::LogLevel;
                let config_path = self
                    .config_path
                    .clone()
                    .unwrap_or_else(|| expand_tilde("~/.config/agm/config.toml"));
                let config_text = match std::fs::read_to_string(&config_path) {
                    Ok(t) => t,
                    Err(e) => {
                        self.set_status(format!("✗ Failed to read config: {}", e));
                        return;
                    }
                };
                let (section_lines, _, _) = match extract_tool_section(&config_text, key) {
                    Some(v) => v,
                    None => {
                        self.set_status(format!("✗ Section [tools.{}] not found", key));
                        return;
                    }
                };
                let section_text = section_lines.join("\n") + "\n";

                let tmp_path =
                    std::env::temp_dir().join(format!("agm-{}-{}.toml", key, std::process::id()));
                if let Err(e) = std::fs::write(&tmp_path, &section_text) {
                    self.set_status(format!("✗ Failed to write temp file: {}", e));
                    return;
                }

                self.open_in_editor(terminal, std::slice::from_ref(&tmp_path));

                let new_section = match std::fs::read_to_string(&tmp_path) {
                    Ok(t) => t,
                    Err(e) => {
                        self.set_status(format!("✗ Failed to read temp file: {}", e));
                        return;
                    }
                };
                let _ = std::fs::remove_file(&tmp_path);

                // Validate TOML syntax
                if new_section.parse::<toml::Value>().is_err() {
                    self.log.push(
                        LogLevel::Error,
                        format!("[{}] Invalid TOML syntax, changes discarded", key),
                    );
                    self.set_status("✗ Invalid TOML, changes discarded");
                    return;
                }

                // Re-read config (editor may have been slow, file may have changed)
                let config_text = match std::fs::read_to_string(&config_path) {
                    Ok(t) => t,
                    Err(e) => {
                        self.set_status(format!("✗ Failed to re-read config: {}", e));
                        return;
                    }
                };

                let new_config_text =
                    match replace_tool_section(&config_text, key, new_section.trim_end()) {
                        Some(t) => t,
                        None => {
                            self.set_status(format!(
                                "✗ Section [tools.{}] not found for replacement",
                                key
                            ));
                            return;
                        }
                    };

                // Validate the whole result against the schema, not just TOML syntax.
                if let Err(e) = toml::from_str::<Config>(&new_config_text) {
                    self.log.push(
                        LogLevel::Error,
                        format!("[{}] Invalid config, changes discarded: {}", key, e),
                    );
                    self.set_status("✗ Invalid config, changes discarded");
                    return;
                }

                if let Err(e) = Config::write_text(&config_path, &new_config_text) {
                    self.set_status(format!("✗ Failed to write config: {}", e));
                    return;
                }

                // Reload config
                if let Ok(new_config) = Config::load_from(self.config_path.clone()) {
                    self.config = new_config;
                    self.rebuild_rows();
                    self.log
                        .push(LogLevel::Success, format!("[{}] Config updated", key));
                    self.set_status(format!("✓ {} config updated", key));
                } else {
                    self.log.push(
                        LogLevel::Error,
                        format!("[{}] Config reload failed after edit", key),
                    );
                    self.set_status("✗ Config reload failed");
                }
            }
            ToolRow::AgmItem(AgmField::Prompt) => {
                let path = expand_tilde(&self.config.agm.prompt_source);
                if path.exists() {
                    self.open_in_editor(terminal, &[path]);
                } else {
                    self.set_status(format!("File not found: {}", contract_tilde(&path)));
                }
            }
            ToolRow::FileGroupHeader { tool_key, group } => {
                let files = self.get_group_files(tool_key, group);
                if let Some(path) = files.first() {
                    if path.exists() {
                        self.open_in_editor(terminal, std::slice::from_ref(path));
                    } else {
                        self.set_status(format!("File not found: {}", contract_tilde(path)));
                    }
                }
            }
            ToolRow::FileItem {
                tool_key,
                group,
                index,
            } => {
                let files = self.get_group_files(tool_key, group);
                if let Some(path) = files.get(*index) {
                    if path.exists() {
                        self.open_in_editor(terminal, std::slice::from_ref(path));
                    } else {
                        self.set_status(format!("File not found: {}", contract_tilde(path)));
                    }
                }
            }
            ToolRow::LinkItem {
                tool_key,
                field: LinkField::Prompt,
            } => {
                if let Some((link_path, target, _, _)) =
                    self.get_link_paths(tool_key, &LinkField::Prompt)
                {
                    let status = linker::check_link(&link_path, &target, false);
                    let path = match status {
                        LinkStatus::Linked => target,
                        _ => link_path,
                    };
                    if path.exists() {
                        self.open_in_editor(terminal, &[path]);
                    } else {
                        self.popup = Some(PopupState::ConfirmCreate { path });
                    }
                }
            }
            _ => {}
        }
    }

    fn save_agm_path(&mut self, field: AgmField, value: String) {
        use super::log::LogLevel;
        let contracted = contract_tilde(&expand_tilde(&value));
        if field == AgmField::Prompt {
            return;
        }
        let save_result = self.update_config(|agm| match field {
            AgmField::Skills => agm.skills_source = contracted.clone(),
            AgmField::Agents => agm.agents_source = contracted.clone(),
            AgmField::Commands => agm.commands_source = contracted.clone(),
            AgmField::Source => agm.source_dir = contracted.clone(),
            AgmField::Prompt => {}
        });
        match save_result {
            Ok(()) => {
                let expanded_path = expand_tilde(&contracted);
                if expanded_path.exists() {
                    self.log
                        .push(LogLevel::Success, format!("Updated path: {}", contracted));
                    self.set_status(format!("✓ Path updated: {}", contracted));
                } else {
                    self.log.push(
                        LogLevel::Warning,
                        format!("Updated path (not found): {}", contracted),
                    );
                    self.set_status(format!("⚠ Path updated but does not exist: {}", contracted));
                }
            }
            Err(e) => {
                self.log
                    .push(LogLevel::Error, format!("Failed to save config: {}", e));
                self.set_status(format!("✗ Save failed: {}", e));
            }
        }
        self.rebuild_rows();
    }
}

// ---------------------------------------------------------------------------
// Rendering helpers
// ---------------------------------------------------------------------------

fn resolve_display(tool: &crate::config::ToolConfig, path: &str) -> String {
    contract_tilde(&tool.resolve_path(path))
}

fn link_status_spans(status: &LinkStatus, link_path: &std::path::Path) -> Vec<Span<'static>> {
    match status {
        LinkStatus::Linked => vec![
            Span::styled("✓ linked", Style::default().fg(Color::Green)),
            Span::raw(format!(" → {}", contract_tilde(link_path))),
        ],
        LinkStatus::Missing => vec![
            Span::styled("✗ not linked", Style::default().fg(Color::Yellow)),
            Span::raw(format!(" → {}", contract_tilde(link_path))),
        ],
        LinkStatus::Broken => vec![
            Span::styled("✗ broken", Style::default().fg(Color::Red)),
            Span::raw(format!(" → {}", contract_tilde(link_path))),
        ],
        LinkStatus::Wrong(actual) => vec![
            Span::styled("✗ wrong target", Style::default().fg(Color::Red)),
            Span::raw(format!(" → {}", actual)),
        ],
        LinkStatus::Blocked => vec![
            Span::styled("✗ not linked", Style::default().fg(Color::Yellow)),
            Span::raw(format!(" → {}", contract_tilde(link_path))),
        ],
    }
}

/// Link/tool statuses gathered from the filesystem once per `rebuild_rows`.
#[derive(Default)]
struct StatusCache {
    link: std::collections::HashMap<(String, &'static str), LinkStatus>,
    tool: std::collections::HashMap<String, (u8, &'static str, Color)>,
}

impl StatusCache {
    fn compute(config: &Config) -> Self {
        let mut cache = Self::default();
        for (key, tool) in &config.tools {
            cache
                .tool
                .insert(key.clone(), compute_tool_status(config, key));
            for (label, src, is_dir) in [
                ("prompt", &config.agm.prompt_source, false),
                ("skills", &config.agm.skills_source, true),
                ("agents", &config.agm.agents_source, true),
                ("commands", &config.agm.commands_source, true),
            ] {
                if let Some(link_path) = tool.resolved_link_path(label) {
                    let status = linker::check_link(&link_path, &expand_tilde(src), is_dir);
                    cache.link.insert((key.clone(), label), status);
                }
            }
        }
        cache
    }
}

fn compute_tool_status(config: &Config, tool_key: &str) -> (u8, &'static str, Color) {
    let tool = match config.tools.get(tool_key) {
        Some(t) => t,
        None => return (0, "Not linked", Color::DarkGray),
    };
    if !tool.is_installed() {
        return (0, "Not installed", Color::DarkGray);
    }

    let all_fields = [
        ("prompt", &config.agm.prompt_source, false),
        ("skills", &config.agm.skills_source, true),
        ("agents", &config.agm.agents_source, true),
        ("commands", &config.agm.commands_source, true),
    ];

    let enabled_links: Vec<_> = all_fields
        .into_iter()
        .filter(|(name, _, _)| tool.is_field_configured(name) && !config.agm.is_disabled(name))
        .collect();

    let total = enabled_links.len();
    if total == 0 {
        return (0, "All disabled", Color::DarkGray);
    }

    let mut linked = 0usize;
    for (name, target_src, is_dir) in &enabled_links {
        if let Some(link_path) = tool.resolved_link_path(name) {
            let target = expand_tilde(target_src);
            if matches!(
                linker::check_link(&link_path, &target, *is_dir),
                LinkStatus::Linked
            ) {
                linked += 1;
            }
        }
    }
    match (linked, total) {
        (l, t) if l == t => (l as u8, "All linked", Color::Green),
        (0, _) => (0, "Not linked", Color::DarkGray),
        _ => (linked as u8, "Partially linked", Color::Yellow),
    }
}

use super::style::{hint_key, hint_text};

fn build_tool_hints(row: Option<&ToolRow>, config: &Config) -> Line<'static> {
    let mut spans = Vec::new();
    match row {
        Some(ToolRow::AgmHeader) => {
            spans.extend([hint_key("␣/⏎"), hint_text(" toggle  ")]);
            spans.extend([hint_key("o"), hint_text(" log  ")]);
            spans.extend([
                hint_key("?"),
                hint_text(" help  "),
                hint_key("q"),
                hint_text(" quit"),
            ]);
        }
        Some(ToolRow::ToolHeader { .. }) => {
            spans.extend([hint_key("␣/⏎"), hint_text(" toggle  ")]);
            spans.extend([hint_key("e"), hint_text(" edit  ")]);
            spans.extend([hint_key("o"), hint_text(" log  ")]);
            spans.extend([
                hint_key("?"),
                hint_text(" help  "),
                hint_key("q"),
                hint_text(" quit"),
            ]);
        }
        Some(ToolRow::AgmItem(AgmField::Source)) => {
            spans.extend([hint_key("␣/⏎/i"), hint_text(" info  ")]);
            spans.extend([hint_key("e"), hint_text(" edit path  ")]);
            spans.extend([hint_key("o"), hint_text(" log  ")]);
            spans.extend([
                hint_key("?"),
                hint_text(" help  "),
                hint_key("q"),
                hint_text(" quit"),
            ]);
        }
        Some(ToolRow::AgmItem(AgmField::Prompt)) => {
            spans.extend([hint_key("␣/⏎/i"), hint_text(" info  ")]);
            spans.extend([hint_key("e"), hint_text(" edit  ")]);
            spans.extend([hint_key("l"), hint_text(" toggle  ")]);
            spans.extend([hint_key("o"), hint_text(" log  ")]);
            spans.extend([
                hint_key("?"),
                hint_text(" help  "),
                hint_key("q"),
                hint_text(" quit"),
            ]);
        }
        Some(ToolRow::AgmItem(_)) => {
            // Skills, Agents, Commands
            spans.extend([hint_key("␣/⏎/i"), hint_text(" info  ")]);
            spans.extend([hint_key("e"), hint_text(" edit path  ")]);
            spans.extend([hint_key("l"), hint_text(" toggle  ")]);
            spans.extend([hint_key("o"), hint_text(" log  ")]);
            spans.extend([
                hint_key("?"),
                hint_text(" help  "),
                hint_key("q"),
                hint_text(" quit"),
            ]);
        }
        Some(ToolRow::StatusHeader { .. }) => {
            spans.extend([hint_key("␣/⏎"), hint_text(" toggle  ")]);
            spans.extend([hint_key("l"), hint_text(" link all  ")]);
            spans.extend([hint_key("o"), hint_text(" log  ")]);
            spans.extend([
                hint_key("?"),
                hint_text(" help  "),
                hint_key("q"),
                hint_text(" quit"),
            ]);
        }
        Some(ToolRow::LinkItem {
            field: LinkField::Prompt,
            ..
        }) => {
            spans.extend([hint_key("␣/⏎/i"), hint_text(" info  ")]);
            spans.extend([hint_key("e"), hint_text(" edit  ")]);
            spans.extend([hint_key("l"), hint_text(" link  ")]);
            spans.extend([hint_key("o"), hint_text(" log  ")]);
            spans.extend([
                hint_key("?"),
                hint_text(" help  "),
                hint_key("q"),
                hint_text(" quit"),
            ]);
        }
        Some(ToolRow::LinkItem { .. }) => {
            spans.extend([hint_key("␣/⏎/i"), hint_text(" info  ")]);
            spans.extend([hint_key("l"), hint_text(" link  ")]);
            spans.extend([hint_key("o"), hint_text(" log  ")]);
            spans.extend([
                hint_key("?"),
                hint_text(" help  "),
                hint_key("q"),
                hint_text(" quit"),
            ]);
        }
        Some(ToolRow::FileGroupHeader { tool_key, group }) => {
            let files: &[String] = match config.tools.get(tool_key) {
                Some(t) => match group {
                    FileGroup::Settings => &t.settings,
                    FileGroup::Auth => &t.auth,
                    FileGroup::Mcp => &t.mcp,
                },
                None => &[],
            };
            if files.len() <= 1 {
                spans.extend([hint_key("␣/⏎/i"), hint_text(" info  ")]);
                spans.extend([hint_key("e"), hint_text(" edit  ")]);
            } else {
                spans.extend([hint_key("␣/⏎"), hint_text(" toggle  ")]);
            }
            spans.extend([hint_key("o"), hint_text(" log  ")]);
            spans.extend([
                hint_key("?"),
                hint_text(" help  "),
                hint_key("q"),
                hint_text(" quit"),
            ]);
        }
        Some(ToolRow::FileItem { .. }) => {
            spans.extend([hint_key("␣/⏎/i"), hint_text(" info  ")]);
            spans.extend([hint_key("e"), hint_text(" edit  ")]);
            spans.extend([hint_key("o"), hint_text(" log  ")]);
            spans.extend([
                hint_key("?"),
                hint_text(" help  "),
                hint_key("q"),
                hint_text(" quit"),
            ]);
        }
        None => {
            spans.extend([hint_key("o"), hint_text(" log  ")]);
            spans.extend([
                hint_key("?"),
                hint_text(" help  "),
                hint_key("q"),
                hint_text(" quit"),
            ]);
        }
    }
    Line::from(spans)
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

pub(crate) fn render(app: &mut ToolApp, frame: &mut Frame) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(3)])
        .split(area);

    render_list(app, frame, chunks[0]);
    render_footer(app, frame, chunks[1]);

    // Popup overlay
    match &mut app.popup {
        Some(PopupState::Log(ref mut popup)) => popup.render(frame, frame.area()),
        Some(PopupState::Info { ref mut popup, .. }) => popup.render(frame, frame.area()),
        Some(PopupState::PathEditor { .. }) => render_path_editor(app, frame, frame.area()),
        Some(PopupState::ConfirmCreate { .. }) => render_confirm_create(app, frame, frame.area()),
        Some(PopupState::ConfirmToggleFeature { .. }) => {
            render_confirm_toggle_feature(app, frame, frame.area())
        }
        None => {}
    }

    // Help/About is rendered last so it sits above every other popup.
    if let Some(ref mut help) = app.help {
        help.render(frame, frame.area());
    }
}

fn render_list(app: &ToolApp, frame: &mut Frame, area: Rect) {
    let block = Block::default()
        .title(Line::from(format!(" {} — [Tool] · Source ", env!("CARGO_PKG_NAME"))).left_aligned())
        .title(Line::from(format!(" v{} ", env!("CARGO_PKG_VERSION"))).right_aligned())
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if app.rows.is_empty() {
        let p = Paragraph::new("No tools configured.").style(Style::default().fg(Color::DarkGray));
        frame.render_widget(p, inner);
        return;
    }

    let height = inner.height as usize;
    let start = app.scroll_offset;
    let end = (start + height).min(app.rows.len());

    let mut lines: Vec<Line> = Vec::new();
    for idx in start..end {
        let is_cursor = idx == app.cursor;
        let row = &app.rows[idx];
        let line = render_row(
            row,
            is_cursor,
            &app.config,
            &app.expanded,
            &app.status_cache,
        );
        lines.push(line);
    }

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

fn render_row(
    row: &ToolRow,
    is_cursor: bool,
    config: &Config,
    expanded: &HashSet<String>,
    cache: &StatusCache,
) -> Line<'static> {
    let cursor_prefix = if is_cursor { "▸ " } else { "  " };

    match row {
        ToolRow::AgmHeader => render_agm_header(is_cursor, cursor_prefix, expanded),
        ToolRow::AgmItem(field) => render_agm_item(field, is_cursor, cursor_prefix, config),
        ToolRow::ToolHeader {
            key,
            name,
            installed,
        } => render_tool_header(key, name, *installed, is_cursor, cursor_prefix, expanded),
        ToolRow::StatusHeader { tool_key } => {
            render_status_header(tool_key, is_cursor, cursor_prefix, expanded, cache)
        }
        ToolRow::LinkItem { tool_key, field } => {
            render_link_item(tool_key, field, is_cursor, cursor_prefix, config, cache)
        }
        ToolRow::FileGroupHeader { tool_key, group } => {
            render_file_group_header(tool_key, group, is_cursor, cursor_prefix, config, expanded)
        }
        ToolRow::FileItem {
            tool_key,
            group,
            index,
        } => render_file_item(tool_key, group, *index, is_cursor, cursor_prefix, config),
    }
}

fn render_agm_header(
    is_cursor: bool,
    cursor_prefix: &str,
    expanded: &HashSet<String>,
) -> Line<'static> {
    let arrow = if expanded.contains("agm") {
        "▼"
    } else {
        "▶"
    };
    let style = if is_cursor {
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD)
    };
    Line::from(Span::styled(
        format!("{}{} agm", cursor_prefix, arrow),
        style,
    ))
}

fn render_agm_item(
    field: &AgmField,
    is_cursor: bool,
    cursor_prefix: &str,
    config: &Config,
) -> Line<'static> {
    let (label, value) = match field {
        AgmField::Source => (
            "source".to_string(),
            contract_tilde(&expand_tilde(&config.agm.source_dir)),
        ),
        AgmField::Prompt => (
            "prompt".to_string(),
            contract_tilde(&expand_tilde(&config.agm.prompt_source)),
        ),
        AgmField::Skills => (
            "skills".to_string(),
            contract_tilde(&expand_tilde(&config.agm.skills_source)),
        ),
        AgmField::Agents => (
            "agents".to_string(),
            contract_tilde(&expand_tilde(&config.agm.agents_source)),
        ),
        AgmField::Commands => (
            "commands".to_string(),
            contract_tilde(&expand_tilde(&config.agm.commands_source)),
        ),
    };

    let is_feature = matches!(
        field,
        AgmField::Prompt | AgmField::Skills | AgmField::Agents | AgmField::Commands
    );
    let is_disabled = is_feature && config.agm.is_disabled(&label);

    let (indicator, indicator_style) = if !is_feature {
        ("  ".to_string(), Style::default())
    } else if is_disabled {
        ("✗ ".to_string(), Style::default().fg(Color::Red))
    } else {
        ("✓ ".to_string(), Style::default().fg(Color::Green))
    };

    let value_style = if is_cursor {
        Style::default().fg(Color::Yellow)
    } else if is_disabled {
        Style::default().fg(Color::DarkGray)
    } else {
        Style::default().fg(Color::White)
    };

    Line::from(vec![
        Span::raw(format!("{}    ", cursor_prefix)),
        Span::styled(indicator, indicator_style),
        Span::styled(
            format!("{:<8}", label),
            Style::default().fg(Color::DarkGray),
        ),
        Span::styled(value, value_style),
    ])
}

fn render_tool_header(
    key: &str,
    name: &str,
    installed: bool,
    is_cursor: bool,
    cursor_prefix: &str,
    expanded: &HashSet<String>,
) -> Line<'static> {
    let arrow = if expanded.contains(key) { "▼" } else { "▶" };
    let status = if installed { "" } else { " (not installed)" };
    let style = if is_cursor {
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
    } else if !installed {
        Style::default()
            .fg(Color::DarkGray)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD)
    };
    Line::from(Span::styled(
        format!("{}{} {} ({}){}", cursor_prefix, arrow, key, name, status),
        style,
    ))
}

fn render_status_header(
    tool_key: &str,
    is_cursor: bool,
    cursor_prefix: &str,
    expanded: &HashSet<String>,
    cache: &StatusCache,
) -> Line<'static> {
    let status_key = format!("{}:status", tool_key);
    let arrow = if expanded.contains(&status_key) {
        "▼"
    } else {
        "▶"
    };
    let (_, status_text, status_color) =
        cache
            .tool
            .get(tool_key)
            .copied()
            .unwrap_or((0, "Not linked", Color::DarkGray));
    let spans = vec![
        Span::raw(format!("{}    {} ", cursor_prefix, arrow)),
        Span::styled("status", Style::default().fg(Color::DarkGray)),
        Span::raw("   "),
        Span::styled(status_text.to_string(), Style::default().fg(status_color)),
    ];
    if is_cursor {
        Line::from(spans).style(Style::default().fg(Color::Yellow))
    } else {
        Line::from(spans)
    }
}

fn render_link_item(
    tool_key: &String,
    field: &LinkField,
    is_cursor: bool,
    cursor_prefix: &str,
    config: &Config,
    cache: &StatusCache,
) -> Line<'static> {
    let tool = match config.tools.get(tool_key) {
        Some(t) => t,
        None => return Line::from(""),
    };
    let label = field.key();
    let link_path = match tool.resolved_link_path(label) {
        Some(p) => p,
        None => return Line::from(""),
    };
    let status = cache
        .link
        .get(&(tool_key.clone(), label))
        .cloned()
        .unwrap_or(LinkStatus::Missing);
    let feature_disabled = config.agm.is_disabled(label);

    if feature_disabled {
        let spans = vec![
            Span::raw(format!("{}      ", cursor_prefix)),
            Span::styled(
                format!("{:<8} ", label),
                Style::default().fg(Color::DarkGray),
            ),
            Span::styled("disabled", Style::default().fg(Color::DarkGray)),
            Span::raw(format!(" → {}", contract_tilde(&link_path))),
        ];
        if is_cursor {
            Line::from(spans).style(Style::default().fg(Color::Yellow))
        } else {
            Line::from(spans)
        }
    } else {
        let status_spans = link_status_spans(&status, &link_path);
        let mut spans = vec![
            Span::raw(format!("{}      ", cursor_prefix)),
            Span::styled(
                format!("{:<8} ", label),
                Style::default().fg(Color::DarkGray),
            ),
        ];
        spans.extend(status_spans);
        if is_cursor {
            Line::from(spans).style(Style::default().fg(Color::Yellow))
        } else {
            Line::from(spans)
        }
    }
}

fn render_file_group_header(
    tool_key: &String,
    group: &FileGroup,
    is_cursor: bool,
    cursor_prefix: &str,
    config: &Config,
    expanded: &HashSet<String>,
) -> Line<'static> {
    let tool = match config.tools.get(tool_key) {
        Some(t) => t,
        None => return Line::from(""),
    };
    let label = group_label(group);
    let files: &[String] = match group {
        FileGroup::Settings => &tool.settings,
        FileGroup::Auth => &tool.auth,
        FileGroup::Mcp => &tool.mcp,
    };

    if files.len() <= 1 {
        // Single file: inline display
        let display = files
            .first()
            .map(|f| resolve_display(tool, f))
            .unwrap_or_default();
        let style = if is_cursor {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default()
        };
        Line::from(vec![
            Span::raw(format!("{}    ", cursor_prefix)),
            Span::styled(
                format!("{:<8} ", label),
                Style::default().fg(Color::DarkGray),
            ),
            Span::styled(display, style),
        ])
    } else {
        // Multi file: expandable
        let gk = format!("{}:{}", tool_key, group_key_suffix(group));
        let arrow = if expanded.contains(&gk) { "▼" } else { "▶" };
        let style = if is_cursor {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default()
        };
        Line::from(vec![
            Span::raw(format!("{}    {} ", cursor_prefix, arrow)),
            Span::styled(label.to_string(), style),
        ])
    }
}

fn render_file_item(
    tool_key: &String,
    group: &FileGroup,
    index: usize,
    is_cursor: bool,
    cursor_prefix: &str,
    config: &Config,
) -> Line<'static> {
    let tool = match config.tools.get(tool_key) {
        Some(t) => t,
        None => return Line::from(""),
    };
    let files: &[String] = match group {
        FileGroup::Settings => &tool.settings,
        FileGroup::Auth => &tool.auth,
        FileGroup::Mcp => &tool.mcp,
    };
    let display = files
        .get(index)
        .map(|f| resolve_display(tool, f))
        .unwrap_or_default();
    let style = if is_cursor {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    Line::from(vec![
        Span::raw(format!("{}      ", cursor_prefix)),
        Span::styled(display, style),
    ])
}

fn render_footer(app: &ToolApp, frame: &mut Frame, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut hints = build_tool_hints(app.current_row(), &app.config);
    hints.spans.push(hint_key("Tab"));
    hints.spans.push(hint_text(" source  "));

    let status_line = app.status_message.to_line();

    if inner.height >= 2 {
        let sub = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Length(1)])
            .split(inner);
        frame.render_widget(Paragraph::new(hints), sub[0]);
        frame.render_widget(Paragraph::new(status_line), sub[1]);
    } else if app.status_message.is_set() {
        frame.render_widget(Paragraph::new(status_line), inner);
    } else {
        frame.render_widget(Paragraph::new(hints), inner);
    }
}

fn render_path_editor(app: &ToolApp, frame: &mut Frame, area: Rect) {
    if let Some(PopupState::PathEditor {
        ref field,
        ref input,
    }) = app.popup
    {
        let popup_area = super::dialog_area(area, 3);
        frame.render_widget(Clear, popup_area);
        let label = match field {
            AgmField::Skills => "skills",
            AgmField::Agents => "agents",
            AgmField::Commands => "commands",
            AgmField::Source => "source",
            _ => "path",
        };
        let block = Block::default()
            .title(format!(" Edit {} path ", label))
            .title_bottom(" ⏎:save  Esc:cancel ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));
        let inner = block.inner(popup_area);
        frame.render_widget(block, popup_area);

        let line = input.render_line(
            "",
            Style::default(),
            Style::default().fg(Color::White),
            inner.width,
        );
        frame.render_widget(Paragraph::new(line), inner);
    }
}

fn render_confirm_create(app: &ToolApp, frame: &mut Frame, area: Rect) {
    if let Some(PopupState::ConfirmCreate { ref path }) = app.popup {
        let popup_area = super::dialog_area(area, 3);
        frame.render_widget(Clear, popup_area);

        let block = Block::default()
            .title(" Create File ")
            .title_bottom(" y:create  n/Esc:cancel ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Yellow));
        let inner = block.inner(popup_area);
        frame.render_widget(block, popup_area);

        let text = format!("Create file: {}", contract_tilde(path));
        let paragraph = Paragraph::new(text).wrap(Wrap { trim: true });
        frame.render_widget(paragraph, inner);
    }
}

fn render_confirm_toggle_feature(app: &ToolApp, frame: &mut Frame, area: Rect) {
    if let Some(PopupState::ConfirmToggleFeature {
        ref feature,
        enabling,
        tool_count,
    }) = app.popup
    {
        let popup_area = super::dialog_area(area, 3);
        frame.render_widget(Clear, popup_area);

        let action = if enabling { "Enable" } else { "Disable" };
        let title = format!(" {} Feature ", action);
        let block = Block::default()
            .title(title.as_str())
            .title_bottom(" y:confirm  n/Esc:cancel ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(if enabling { Color::Green } else { Color::Red }));
        let inner = block.inner(popup_area);
        frame.render_widget(block, popup_area);

        let text = format!(
            "{} {} for {} installed tool(s)?",
            action, feature, tool_count
        );
        let paragraph = Paragraph::new(text).wrap(Wrap { trim: true });
        frame.render_widget(paragraph, inner);
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AgmConfig, ToolConfig};
    use std::collections::BTreeMap;
    use tempfile::TempDir;

    fn test_config_with_tools(tools: Vec<(&str, ToolConfig)>) -> Config {
        let mut tools_map = BTreeMap::new();
        for (key, tool) in tools {
            tools_map.insert(key.to_string(), tool);
        }
        Config {
            editor: String::new(),
            agm: AgmConfig {
                prompt_source: "~/.local/share/agm/prompts/MASTER.md".to_string(),
                skills_source: "~/.local/share/agm/skills".to_string(),
                agents_source: "~/.local/share/agm/agents".to_string(),
                commands_source: "~/.local/share/agm/commands".to_string(),
                source_dir: "~/.local/share/agm/source".to_string(),
                disabled: vec![],
            },
            tools: tools_map,
        }
    }

    fn test_tool_config(name: &str, config_dir: &str, with_optional: bool) -> ToolConfig {
        ToolConfig {
            name: name.to_string(),
            config_dir: config_dir.to_string(),
            settings: if with_optional {
                vec!["settings.json".to_string()]
            } else {
                vec![]
            },
            auth: if with_optional {
                vec!["auth.json".to_string()]
            } else {
                vec![]
            },
            prompt_filename: "PROMPT.md".to_string(),
            skills_dir: "skills".to_string(),
            agents_dir: "agents".to_string(),
            commands_dir: "commands".to_string(),
            mcp: if with_optional {
                vec!["mcp.json".to_string()]
            } else {
                vec![]
            },
        }
    }

    #[test]
    fn linking_with_a_missing_central_prompt_keeps_the_tools_prompt() {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().join("claude");
        std::fs::create_dir(&dir).unwrap();
        let prompt = dir.join("PROMPT.md");
        std::fs::write(&prompt, "my-own-prompt").unwrap();
        let tool = test_tool_config("Claude Code", &dir.to_string_lossy(), false);
        let mut config = test_config_with_tools(vec![("claude", tool)]);
        config.agm.prompt_source = tmp.path().join("gone.md").to_string_lossy().into_owned();

        ToolApp::new(config, None).toggle_link("claude", &LinkField::Prompt);

        assert_eq!(std::fs::read_to_string(&prompt).unwrap(), "my-own-prompt");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    }

    /// One installed tool and an existing central store, all under `tmp`. Every test must save
    /// to the returned config path, never to the real one.
    fn app_in(tmp: &std::path::Path) -> (ToolApp, std::path::PathBuf) {
        let dir = tmp.join("claude");
        std::fs::create_dir(&dir).unwrap();
        let tool = test_tool_config("Claude Code", &dir.to_string_lossy(), false);
        let mut config = test_config_with_tools(vec![("claude", tool)]);
        let at = |name: &str| tmp.join(name).to_string_lossy().into_owned();
        config.agm.prompt_source = at("MASTER.md");
        config.agm.skills_source = at("store/skills");
        config.agm.agents_source = at("store/agents");
        config.agm.commands_source = at("store/commands");
        config.agm.source_dir = at("source");
        std::fs::write(tmp.join("MASTER.md"), "central").unwrap();
        for kind in ["skills", "agents", "commands"] {
            std::fs::create_dir_all(tmp.join("store").join(kind)).unwrap();
        }
        config.save_to(&tmp.join("config.toml")).unwrap();
        let app = ToolApp::new(config, Some(tmp.join("config.toml")));
        (app, dir)
    }

    fn status(app: &ToolApp) -> String {
        let line = app.status_message.to_line();
        line.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    #[test]
    fn saving_keeps_edits_made_outside_the_tui() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut app, _) = app_in(tmp.path());
        let path = tmp.path().join("config.toml");
        let mut outside = Config::load_from(Some(path.clone())).unwrap();
        outside.editor = "nvim".into();
        outside.save_to(&path).unwrap();

        app.execute_toggle_feature("commands", false);
        app.save_agm_path(AgmField::Agents, "~/elsewhere".into());

        let saved = Config::load_from(Some(path)).unwrap();
        assert_eq!(saved.editor, "nvim");
        assert_eq!(saved.agm.disabled, ["commands"]);
        assert_eq!(
            expand_tilde(&saved.agm.agents_source),
            expand_tilde("~/elsewhere")
        );
    }

    #[test]
    fn an_invalid_config_is_not_overwritten_and_no_link_is_touched() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut app, dir) = app_in(tmp.path());
        let path = tmp.path().join("config.toml");
        app.toggle_link("claude", &LinkField::Skills);
        assert!(crate::platform::is_dir_link(&dir.join("skills")));
        std::fs::write(&path, "half [ edited").unwrap();

        app.execute_toggle_feature("skills", false);

        assert!(status(&app).contains('✗'), "{}", status(&app));
        assert!(crate::platform::is_dir_link(&dir.join("skills")));
        assert!(app.config.agm.disabled.is_empty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "half [ edited");
    }

    /// A real skills directory that cannot be migrated: the store's parent is a file.
    fn block_migration(tmp: &std::path::Path, dir: &std::path::Path) {
        std::fs::write(tmp.join("source"), "not a directory").unwrap();
        std::fs::create_dir_all(dir.join("skills/foo")).unwrap();
        std::fs::write(dir.join("skills/foo/SKILL.md"), "body").unwrap();
    }

    /// Nested deeper than the copy-back allows, so unlinking cannot copy it.
    fn block_copy_back(tmp: &std::path::Path) {
        let deep: std::path::PathBuf = std::iter::repeat_n("d", 40).collect();
        std::fs::create_dir_all(tmp.join("store/skills").join(deep)).unwrap();
    }

    /// Disabling leaves the tool a copy; enabling again must not import that copy.
    #[test]
    fn disabling_and_enabling_a_feature_does_not_multiply_the_store() {
        let tmp = TempDir::new().unwrap();
        let (mut app, dir) = app_in(tmp.path());
        std::fs::create_dir_all(dir.join("skills/foo")).unwrap();
        std::fs::write(dir.join("skills/foo/SKILL.md"), "body").unwrap();
        app.toggle_link("claude", &LinkField::Skills);

        for _ in 0..2 {
            app.execute_toggle_feature("skills", false);
            assert!(!crate::platform::is_dir_link(&dir.join("skills")));
            app.execute_toggle_feature("skills", true);
            assert!(crate::platform::is_dir_link(&dir.join("skills")));
        }

        let store = std::fs::read_dir(tmp.path().join("store/skills")).unwrap();
        let names: Vec<_> = store.map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["foo"]);
    }

    #[test]
    fn a_missing_central_prompt_creates_and_removes_nothing() {
        let tmp = TempDir::new().unwrap();
        let (mut app, dir) = app_in(tmp.path());
        std::fs::remove_file(tmp.path().join("MASTER.md")).unwrap();

        app.toggle_link("claude", &LinkField::Prompt);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        assert!(status(&app).contains("does not exist"), "{}", status(&app));

        app.config.agm.disabled.push("prompt".to_string());
        app.execute_toggle_feature("prompt", true);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        assert!(status(&app).contains("1 failed"), "{}", status(&app));

        // A Windows file link has no target to read, so `wrong` exists only where links dangle.
        if crate::platform::links_can_dangle() {
            let own = tmp.path().join("dotfiles.md");
            std::fs::write(&own, "my-own-prompt").unwrap();
            crate::platform::link_file(&own, &dir.join("PROMPT.md")).unwrap();
            app.toggle_link("claude", &LinkField::Prompt);
            let kept = std::fs::read_to_string(dir.join("PROMPT.md"));
            assert_eq!(kept.unwrap(), "my-own-prompt");
        }
    }

    #[test]
    fn enabling_a_feature_counts_a_failed_migration() {
        let tmp = TempDir::new().unwrap();
        let (mut app, dir) = app_in(tmp.path());
        block_migration(tmp.path(), &dir);
        app.config.agm.disabled.push("skills".to_string());

        app.execute_toggle_feature("skills", true);

        assert!(status(&app).contains("1 failed"), "{}", status(&app));
        assert!(dir.join("skills/foo/SKILL.md").exists());
    }

    #[test]
    fn linking_a_whole_tool_reports_a_failed_feature() {
        let tmp = TempDir::new().unwrap();
        let (mut app, dir) = app_in(tmp.path());
        block_migration(tmp.path(), &dir);

        app.toggle_all_links("claude");

        let s = status(&app);
        assert!(s.contains("3 ok") && s.contains("1 failed"), "{s}");
    }

    #[test]
    fn unlinking_reports_a_failed_copy_back() {
        let tmp = TempDir::new().unwrap();
        let (mut app, _) = app_in(tmp.path());
        block_copy_back(tmp.path());

        app.toggle_link("claude", &LinkField::Skills);
        assert!(status(&app).contains('✓'), "{}", status(&app));
        app.toggle_link("claude", &LinkField::Skills);
        assert!(status(&app).contains('✗'), "{}", status(&app));
    }

    #[test]
    fn disabling_a_feature_counts_a_failed_copy_back() {
        let tmp = TempDir::new().unwrap();
        let (mut app, _) = app_in(tmp.path());
        block_copy_back(tmp.path());
        app.toggle_link("claude", &LinkField::Skills);

        app.execute_toggle_feature("skills", false);

        assert!(status(&app).contains("1 failed"), "{}", status(&app));
    }

    #[test]
    fn test_build_rows_all_collapsed() {
        let config = test_config_with_tools(vec![
            (
                "claude",
                test_tool_config("Claude Code", "/nonexistent/claude", true),
            ),
            (
                "copilot",
                test_tool_config("Copilot CLI", "/nonexistent/copilot", true),
            ),
        ]);
        let expanded = HashSet::new();
        let rows = build_rows(&config, &expanded);

        assert_eq!(rows.len(), 3);
        assert!(matches!(rows[0], ToolRow::AgmHeader));
        assert!(matches!(rows[1], ToolRow::ToolHeader { ref key, .. } if key == "claude"));
        assert!(matches!(rows[2], ToolRow::ToolHeader { ref key, .. } if key == "copilot"));
    }

    #[test]
    fn test_build_rows_agm_expanded() {
        let config = test_config_with_tools(vec![(
            "claude",
            test_tool_config("Claude Code", "/nonexistent/claude", true),
        )]);
        let mut expanded = HashSet::new();
        expanded.insert("agm".to_string());
        let rows = build_rows(&config, &expanded);

        assert_eq!(rows.len(), 7);
        assert!(matches!(rows[0], ToolRow::AgmHeader));
        assert!(matches!(rows[1], ToolRow::AgmItem(AgmField::Source)));
        assert!(matches!(rows[2], ToolRow::AgmItem(AgmField::Prompt)));
        assert!(matches!(rows[3], ToolRow::AgmItem(AgmField::Skills)));
        assert!(matches!(rows[4], ToolRow::AgmItem(AgmField::Agents)));
        assert!(matches!(rows[5], ToolRow::AgmItem(AgmField::Commands)));
        assert!(matches!(rows[6], ToolRow::ToolHeader { ref key, .. } if key == "claude"));
    }

    #[test]
    fn test_build_rows_tool_expanded() {
        let _tmp = TempDir::new().unwrap();
        let tool_dir = _tmp.path().join("claude");
        std::fs::create_dir_all(&tool_dir).unwrap();

        let config = test_config_with_tools(vec![(
            "claude",
            test_tool_config("Claude Code", &tool_dir.to_string_lossy(), true),
        )]);
        let mut expanded = HashSet::new();
        expanded.insert("claude".to_string());
        let rows = build_rows(&config, &expanded);

        // AgmHeader + ToolHeader + StatusHeader + 3 FileGroupHeaders (settings, auth, mcp single-file)
        // StatusHeader is collapsed so no LinkItems
        assert_eq!(rows.len(), 6);
        assert!(matches!(rows[0], ToolRow::AgmHeader));
        assert!(
            matches!(rows[1], ToolRow::ToolHeader { ref key, installed: true, .. } if key == "claude")
        );
        assert!(matches!(rows[2], ToolRow::StatusHeader { ref tool_key } if tool_key == "claude"));
        assert!(
            matches!(rows[3], ToolRow::FileGroupHeader { ref group, .. } if *group == FileGroup::Settings)
        );
        assert!(
            matches!(rows[4], ToolRow::FileGroupHeader { ref group, .. } if *group == FileGroup::Auth)
        );
        assert!(
            matches!(rows[5], ToolRow::FileGroupHeader { ref group, .. } if *group == FileGroup::Mcp)
        );
    }

    #[test]
    fn test_build_rows_tool_with_status_expanded() {
        let _tmp = TempDir::new().unwrap();
        let tool_dir = _tmp.path().join("claude");
        std::fs::create_dir_all(&tool_dir).unwrap();

        let config = test_config_with_tools(vec![(
            "claude",
            test_tool_config("Claude Code", &tool_dir.to_string_lossy(), true),
        )]);
        let mut expanded = HashSet::new();
        expanded.insert("claude".to_string());
        expanded.insert("claude:status".to_string());
        let rows = build_rows(&config, &expanded);

        // AgmHeader + ToolHeader + StatusHeader + 4 LinkItems + Settings + Auth + Mcp
        assert_eq!(rows.len(), 10);
        assert!(matches!(rows[0], ToolRow::AgmHeader));
        assert!(matches!(rows[1], ToolRow::ToolHeader { .. }));
        assert!(matches!(rows[2], ToolRow::StatusHeader { .. }));
        assert!(
            matches!(rows[3], ToolRow::LinkItem { ref field, .. } if *field == LinkField::Prompt)
        );
        assert!(
            matches!(rows[4], ToolRow::LinkItem { ref field, .. } if *field == LinkField::Skills)
        );
        assert!(
            matches!(rows[5], ToolRow::LinkItem { ref field, .. } if *field == LinkField::Agents)
        );
        assert!(
            matches!(rows[6], ToolRow::LinkItem { ref field, .. } if *field == LinkField::Commands)
        );
        assert!(
            matches!(rows[7], ToolRow::FileGroupHeader { ref group, .. } if *group == FileGroup::Settings)
        );
        assert!(
            matches!(rows[8], ToolRow::FileGroupHeader { ref group, .. } if *group == FileGroup::Auth)
        );
        assert!(
            matches!(rows[9], ToolRow::FileGroupHeader { ref group, .. } if *group == FileGroup::Mcp)
        );
    }

    #[test]
    fn test_build_rows_empty_vec_skipped() {
        let _tmp = TempDir::new().unwrap();
        let tool_dir = _tmp.path().join("minimal");
        std::fs::create_dir_all(&tool_dir).unwrap();

        let config = test_config_with_tools(vec![(
            "minimal",
            test_tool_config("Minimal Tool", &tool_dir.to_string_lossy(), false),
        )]);
        let mut expanded = HashSet::new();
        expanded.insert("minimal".to_string());
        expanded.insert("minimal:status".to_string());
        let rows = build_rows(&config, &expanded);

        // AgmHeader + ToolHeader + StatusHeader + 4 LinkItems (no file groups since empty)
        assert_eq!(rows.len(), 7);
        assert!(matches!(rows[0], ToolRow::AgmHeader));
        assert!(matches!(rows[1], ToolRow::ToolHeader { ref key, .. } if key == "minimal"));
        assert!(matches!(rows[2], ToolRow::StatusHeader { .. }));
        assert!(
            matches!(rows[3], ToolRow::LinkItem { ref field, .. } if *field == LinkField::Prompt)
        );
        assert!(
            matches!(rows[4], ToolRow::LinkItem { ref field, .. } if *field == LinkField::Skills)
        );
        assert!(
            matches!(rows[5], ToolRow::LinkItem { ref field, .. } if *field == LinkField::Agents)
        );
        assert!(
            matches!(rows[6], ToolRow::LinkItem { ref field, .. } if *field == LinkField::Commands)
        );

        // No FileGroupHeader rows
        for row in &rows {
            assert!(!matches!(row, ToolRow::FileGroupHeader { .. }));
        }
    }

    #[test]
    fn test_build_rows_alphabetical() {
        let config = test_config_with_tools(vec![
            (
                "zed",
                test_tool_config("Zed Editor", "/nonexistent/zed", true),
            ),
            (
                "alpha",
                test_tool_config("Alpha Tool", "/nonexistent/alpha", true),
            ),
        ]);
        let expanded = HashSet::new();
        let rows = build_rows(&config, &expanded);

        assert_eq!(rows.len(), 3);
        assert!(matches!(rows[0], ToolRow::AgmHeader));
        assert!(matches!(rows[1], ToolRow::ToolHeader { ref key, .. } if key == "alpha"));
        assert!(matches!(rows[2], ToolRow::ToolHeader { ref key, .. } if key == "zed"));
    }

    #[test]
    fn test_build_rows_multi_file_expansion() {
        let _tmp = TempDir::new().unwrap();
        let tool_dir = _tmp.path().join("claude");
        std::fs::create_dir_all(&tool_dir).unwrap();

        let tool = ToolConfig {
            name: "Claude".to_string(),
            config_dir: tool_dir.to_string_lossy().to_string(),
            settings: vec![
                "a.json".to_string(),
                "b.json".to_string(),
                "c.json".to_string(),
            ],
            auth: vec!["cred.json".to_string()],
            prompt_filename: "PROMPT.md".to_string(),
            skills_dir: "skills".to_string(),
            agents_dir: "agents".to_string(),
            commands_dir: "commands".to_string(),
            mcp: vec!["mcp.json".to_string()],
        };
        let config = test_config_with_tools(vec![("claude", tool)]);
        let mut expanded = HashSet::new();
        expanded.insert("claude".to_string());
        expanded.insert("claude:settings".to_string());
        let rows = build_rows(&config, &expanded);

        // AgmHeader + ToolHeader + StatusHeader + FileGroupHeader(settings) + 3 FileItems + FileGroupHeader(auth) + FileGroupHeader(mcp)
        assert_eq!(rows.len(), 9);
        assert!(
            matches!(rows[3], ToolRow::FileGroupHeader { ref group, .. } if *group == FileGroup::Settings)
        );
        assert!(
            matches!(rows[4], ToolRow::FileItem { ref group, index: 0, .. } if *group == FileGroup::Settings)
        );
        assert!(
            matches!(rows[5], ToolRow::FileItem { ref group, index: 1, .. } if *group == FileGroup::Settings)
        );
        assert!(
            matches!(rows[6], ToolRow::FileItem { ref group, index: 2, .. } if *group == FileGroup::Settings)
        );
        assert!(
            matches!(rows[7], ToolRow::FileGroupHeader { ref group, .. } if *group == FileGroup::Auth)
        );
        assert!(
            matches!(rows[8], ToolRow::FileGroupHeader { ref group, .. } if *group == FileGroup::Mcp)
        );
    }

    /// Regression: PathEditor previously stored `value: String, cursor_pos: usize`
    /// (byte-indexed) and the popup handler edited the string with
    /// `value.insert(byte_pos, c)` / `value.remove(byte_pos)`, both of which
    /// PANIC on multibyte chars because cursor_pos advanced per-char. The
    /// variant now wraps a char-indexed TextInput, so CJK paths edit safely.
    #[test]
    fn path_editor_handles_cjk_without_panic() {
        use crossterm::event::{KeyCode, KeyModifiers};

        // Construct the popup with a multibyte path (the panic site).
        let mut input = crate::tui::text_input::TextInput::with_text("~/.local/share/agm/中文");

        // Walk the cursor into the multibyte region and edit — each of these
        // would have panicked under the old byte-indexed String implementation.
        for _ in 0..2 {
            input.handle_key(KeyCode::Left, KeyModifiers::NONE);
        }
        input.handle_key(KeyCode::Char('字'), KeyModifiers::NONE);
        for _ in 0..3 {
            input.handle_key(KeyCode::Backspace, KeyModifiers::NONE);
        }
        // If we reach here without panicking, the regression holds: the field
        // never sliced the buffer mid-codepoint.
        let _s = input.text();
    }

    /// Compile-time guarantee that the PathEditor variant exposes a TextInput
    /// (so any future revert to the byte-indexed String pair fails to compile).
    #[test]
    fn path_editor_variant_holds_text_input() {
        let popup = PopupState::PathEditor {
            field: AgmField::Skills,
            input: crate::tui::text_input::TextInput::with_text("any-path"),
        };
        // Force a downcast that only succeeds if the field is TextInput.
        match popup {
            PopupState::PathEditor { input, .. } => {
                assert_eq!(input.text(), "any-path");
            }
            _ => unreachable!(),
        }
    }
}
