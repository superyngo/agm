use anyhow::Context;
use std::fs;
use std::path::{Path, PathBuf};

use crate::paths::contract_tilde;
use crate::platform;

/// Installation status of a skill in the agm skills directory
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SkillInstallStatus {
    /// agm skills dir has a symlink pointing to this skill's source
    Installed,
    /// Source exists but no agm link
    NotInstalled,
    /// Another skill with the same name is installed from a different source
    Conflict,
}

/// Full info about one Item of any kind
#[derive(Debug, Clone)]
pub struct ItemInfo {
    pub name: String,
    pub source_path: PathBuf,
    pub install_status: SkillInstallStatus,
    /// From a repo, not installed, and not declined by the user: waiting for a choice.
    pub is_new: bool,
    pub preload_chars: usize,
}

/// The three kinds of Item
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Skill,
    Agent,
    Command,
}

impl ItemKind {
    pub fn label(self) -> &'static str {
        match self {
            ItemKind::Skill => "skill",
            ItemKind::Agent => "agent",
            ItemKind::Command => "command",
        }
    }
}

/// What kind of source this is
#[derive(Debug, Clone)]
pub enum SourceKind {
    /// Git-cloned repository. Its URL is looked up on demand (`repo_url`): that runs `git`.
    Repo,
    /// Copied local directory (source_dir/local/{name}/)
    Local,
    /// Migrated from tool during agm link (source_dir/agm_tools/{tool}/)
    Migrated { tool: String },
}

/// Whether `clone_or_pull` is performing a fresh clone or pulling an existing repo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloneAction {
    Clone,
    Pull,
}

/// Progress events from `clone_or_pull` / `add_local_copy` / `rename_source`.
#[derive(Debug, Clone)]
pub enum CloneProgress {
    /// Operation started.
    Start {
        name: String,
        url: String,
        action: CloneAction,
    },
    /// A single line from the underlying git subprocess.
    GitLine { line: String, is_err: bool },
    /// Operation finished. `success=false` means the caller should treat this as a failure.
    Done {
        name: String,
        success: bool,
        message: String,
    },
}

/// A source and all skills/agents it contains
#[derive(Debug, Clone)]
pub struct SourceGroup {
    pub name: String,
    pub kind: SourceKind,
    pub path: PathBuf,
    pub skills: Vec<ItemInfo>,
    pub agents: Vec<ItemInfo>,
    pub commands: Vec<ItemInfo>,
}

impl SourceGroup {
    /// Every Item that waits for the user's choice.
    pub fn new_items(&self) -> impl Iterator<Item = (ItemKind, &ItemInfo)> {
        let skills = self.skills.iter().map(|i| (ItemKind::Skill, i));
        let agents = self.agents.iter().map(|i| (ItemKind::Agent, i));
        let commands = self.commands.iter().map(|i| (ItemKind::Command, i));
        skills
            .chain(agents)
            .chain(commands)
            .filter(|(_, i)| i.is_new)
    }
}

/// Progress report from update_all_with_progress
#[derive(Debug, Clone)]
pub enum UpdateProgress {
    RepoStart {
        name: String,
    },
    RepoComplete {
        name: String,
        success: bool,
        message: String,
    },
    AllDone {
        total: usize,
        updated: usize,
    },
}

/// Scan a path for skills. Returns list of (skill_name, skill_dir_path).
/// If path/SKILL.md exists → single skill.
/// Else scan subdirectories recursively (max depth 3) for SKILL.md.
pub fn scan_skills(path: &Path) -> Vec<(String, PathBuf)> {
    let mut skills = Vec::new();

    // Check if this is a single skill
    if path.join("SKILL.md").exists() {
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            skills.push((name.to_string(), path.to_path_buf()));
        }
        return skills;
    }

    // Recursively scan for skills (max depth 3)
    scan_skills_recursive(path, &mut skills, 0, 3);
    skills
}

/// Scan the `agents/` directory within a source path for `.md` files.
/// Returns list of (agent_name_without_ext, full_path_to_md).
pub fn scan_agents(path: &Path) -> Vec<(String, PathBuf)> {
    scan_md_items(path, FileItemKind::Agent)
}

pub fn scan_commands(path: &Path) -> Vec<(String, PathBuf)> {
    scan_md_items(path, FileItemKind::Command)
}

fn scan_skills_recursive(
    dir: &Path,
    skills: &mut Vec<(String, PathBuf)>,
    depth: usize,
    max_depth: usize,
) {
    if depth > max_depth {
        return;
    }

    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.join("SKILL.md").exists() {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    skills.push((name.to_string(), path.clone()));
                }
            } else {
                // Recurse into subdirectories
                scan_skills_recursive(&path, skills, depth + 1, max_depth);
            }
        }
    }
}

/// Number of names that repeat an earlier name in `names` (extra copies of one item).
pub fn duplicate_name_count<I: IntoIterator<Item = String>>(names: I) -> usize {
    let mut seen = std::collections::HashSet::new();
    names
        .into_iter()
        .filter(|n| !seen.insert(n.clone()))
        .count()
}

/// Does the link at `link` point at `source`? Relative targets are resolved against the
/// link's parent and both sides are canonicalised when possible.
/// `is_dir` selects directory-link (symlink/junction) vs file-link detection.
fn link_points_to(link: &Path, source: &Path, is_dir: bool) -> bool {
    let raw = if is_dir {
        if !platform::is_dir_link(link) {
            return false;
        }
        platform::read_dir_link_target(link)
    } else {
        fs::read_link(link).ok()
    };
    let Some(raw) = raw else {
        // A Windows file link is a hardlink: no target to read, compare identity instead.
        return !is_dir && platform::same_file(link, source).unwrap_or(false);
    };
    let actual = crate::linker::resolve_link_target(link, raw);
    actual == fs::canonicalize(source).unwrap_or_else(|_| source.to_path_buf())
}

/// Install a single skill by creating a symlink in the agm skills directory.
/// Errors if a skill with the same name from a different source already exists.
pub fn install_skill(name: &str, source_path: &Path, skills_dir: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(skills_dir)?;
    let link_path = skills_dir.join(name);

    if link_path.exists() || link_path.symlink_metadata().is_ok() {
        if link_points_to(&link_path, source_path, true) {
            return blocklist_remove(skills_dir, name);
        }
        anyhow::bail!(
            "Skill '{}' already exists (installed from another source). Uninstall it first.",
            name
        );
    }

    platform::link_dir(source_path, &link_path)
        .with_context(|| format!("Failed to install skill: {}", name))?;
    blocklist_remove(skills_dir, name)
}

/// Uninstall a single skill by removing its symlink from the agm skills directory.
/// No-op if the skill is not installed. Source directory is NOT deleted.
/// Records the name in the uninstalled blocklist so it is not offered as new again.
pub fn uninstall_skill(name: &str, skills_dir: &Path) -> anyhow::Result<()> {
    unlink_skill(name, skills_dir)?;
    blocklist_add(skills_dir, name)
}

/// Install one Item of any kind. `dir` is the central directory of that kind.
pub fn install_item(
    kind: ItemKind,
    name: &str,
    source_path: &Path,
    dir: &Path,
) -> anyhow::Result<()> {
    match kind {
        ItemKind::Skill => install_skill(name, source_path, dir),
        ItemKind::Agent => install_agent(name, source_path, dir),
        ItemKind::Command => install_command(name, source_path, dir),
    }
}

/// Record that the user does not want an Item that is not installed, so it is no longer
/// listed as new. No-op when something is installed under that name.
pub fn decline_item(kind: ItemKind, name: &str, dir: &Path) -> anyhow::Result<()> {
    let link = match kind {
        ItemKind::Skill => dir.join(name),
        ItemKind::Agent | ItemKind::Command => dir.join(format!("{}.md", name)),
    };
    if link.symlink_metadata().is_ok() {
        return Ok(());
    }
    blocklist_add(dir, &blocklist_key(kind, name))
}

/// Remove a skill's symlink without recording user intent (no blocklist entry).
/// Used by mechanical operations such as deleting or renaming a source.
pub fn unlink_skill(name: &str, skills_dir: &Path) -> anyhow::Result<()> {
    let link_path = skills_dir.join(name);
    if link_path.symlink_metadata().is_err() {
        return Ok(());
    }
    if platform::is_dir_link(&link_path) {
        platform::remove_link(&link_path)?;
    }
    Ok(())
}

/// Install a single agent by creating a file symlink in the agm agents directory.
pub fn install_agent(name: &str, source_path: &Path, agents_dir: &Path) -> anyhow::Result<()> {
    install_md_item(FileItemKind::Agent, name, source_path, agents_dir)
}

/// Install a single command by symlinking its .md file into the agm commands directory.
pub fn install_command(name: &str, source_path: &Path, commands_dir: &Path) -> anyhow::Result<()> {
    install_md_item(FileItemKind::Command, name, source_path, commands_dir)
}

/// Uninstall a single agent by removing its symlink from the agm agents directory.
pub fn uninstall_agent(name: &str, agents_dir: &Path) -> anyhow::Result<()> {
    unlink_md_item(name, agents_dir)?;
    blocklist_add(agents_dir, &blocklist_key(ItemKind::Agent, name))
}

/// Remove a agent's symlink without recording user intent (no blocklist entry).
pub fn unlink_agent(name: &str, agents_dir: &Path) -> anyhow::Result<()> {
    unlink_md_item(name, agents_dir)
}

/// Uninstall a single command by removing its symlink from the agm commands directory.
pub fn uninstall_command(name: &str, commands_dir: &Path) -> anyhow::Result<()> {
    unlink_md_item(name, commands_dir)?;
    blocklist_add(commands_dir, &blocklist_key(ItemKind::Command, name))
}

/// Remove a command's symlink without recording user intent (no blocklist entry).
pub fn unlink_command(name: &str, commands_dir: &Path) -> anyhow::Result<()> {
    unlink_md_item(name, commands_dir)
}

/// Scan agm skills directory and remove any symlinks whose targets no longer exist.
/// Returns the number of broken links removed.
pub fn prune_broken_skills(skills_dir: &Path) -> anyhow::Result<usize> {
    if !skills_dir.is_dir() {
        return Ok(0);
    }

    let mut removed = 0;
    for entry in fs::read_dir(skills_dir)? {
        let entry = entry?;
        let path = entry.path();
        if platform::is_dir_link(&path) {
            // Follow the link; if target doesn't exist the link is broken
            if !path.exists() {
                platform::remove_link(&path)?;
                removed += 1;
            }
        }
    }
    Ok(removed)
}

/// Single-file (`.md`) Items. Agents and commands differ only in their directory name
/// and label, so one implementation serves both.
#[derive(Clone, Copy)]
enum FileItemKind {
    Agent,
    Command,
}

impl FileItemKind {
    /// Subdirectory of a source that holds these items.
    fn subdir(self) -> &'static str {
        match self {
            FileItemKind::Agent => "agents",
            FileItemKind::Command => "commands",
        }
    }

    fn title(self) -> &'static str {
        match self {
            FileItemKind::Agent => "Agent",
            FileItemKind::Command => "Command",
        }
    }

    fn label(self) -> &'static str {
        match self {
            FileItemKind::Agent => "agent",
            FileItemKind::Command => "command",
        }
    }
}

fn scan_md_items(path: &Path, kind: FileItemKind) -> Vec<(String, PathBuf)> {
    let dir = path.join(kind.subdir());
    let mut items = Vec::new();
    let Ok(entries) = fs::read_dir(&dir) else {
        return items;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() && p.extension().is_some_and(|e| e == "md") {
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                items.push((stem.to_string(), p));
            }
        }
    }
    items.sort_by(|a, b| a.0.cmp(&b.0));
    items
}

fn install_md_item(
    kind: FileItemKind,
    name: &str,
    source_path: &Path,
    dir: &Path,
) -> anyhow::Result<()> {
    fs::create_dir_all(dir)?;
    let link_path = dir.join(format!("{}.md", name));

    if link_path.exists() || link_path.symlink_metadata().is_ok() {
        if platform::same_file(&link_path, source_path).unwrap_or(false) {
            return Ok(());
        }
        anyhow::bail!(
            "{} '{}' already exists (installed from another source). Uninstall it first.",
            kind.title(),
            name
        );
    }

    platform::link_file(source_path, &link_path)
        .with_context(|| format!("Failed to install {}: {}", kind.label(), name))?;
    let block = match kind {
        FileItemKind::Agent => ItemKind::Agent,
        FileItemKind::Command => ItemKind::Command,
    };
    blocklist_remove(dir, &blocklist_key(block, name))?;
    Ok(())
}

/// Installed agents and commands, noted before a `git pull`.
///
/// On Windows they are hardlinks, and git replaces a changed file instead of writing into it,
/// which leaves the old version in the store. Symlinks are unaffected.
pub struct FileLinks(Vec<(PathBuf, PathBuf)>);

impl FileLinks {
    /// The (link, source file) pairs of the sources at `roots`.
    pub fn note(
        roots: impl IntoIterator<Item = PathBuf>,
        agents_dir: &Path,
        commands_dir: &Path,
    ) -> Self {
        let mut links = Vec::new();
        for root in roots {
            for (kind, dir) in [
                (FileItemKind::Agent, agents_dir),
                (FileItemKind::Command, commands_dir),
            ] {
                for (name, path) in scan_md_items(&root, kind) {
                    let link = dir.join(format!("{}.md", name));
                    if link_points_to(&link, &path, false) {
                        links.push((link, path));
                    }
                }
            }
        }
        Self(links)
    }

    /// Link again what no longer matches its source; remove it when the source is gone.
    pub fn restore(&self) -> anyhow::Result<()> {
        for (link, path) in &self.0 {
            if link.symlink_metadata().is_err() || link_points_to(link, path, false) {
                continue;
            }
            let failed = || format!("Failed to update {}", contract_tilde(link));
            platform::remove_link(link).with_context(failed)?;
            if path.exists() {
                platform::link_file(path, link).with_context(failed)?;
            }
        }
        Ok(())
    }
}

/// Every directory directly under `source_dir`, for [`FileLinks::note`].
pub fn source_roots(source_dir: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(source_dir).into_iter().flatten().flatten();
    entries.map(|e| e.path()).filter(|p| p.is_dir()).collect()
}

fn unlink_md_item(name: &str, dir: &Path) -> anyhow::Result<()> {
    let link_path = dir.join(format!("{}.md", name));
    if link_path.symlink_metadata().is_err() {
        return Ok(());
    }
    platform::remove_link(&link_path)?;
    Ok(())
}

fn prune_broken_md_items(dir: &Path) -> anyhow::Result<usize> {
    if !dir.is_dir() {
        return Ok(0);
    }
    let mut removed = 0;
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) == Some("md")
            && path.symlink_metadata().is_ok()
            && !path.exists()
        {
            platform::remove_link(&path)?;
            removed += 1;
        }
    }
    Ok(removed)
}

fn check_md_install_status(name: &str, source_path: &Path, dir: &Path) -> SkillInstallStatus {
    let link_path = dir.join(format!("{}.md", name));
    if link_path.symlink_metadata().is_err() {
        return SkillInstallStatus::NotInstalled;
    }
    if link_points_to(&link_path, source_path, false) {
        return SkillInstallStatus::Installed;
    }
    SkillInstallStatus::Conflict
}

/// Scan agm agents directory and remove any symlinks whose targets no longer exist.
pub fn prune_broken_agents(agents_dir: &Path) -> anyhow::Result<usize> {
    prune_broken_md_items(agents_dir)
}

/// Scan agm commands directory and remove any symlinks whose targets no longer exist.
pub fn prune_broken_commands(commands_dir: &Path) -> anyhow::Result<usize> {
    prune_broken_md_items(commands_dir)
}

/// Path to the uninstalled-skills blocklist file, stored alongside the skills dir.
fn blocklist_path(skills_dir: &Path) -> PathBuf {
    let parent = skills_dir.parent().unwrap_or(skills_dir);
    parent.join(".agm_uninstalled")
}

/// Read the blocklist, returning a set of skill names.
pub fn blocklist_read(skills_dir: &Path) -> std::collections::HashSet<String> {
    let path = blocklist_path(skills_dir);
    match fs::read_to_string(&path) {
        Ok(contents) => contents
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect(),
        Err(_) => std::collections::HashSet::new(),
    }
}

/// Blocklist entry of an Item. Skills keep bare names (file format unchanged);
/// agents and commands are prefixed so they never shadow each other.
fn blocklist_key(kind: ItemKind, name: &str) -> String {
    match kind {
        ItemKind::Skill => name.to_string(),
        ItemKind::Agent => format!("agent:{}", name),
        ItemKind::Command => format!("command:{}", name),
    }
}

fn blocklist_write(dir: &Path, set: std::collections::HashSet<String>) -> anyhow::Result<()> {
    let mut sorted: Vec<_> = set.into_iter().collect();
    sorted.sort();
    let content = if sorted.is_empty() {
        String::new()
    } else {
        sorted.join("\n") + "\n"
    };
    let path = blocklist_path(dir);
    fs::write(&path, content)
        .with_context(|| format!("Failed to write blocklist {}", path.display()))
}

/// Add an entry to the blocklist stored next to `dir`.
fn blocklist_add(dir: &Path, key: &str) -> anyhow::Result<()> {
    let mut set = blocklist_read(dir);
    if set.insert(key.to_string()) {
        blocklist_write(dir, set)?;
    }
    Ok(())
}

/// Remove an entry from the blocklist (called on explicit install).
fn blocklist_remove(dir: &Path, key: &str) -> anyhow::Result<()> {
    let mut set = blocklist_read(dir);
    if set.remove(key) {
        blocklist_write(dir, set)?;
    }
    Ok(())
}

pub fn is_url(source: &str) -> bool {
    ["http://", "https://", "ssh://", "git://", "git@"]
        .iter()
        .any(|p| source.starts_with(p))
}

/// Normalise a source argument into a canonical git URL.
///
/// Accepted input forms (all result in a full URL that `git clone` understands):
/// - Full HTTPS:   `https://github.com/user/repo`
/// - Full SSH:     `git@github.com:user/repo.git`
/// - Shorthand:    `user/repo`  →  `https://github.com/user/repo`
/// - Local path:   returned unchanged
pub fn normalize_git_source(source: &str) -> String {
    let s = source.trim();
    // Already a full URL or SSH remote — leave untouched
    if is_url(s) {
        return s.to_string();
    }
    // Shorthand "user/repo": exactly one '/', no spaces, no protocol, no backslash,
    // and neither component starts with '.' or '/'
    let parts: Vec<&str> = s.splitn(3, '/').collect();
    if parts.len() == 2
        && !parts[0].is_empty()
        && !parts[1].is_empty()
        && !parts[0].starts_with('.')
        && !parts[0].starts_with('/')
        && !s.contains(' ')
        && !s.contains('\\')
        && !s.contains(':')
    {
        return format!("https://github.com/{}", s);
    }
    // Local path — return as-is
    s.to_string()
}

/// Derive repo name from URL
pub fn repo_name_from_url(url: &str) -> String {
    // e.g. "https://github.com/user/my-skills.git" → "my-skills"
    url.trim_end_matches('/')
        .rsplit(['/', ':'])
        .next()
        .unwrap_or("repo")
        .trim_end_matches(".git")
        .to_string()
}

/// Normalize a git URL for comparison (strip trailing .git, convert SSH to path form)
fn normalize_git_url(url: &str) -> String {
    let s = url.trim().trim_end_matches('/').trim_end_matches(".git");
    // Convert git@host:user/repo to host/user/repo for comparison
    let rest = if let Some(rest) = s.strip_prefix("git@") {
        rest.replacen(':', "/", 1)
    } else if let Some(rest) = s.split_once("://").map(|(_, r)| r) {
        // Drop scheme and any user@ so https/ssh forms of one repo compare equal.
        rest.split_once('@').map_or(rest, |(_, h)| h).to_string()
    } else {
        s.to_string()
    };
    rest.to_lowercase()
}

/// Git pull all skill source repos (deduplicating by git root), then prune broken links.
/// Installs nothing: Items a pull brings are listed as new by `scan_all_sources`.
/// Reports progress through a callback.
/// Used by the TUI for non-blocking background updates.
pub fn update_all_with_progress<F>(
    skills_dir: &Path,
    agents_dir: &Path,
    commands_dir: &Path,
    source_dir: &Path,
    mut on_progress: F,
) where
    F: FnMut(UpdateProgress),
{
    // Collect git roots from source_dir (skip local/ and agm_tools/)
    let mut git_roots = std::collections::HashSet::new();
    if source_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(source_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name == "local" || name == "agm_tools" {
                    continue;
                }
                if path.is_dir() && path.join(".git").exists() {
                    git_roots.insert(path);
                }
            }
        }
    }

    let total = git_roots.len();
    let mut updated = 0;

    if total == 0 {
        on_progress(UpdateProgress::AllDone {
            total: 0,
            updated: 0,
        });
        return;
    }

    // Git pull each repo
    for git_root in &git_roots {
        let repo_name = git_root
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();

        on_progress(UpdateProgress::RepoStart {
            name: repo_name.clone(),
        });

        let links = FileLinks::note([git_root.clone()], agents_dir, commands_dir);
        let result = std::process::Command::new("git")
            .args(["pull"])
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(std::process::Stdio::null())
            .current_dir(git_root)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .output();

        if let Err(e) = links.restore() {
            on_progress(UpdateProgress::RepoComplete {
                name: repo_name,
                success: false,
                message: format!("Failed: {:#}", e),
            });
            continue;
        }
        match result {
            Ok(output) if output.status.success() => {
                let msg = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let message = if msg.contains("Already up to date") {
                    "Already up to date".to_string()
                } else {
                    "Updated".to_string()
                };
                on_progress(UpdateProgress::RepoComplete {
                    name: repo_name,
                    success: true,
                    message,
                });
                updated += 1;
            }
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                on_progress(UpdateProgress::RepoComplete {
                    name: repo_name,
                    success: false,
                    message: format!("Failed: {}", stderr),
                });
            }
            Err(e) => {
                on_progress(UpdateProgress::RepoComplete {
                    name: repo_name,
                    success: false,
                    message: format!("Error: {}", e),
                });
            }
        }
    }

    // Prune broken links (silently — TUI will show in log if needed)
    let _ = prune_broken_skills(skills_dir);
    let _ = prune_broken_agents(agents_dir);
    let _ = prune_broken_commands(commands_dir);

    on_progress(UpdateProgress::AllDone { total, updated });
}

/// The git remote URL of a repo source, as the user typed it: `git remote get-url` would apply
/// `insteadOf` rules. Runs `git`, so call it only when the URL is needed.
pub fn repo_url(path: &Path) -> Option<String> {
    std::process::Command::new("git")
        .args(["config", "--get", "remote.origin.url"])
        .current_dir(path)
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                String::from_utf8(o.stdout)
                    .ok()
                    .map(|s| s.trim().to_string())
            } else {
                None
            }
        })
}

/// Check the install status of a skill by examining the agm skills directory.
fn check_install_status(name: &str, source_path: &Path, skills_dir: &Path) -> SkillInstallStatus {
    let link_path = skills_dir.join(name);
    if link_path.symlink_metadata().is_err() {
        return SkillInstallStatus::NotInstalled;
    }
    if link_points_to(&link_path, source_path, true) {
        return SkillInstallStatus::Installed;
    }
    SkillInstallStatus::Conflict
}

/// Scan the source directory and return all sources grouped with their skills/agents and install status.
/// Gracefully returns empty Vec if source_dir doesn't exist.
pub fn scan_all_sources(
    source_dir: &Path,
    skills_dir: &Path,
    agents_dir: &Path,
    commands_dir: &Path,
) -> Vec<SourceGroup> {
    let Ok(entries) = fs::read_dir(source_dir) else {
        return vec![];
    };
    // Read once: every item is checked against it. Each central directory may have its own.
    let declined = [skills_dir, agents_dir, commands_dir].map(blocklist_read);
    let info = |item: ItemKind, name: String, path: PathBuf, repo: bool| {
        let (install_status, preload_chars, declined) = match item {
            ItemKind::Skill => (
                check_install_status(&name, &path, skills_dir),
                skill_preload_chars(&path),
                &declined[0],
            ),
            ItemKind::Agent => (
                check_md_install_status(&name, &path, agents_dir),
                file_char_count(&path),
                &declined[1],
            ),
            ItemKind::Command => (
                check_md_install_status(&name, &path, commands_dir),
                file_char_count(&path),
                &declined[2],
            ),
        };
        ItemInfo {
            is_new: repo
                && install_status == SkillInstallStatus::NotInstalled
                && !declined.contains(&blocklist_key(item, &name)),
            name,
            source_path: path,
            install_status,
            preload_chars,
        }
    };
    let infos = |item: ItemKind, found: Vec<(String, PathBuf)>, kind: &SourceKind| {
        let repo = matches!(kind, SourceKind::Repo);
        found
            .into_iter()
            .map(|(name, path)| info(item, name, path, repo))
            .collect()
    };
    let build = |name: String, kind: SourceKind, path: PathBuf| SourceGroup {
        skills: infos(ItemKind::Skill, scan_skills(&path), &kind),
        agents: infos(ItemKind::Agent, scan_agents(&path), &kind),
        commands: infos(ItemKind::Command, scan_commands(&path), &kind),
        name,
        kind,
        path,
    };
    // Directories directly under `dir`, with their names.
    let subdirs = |dir: &Path| -> Vec<(String, PathBuf)> {
        fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .filter_map(|p| Some((p.file_name()?.to_str()?.to_string(), p)))
            .collect()
    };

    let mut groups = Vec::new();
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(dir_name) = path.file_name().and_then(|n| n.to_str()).map(String::from) else {
            continue;
        };
        match dir_name.as_str() {
            "local" => {
                for (name, sub) in subdirs(&path) {
                    groups.push(build(name, SourceKind::Local, sub));
                }
            }
            "agm_tools" => {
                for (tool, sub) in subdirs(&path) {
                    groups.push(build(
                        format!("agm_tools/{}", tool),
                        SourceKind::Migrated { tool },
                        sub,
                    ));
                }
            }
            _ => {
                groups.push(build(dir_name, SourceKind::Repo, path));
            }
        }
    }

    groups.sort_by(|a, b| a.name.cmp(&b.name));
    groups
}

/// Copy a local directory into source_dir/local/{name}/ and return the list of skills found.
/// Scans BEFORE copying — errors if no skills found. Original directory preserved.
/// Progress is reported via `on_progress` callback.
pub fn add_local_copy(
    source: &Path,
    source_dir: &Path,
    target_name: Option<&str>,
    mut on_progress: impl FnMut(CloneProgress),
) -> anyhow::Result<(PathBuf, Vec<(String, PathBuf)>)> {
    if !source.exists() {
        anyhow::bail!("Source path does not exist: {}", source.display());
    }

    let pre_skills = scan_skills(source);
    if pre_skills.is_empty() && scan_agents(source).is_empty() && scan_commands(source).is_empty() {
        anyhow::bail!(
            "No skills, agents or commands found at {}. A skill must contain a SKILL.md file.",
            source.display()
        );
    }

    let name = match target_name {
        Some(n) => {
            validate_source_name(n)?;
            n.to_string()
        }
        None => source
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unnamed")
            .to_string(),
    };
    validate_source_name(&name)?;

    let dest = source_dir.join("local").join(&name);
    if dest.exists() {
        anyhow::bail!(
            "Source '{}' already exists at {}. Remove it first or choose a different name.",
            name,
            contract_tilde(&dest)
        );
    }

    if let (Ok(store), Ok(src)) = (fs::canonicalize(source_dir), fs::canonicalize(source)) {
        if store.starts_with(&src) {
            anyhow::bail!(
                "{} contains AGM's source directory ({}), so it cannot be copied into it",
                source.display(),
                contract_tilde(source_dir)
            );
        }
    }

    on_progress(CloneProgress::Start {
        name: name.clone(),
        url: source.display().to_string(),
        action: CloneAction::Clone,
    });

    fs::create_dir_all(dest.parent().unwrap())?;
    if let Err(e) = copy_dir_recursive(source, &dest, &mut Vec::new()) {
        // `dest` did not exist before, so this removes only the partial copy.
        if let Err(re) = fs::remove_dir_all(&dest) {
            return Err(e.context(format!(
                "Partial copy left at {} ({})",
                contract_tilde(&dest),
                re
            )));
        }
        return Err(e);
    }

    on_progress(CloneProgress::Done {
        name: name.clone(),
        success: true,
        message: format!("Copied to {}", contract_tilde(&dest)),
    });

    let skills = scan_skills(&dest);
    Ok((dest, skills))
}

/// Clone a git repo (or pull if it already exists) into source_dir/{repo_name}/.
/// Returns the repo path and list of skills found. Does NOT install skills.
/// Progress is reported via `on_progress` callback; git stdio is piped (not inherited).
pub fn clone_or_pull(
    url: &str,
    source_dir: &Path,
    target_name: Option<&str>,
    mut on_progress: impl FnMut(CloneProgress),
) -> anyhow::Result<(PathBuf, Vec<(String, PathBuf)>)> {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::thread;

    let name = match target_name {
        Some(n) => {
            validate_source_name(n)?;
            n.to_string()
        }
        None => {
            let n = repo_name_from_url(url);
            validate_source_name(&n)
                .with_context(|| format!("cannot derive a source name from '{}'", url))?;
            n
        }
    };
    let repo_path = source_dir.join(&name);

    let action = if repo_path.is_dir() {
        let existing_url = repo_url(&repo_path);
        if let Some(ref existing) = existing_url {
            if normalize_git_url(existing) != normalize_git_url(url) {
                anyhow::bail!(
                    "Directory '{}' already exists but belongs to a different repo ({}).\n\
                     Remove it manually or use a different URL.",
                    name,
                    existing
                );
            }
        }
        CloneAction::Pull
    } else {
        fs::create_dir_all(source_dir)?;
        CloneAction::Clone
    };

    on_progress(CloneProgress::Start {
        name: name.clone(),
        url: url.to_string(),
        action,
    });

    let mut cmd = Command::new("git");
    match action {
        CloneAction::Pull => {
            cmd.args(["pull"]).current_dir(&repo_path);
        }
        CloneAction::Clone => {
            // Shallow clone: only the latest commit. Avoids pulling huge
            // history for large source repos. `git pull` still works on updates.
            cmd.args([
                "clone",
                "--depth",
                "1",
                url,
                &repo_path.display().to_string(),
            ]);
        }
    }
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd.spawn().context("failed to spawn git")?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    let (tx, rx) = mpsc::channel::<(bool, String)>();
    let tx_err = tx.clone();
    let t_out = thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let _ = tx.send((false, line));
        }
    });
    let t_err = thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            let _ = tx_err.send((true, line));
        }
    });

    // Drain the channel while readers + git are still running.
    // rx.iter() blocks until both senders (t_out, t_err) are dropped,
    // which happens when both reader threads finish — i.e. when git's
    // stdout/stderr both close (typically when the child exits).
    for (is_err, line) in rx.iter() {
        on_progress(CloneProgress::GitLine { line, is_err });
    }
    let _ = t_out.join();
    let _ = t_err.join();
    let status = child.wait().context("git wait failed")?;

    let (success, message) = if status.success() {
        (
            true,
            match action {
                CloneAction::Pull => "Updated".to_string(),
                CloneAction::Clone => "Cloned".to_string(),
            },
        )
    } else {
        (
            false,
            format!(
                "git {} exited with {}",
                match action {
                    CloneAction::Pull => "pull",
                    CloneAction::Clone => "clone",
                },
                status
            ),
        )
    };

    on_progress(CloneProgress::Done {
        name: name.clone(),
        success,
        message: message.clone(),
    });

    if !success {
        anyhow::bail!("{}", message);
    }

    let skills = scan_skills(&repo_path);
    if skills.is_empty()
        && scan_agents(&repo_path).is_empty()
        && scan_commands(&repo_path).is_empty()
    {
        let mut note = "";
        if action == CloneAction::Clone {
            let _ = fs::remove_dir_all(&repo_path);
            note = " Clone removed.";
        }
        anyhow::bail!("No skills, agents or commands found in {}.{}", url, note);
    }
    Ok((repo_path, skills))
}

/// Delete a source: remove all its agm symlinks (skills + agents) and delete the source directory.
pub fn delete_source(
    group: &SourceGroup,
    skills_dir: &Path,
    agents_dir: &Path,
    commands_dir: &Path,
) -> anyhow::Result<()> {
    // Remove all agm symlinks for this source's skills
    for skill in &group.skills {
        if skill.install_status == SkillInstallStatus::Installed {
            unlink_skill(&skill.name, skills_dir)?;
        }
    }

    // Remove all agm symlinks for this source's agents
    for agent in &group.agents {
        if agent.install_status == SkillInstallStatus::Installed {
            unlink_agent(&agent.name, agents_dir)?;
        }
    }

    // Remove all agm symlinks for this source's commands
    for command in &group.commands {
        if command.install_status == SkillInstallStatus::Installed {
            unlink_command(&command.name, commands_dir)?;
        }
    }

    // Delete the source directory
    if group.path.exists() {
        fs::remove_dir_all(&group.path)
            .with_context(|| format!("Failed to delete source: {}", group.path.display()))?;
    }

    Ok(())
}

/// Recursively copy a directory tree. Preserves regular files and subdirectories.
/// `parents` holds the real paths of the directories being copied, to stop at a link loop.
fn copy_dir_recursive(src: &Path, dst: &Path, parents: &mut Vec<PathBuf>) -> anyhow::Result<()> {
    let failed = || format!("Failed to copy {}", src.display());
    let real = fs::canonicalize(src).with_context(failed)?;
    if parents.contains(&real) {
        anyhow::bail!("{} links back to a directory above it", src.display());
    }
    parents.push(real);
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src).with_context(failed)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path, parents)?;
        } else {
            fs::copy(&src_path, &dst_path)
                .with_context(|| format!("Failed to copy {}", src_path.display()))?;
        }
    }
    parents.pop();
    Ok(())
}

/// Remove a tool's directory after its recognised items were moved out.
///
/// Anything left behind (unrecognised files, or the tool's own copy of an item that
/// already existed in the store) is user data, so a non-empty directory is renamed to
/// `<dir>.agm-<timestamp>.bak` instead of being deleted, and the fact is reported.
pub fn finish_migration_dir(dir: &Path, msgs: &mut Vec<String>) -> anyhow::Result<()> {
    if dir.symlink_metadata().is_err() {
        return Ok(());
    }
    if fs::remove_dir(dir).is_ok() {
        return Ok(());
    }
    let ts = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let base = dir.as_os_str().to_owned();
    let mut backup = PathBuf::new();
    for n in 0.. {
        let mut name = base.clone();
        name.push(format!(".agm-{}", ts));
        if n > 0 {
            name.push(format!("-{}", n));
        }
        name.push(".bak");
        backup = PathBuf::from(name);
        if backup.symlink_metadata().is_err() {
            break;
        }
    }
    fs::rename(dir, &backup)
        .with_context(|| format!("Failed to back up leftover files in {}", dir.display()))?;
    msgs.push(format!(
        "  kept unrecognised files from {} in {}",
        contract_tilde(dir),
        contract_tilde(&backup)
    ));
    Ok(())
}

/// Do `a` and `b` (files, or directory trees with links followed) hold the same content?
/// Anything that cannot be read counts as different, so it is never taken for a copy.
fn same_content(a: &Path, b: &Path) -> bool {
    same_content_depth(a, b, 0)
}

fn same_content_depth(a: &Path, b: &Path, depth: usize) -> bool {
    // Guards against symlink cycles.
    if depth > 32 {
        return false;
    }
    let (Ok(ma), Ok(mb)) = (fs::metadata(a), fs::metadata(b)) else {
        return false;
    };
    if ma.is_file() && mb.is_file() {
        return ma.len() == mb.len()
            && matches!((fs::read(a), fs::read(b)), (Ok(x), Ok(y)) if x == y);
    }
    if !ma.is_dir() || !mb.is_dir() {
        return false;
    }
    let names = |dir: &Path| -> Option<std::collections::BTreeSet<_>> {
        fs::read_dir(dir)
            .ok()?
            .map(|e| e.ok().map(|e| e.file_name()))
            .collect()
    };
    let (Some(na), Some(mut nb)) = (names(a), names(b)) else {
        return false;
    };
    // Unlink copies skip broken links (`copy_dir_resolved`), so the store may have extra ones.
    nb.retain(|n| na.contains(n) || b.join(n).exists());
    na == nb
        && na
            .iter()
            .all(|n| same_content_depth(&a.join(n), &b.join(n), depth + 1))
}

/// Remove a tool's item whose content the store already has. Only a link, or a copy that
/// really lives in the tool's directory (`root`, canonical), is removed; an item reached
/// through a linked parent directory belongs to someone else and stays.
fn drop_store_copy(item: &Path, root: &Path) -> std::io::Result<()> {
    if is_link(item) {
        platform::remove_link(item)
    } else if !fs::canonicalize(item)?.starts_with(root) {
        Ok(())
    } else if item.is_dir() {
        fs::remove_dir_all(item)
    } else {
        fs::remove_file(item)
    }
}

fn is_link(path: &Path) -> bool {
    platform::is_dir_link(path) || path.symlink_metadata().is_ok_and(|m| m.is_symlink())
}

/// Put a tool's item at `dest` in the store. `root` is the tool's directory (canonical).
/// An item that really lives outside `root` is linked, never moved: it is not the tool's to
/// move, and a relative link would dangle at its new place. A link to something inside `root`
/// is replaced by a copy, because its target is about to move too.
fn move_into_store(item: &Path, dest: &Path, root: &Path) -> anyhow::Result<()> {
    if is_link(dest) && !dest.exists() {
        platform::remove_link(dest)?;
    }
    let real = fs::canonicalize(item)?;
    let linked = is_link(item);
    if !real.starts_with(root) {
        if real.is_dir() {
            platform::link_dir(&real, dest)?;
        } else {
            platform::link_file(&real, dest)?;
        }
    } else if !linked {
        fs::rename(item, dest)?;
    } else if real.is_dir() {
        copy_dir_resolved(&real, dest)?;
    } else {
        fs::copy(&real, dest)?;
    }
    if linked {
        platform::remove_link(item)?;
    }
    Ok(())
}

/// Make the links inside a skill survive its move into the store. A relative link that leaves
/// the skill would resolve from the new place: it becomes a copy when its target is in the
/// tool's directory (`root`, canonical), which is about to move too, or else an absolute link.
fn detach_outer_links(item: &Path, root: &Path, msgs: &mut Vec<String>) -> anyhow::Result<()> {
    let item = fs::canonicalize(item)?;
    let mut dirs = vec![item.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            if !is_link(&path) {
                if path.is_dir() {
                    dirs.push(path);
                }
                continue;
            }
            let Ok(real) = fs::canonicalize(&path) else {
                continue; // already broken
            };
            let in_root = real.starts_with(root);
            let relative = fs::read_link(&path).is_ok_and(|t| t.is_relative());
            if real.starts_with(&item) || !(in_root || relative) {
                continue;
            }
            if item.starts_with(&real) {
                msgs.push(format!(
                    "  {} links to a directory above the skill, left as it is",
                    contract_tilde(&path)
                ));
                continue;
            }
            let mut tmp = path.clone().into_os_string();
            tmp.push(".agm-tmp");
            let tmp = PathBuf::from(tmp);
            let made = match (in_root, real.is_dir()) {
                (true, true) => copy_dir_recursive(&real, &tmp, &mut Vec::new()),
                (true, false) => fs::copy(&real, &tmp).map(|_| ()).map_err(Into::into),
                (false, true) => platform::link_dir(&real, &tmp).map_err(Into::into),
                (false, false) => platform::link_file(&real, &tmp).map_err(Into::into),
            };
            if let Err(e) = made {
                // Not worth failing the whole migration: say so and leave the link.
                let _ = fs::remove_dir_all(&tmp).or_else(|_| fs::remove_file(&tmp));
                msgs.push(format!(
                    "  {} will not work after the move: {:#}",
                    contract_tilde(&path),
                    e
                ));
                continue;
            }
            platform::remove_link(&path)?;
            fs::rename(&tmp, &path)?;
        }
    }
    Ok(())
}

/// Migrate a tool's skills directory to the agm store (TUI-safe).
/// Moves skills from `skills_link` into `tool_skills_target` (under source_dir/agm_tools/{tool}/),
/// then creates agm links pointing to the migrated locations.
/// Returns the count and human-readable messages instead of printing.
pub fn migrate_tool_dir_quiet(
    skills_link: &Path,
    tool_skills_target: &Path,
    agm_skills: &Path,
    tool_key: &str,
) -> anyhow::Result<(usize, Vec<String>)> {
    use anyhow::Context;

    let mut msgs = Vec::new();
    fs::create_dir_all(tool_skills_target)?;
    fs::create_dir_all(agm_skills)?;

    let mut discovered = scan_skills(skills_link);
    // Links first, while the items they may point at are still in place.
    discovered.sort_by_key(|(_, path)| !is_link(path));
    let root = fs::canonicalize(skills_link)?;
    let mut migrated = 0;

    // Before anything moves: skills may link to each other.
    for (name, path) in &discovered {
        if fs::canonicalize(path)?.starts_with(&root) {
            detach_outer_links(path, &root, &mut msgs)
                .with_context(|| format!("Failed to prepare skill '{}'", name))?;
        }
    }

    for (name, skill_path) in &discovered {
        if same_content(skill_path, &agm_skills.join(name)) {
            msgs.push(format!("  skill '{}' already in agm, unchanged", name));
            drop_store_copy(skill_path, &root)
                .with_context(|| format!("Failed to remove the copy of skill '{}'", name))?;
            continue;
        }
        let effective_name = if !agm_skills.join(name).exists() {
            name.clone()
        } else {
            let prefixed = format!("{}_{}", tool_key, name);
            msgs.push(format!(
                "  skill '{}' already in agm, renaming to '{}'",
                name, prefixed
            ));
            prefixed
        };

        let dest = tool_skills_target.join(&effective_name);
        let link = agm_skills.join(&effective_name);

        if dest.exists() {
            msgs.push(format!("  {} already in store, re-linking", effective_name));
        } else {
            move_into_store(skill_path, &dest, &root)
                .with_context(|| format!("Failed to move skill '{}' to store", effective_name))?;
        }

        if link.symlink_metadata().is_ok() {
            let already_ok = platform::read_dir_link_target(&link)
                .and_then(|t| fs::canonicalize(&t).ok())
                .zip(fs::canonicalize(&dest).ok())
                .map(|(a, b)| a == b)
                .unwrap_or(false);
            if already_ok {
                msgs.push(format!("  {} already linked", effective_name));
                migrated += 1;
                continue;
            }
            platform::remove_link(&link)?;
        }

        platform::link_dir(&dest, &link)
            .with_context(|| format!("Failed to link skill '{}' into agm", effective_name))?;

        msgs.push(format!("  {} → {}", effective_name, contract_tilde(&dest)));
        migrated += 1;
    }

    finish_migration_dir(skills_link, &mut msgs)?;

    Ok((migrated, msgs))
}

/// Migrate a tool's agents directory to the agm store (TUI-safe).
/// Moves .md files from `agents_link` into `tool_agents_target` (under
/// source_dir/agm_tools/{tool}/agents/), then creates file links in `agm_agents`.
pub fn migrate_agents_dir_quiet(
    agents_link: &Path,
    tool_agents_target: &Path,
    agm_agents: &Path,
    tool_key: &str,
    prompt_filename: &str,
) -> anyhow::Result<(usize, Vec<String>)> {
    migrate_md_dir_quiet(
        FileItemKind::Agent,
        agents_link,
        tool_agents_target,
        agm_agents,
        tool_key,
        prompt_filename,
    )
}

fn migrate_md_dir_quiet(
    kind: FileItemKind,
    agents_link: &Path,
    tool_agents_target: &Path,
    agm_agents: &Path,
    tool_key: &str,
    prompt_filename: &str,
) -> anyhow::Result<(usize, Vec<String>)> {
    use anyhow::Context;

    let mut msgs = Vec::new();
    fs::create_dir_all(tool_agents_target)?;
    fs::create_dir_all(agm_agents)?;

    let root = fs::canonicalize(agents_link)?;
    let mut migrated = 0;
    let mut entries: Vec<_> = fs::read_dir(agents_link)?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let p = e.path();
            if !p.is_file() || p.extension().and_then(|x| x.to_str()) != Some("md") {
                return false;
            }
            let fname = e.file_name().to_string_lossy().to_string();
            // Skip the tool's prompt file and common non-agent files
            prompt_filename.is_empty() || fname != prompt_filename
        })
        .collect();
    // Links first, while the items they may point at are still in place.
    entries.sort_by_key(|e| !is_link(&e.path()));

    for entry in &entries {
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy().to_string();
        let src = entry.path();

        if same_content(&src, &agm_agents.join(&name)) {
            msgs.push(format!(
                "  {} '{}' already in agm, unchanged",
                kind.label(),
                name
            ));
            drop_store_copy(&src, &root).with_context(|| {
                format!("Failed to remove the copy of {} '{}'", kind.label(), name)
            })?;
            continue;
        }

        let effective_name = if !agm_agents.join(&name).exists() {
            name.clone()
        } else {
            let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or(&name);
            let prefixed = format!("{}_{}.md", tool_key, stem);
            msgs.push(format!(
                "  {} '{}' already in agm, renaming to '{}'",
                kind.label(),
                name,
                prefixed
            ));
            prefixed
        };

        let dest = tool_agents_target.join(&effective_name);
        let link = agm_agents.join(&effective_name);

        if dest.exists() {
            msgs.push(format!("  {} already in store, re-linking", effective_name));
        } else {
            move_into_store(&src, &dest, &root).with_context(|| {
                format!(
                    "Failed to move {} '{}' to store",
                    kind.label(),
                    effective_name
                )
            })?;
        }

        if link.symlink_metadata().is_ok() {
            let already_ok = platform::same_file(&link, &dest).unwrap_or(false);
            if already_ok {
                msgs.push(format!("  {} already linked", effective_name));
                migrated += 1;
                continue;
            }
            platform::remove_link(&link)?;
        }

        platform::link_file(&dest, &link).with_context(|| {
            format!(
                "Failed to link {} '{}' into agm",
                kind.label(),
                effective_name
            )
        })?;

        msgs.push(format!("  {} → {}", effective_name, contract_tilde(&dest)));
        migrated += 1;
    }

    finish_migration_dir(agents_link, &mut msgs)?;

    Ok((migrated, msgs))
}

/// Migrate a tool's commands directory to the agm store (TUI-safe).
/// Moves .md files from `commands_link` into `tool_commands_target` (under
/// source_dir/agm_tools/{tool}/commands/), then creates file links in `agm_commands`.
pub fn migrate_commands_dir_quiet(
    commands_link: &Path,
    tool_commands_target: &Path,
    agm_commands: &Path,
    tool_key: &str,
    prompt_filename: &str,
) -> anyhow::Result<(usize, Vec<String>)> {
    migrate_md_dir_quiet(
        FileItemKind::Command,
        commands_link,
        tool_commands_target,
        agm_commands,
        tool_key,
        prompt_filename,
    )
}

/// Migrate a tool's real `skills`/`agents`/`commands` directory into the agm store.
/// The single entry point used by both the CLI and the TUI, so the two cannot diverge.
/// `feature` is `"skills"`, `"agents"` or `"commands"`; items land under
/// `source_dir/agm_tools/<tool_key>/` (agents and commands in a subdirectory).
pub fn migrate_feature_dir(
    feature: &str,
    link: &Path,
    source_dir: &Path,
    agm_dir: &Path,
    tool_key: &str,
    prompt_filename: &str,
) -> anyhow::Result<(usize, Vec<String>)> {
    let store = source_dir.join("agm_tools").join(tool_key);
    match feature {
        "skills" => migrate_tool_dir_quiet(link, &store, agm_dir, tool_key),
        "agents" => migrate_agents_dir_quiet(
            link,
            &store.join("agents"),
            agm_dir,
            tool_key,
            prompt_filename,
        ),
        "commands" => migrate_commands_dir_quiet(
            link,
            &store.join("commands"),
            agm_dir,
            tool_key,
            prompt_filename,
        ),
        other => anyhow::bail!("cannot migrate feature '{}'", other),
    }
}

/// Recursively copy a directory, following symlinks so the destination holds real files.
/// Broken links are skipped. Used by `unlink` so a tool keeps working after AGM steps out.
pub fn copy_dir_resolved(src: &Path, dst: &Path) -> anyhow::Result<()> {
    copy_dir_resolved_depth(src, dst, 0)
}

fn copy_dir_resolved_depth(src: &Path, dst: &Path, depth: usize) -> anyhow::Result<()> {
    // Guards against symlink cycles.
    if depth > 32 {
        anyhow::bail!("directory nesting too deep at {}", src.display());
    }
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        // metadata() follows symlinks; Err means a broken link.
        let Ok(meta) = fs::metadata(&src_path) else {
            continue;
        };
        if meta.is_dir() {
            copy_dir_resolved_depth(&src_path, &dst_path, depth + 1)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

/// Count unicode chars in the value of a top-level YAML key inside the slice of
/// frontmatter lines (lines between the two `---` markers, excluding markers).
fn extract_key_value_chars(lines: &[&str], key: &str) -> usize {
    let prefix = format!("{}:", key);
    for (i, line) in lines.iter().enumerate() {
        if !line.starts_with(&prefix) {
            continue;
        }
        let rest = &line[prefix.len()..];
        let rest_trim = rest.trim();
        let modifiers = rest_trim.strip_prefix(['|', '>']);
        if modifiers.is_some_and(|m| m.chars().all(|c| matches!(c, '-' | '+' | '1'..='9'))) {
            // Block scalar (`|`, `>-`, `|2`, …) — collect subsequent indented lines
            let mut acc = String::new();
            for cont in &lines[i + 1..] {
                if cont.trim().is_empty() {
                    if !acc.is_empty() {
                        acc.push('\n');
                    }
                    continue;
                }
                let leading = cont.len() - cont.trim_start().len();
                if leading == 0 {
                    break;
                }
                if !acc.is_empty() {
                    acc.push('\n');
                }
                acc.push_str(cont.trim_start());
            }
            return acc.chars().count();
        }
        // Inline scalar, possibly quoted
        let mut v = rest_trim.to_string();
        if (v.starts_with('"') && v.ends_with('"') && v.len() >= 2)
            || (v.starts_with('\'') && v.ends_with('\'') && v.len() >= 2)
        {
            v = v[1..v.len() - 1].to_string();
        }
        return v.chars().count();
    }
    0
}

/// Compute the preload-char count for a skill: sum of `name` + `description`
/// values in the SKILL.md YAML frontmatter. Returns 0 on any failure.
pub fn skill_preload_chars(skill_path: &Path) -> usize {
    let md = skill_path.join("SKILL.md");
    let content = match fs::read_to_string(&md) {
        Ok(c) => c,
        Err(_) => return 0,
    };
    let mut iter = content.lines();
    let first = match iter.next() {
        Some(l) => l,
        None => return 0,
    };
    if first.trim() != "---" {
        return 0;
    }
    let mut fm_lines: Vec<&str> = Vec::new();
    let mut terminated = false;
    for line in iter.take(200) {
        let t = line.trim();
        if t == "---" || t == "..." {
            terminated = true;
            break;
        }
        fm_lines.push(line);
    }
    if !terminated {
        return 0;
    }
    extract_key_value_chars(&fm_lines, "name") + extract_key_value_chars(&fm_lines, "description")
}

/// Count unicode chars in the whole file. Returns 0 on read error.
pub fn file_char_count(path: &Path) -> usize {
    fs::read_to_string(path)
        .map(|s| s.chars().count())
        .unwrap_or(0)
}

/// Resolve a `<target>` string to exactly one `SourceGroup`.
/// Match priority: (1) exact directory name match; (2) normalized git URL match
/// against repo origins (local sources skipped in step 2).
pub fn resolve_source_target(
    target: &str,
    source_dir: &Path,
    skills_dir: &Path,
    agents_dir: &Path,
    commands_dir: &Path,
) -> anyhow::Result<SourceGroup> {
    let groups = scan_all_sources(source_dir, skills_dir, agents_dir, commands_dir);
    if groups.is_empty() {
        anyhow::bail!("No sources found under {}", contract_tilde(source_dir));
    }

    // Step 1: exact directory-name match.
    let by_name: Vec<&SourceGroup> = groups.iter().filter(|g| g.name == target).collect();
    if by_name.len() == 1 {
        return Ok(by_name[0].clone());
    }
    if by_name.len() > 1 {
        let names: Vec<&str> = by_name.iter().map(|g| g.name.as_str()).collect();
        anyhow::bail!(
            "Ambiguous target '{}'; matches: {}",
            target,
            names.join(", ")
        );
    }

    // Step 2: URL match (Repo only).
    let target_canonical = normalize_git_source(target);
    let target_norm = normalize_git_url(&target_canonical);
    let by_url: Vec<&SourceGroup> = groups
        .iter()
        .filter(|g| {
            matches!(g.kind, SourceKind::Repo)
                && repo_url(&g.path).is_some_and(|u| normalize_git_url(&u) == target_norm)
        })
        .collect();
    if by_url.len() == 1 {
        return Ok(by_url[0].clone());
    }
    if by_url.len() > 1 {
        let names: Vec<&str> = by_url.iter().map(|g| g.name.as_str()).collect();
        anyhow::bail!(
            "Multiple repos match URL '{}'; disambiguate by name: {}",
            target,
            names.join(", ")
        );
    }

    let available: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
    anyhow::bail!(
        "No source matches '{}'. Available: {}",
        target,
        available.join(", ")
    );
}

/// Validate a user-supplied source directory name.
pub fn validate_source_name(name: &str) -> anyhow::Result<()> {
    if name.is_empty() {
        anyhow::bail!("source name must not be empty");
    }
    if name == "." || name == ".." {
        anyhow::bail!("source name must not be '.' or '..'");
    }
    if name.contains('/') || name.contains('\\') {
        anyhow::bail!("source name must not contain '/' or '\\\\'");
    }
    if ["local", "agm_tools"]
        .iter()
        .any(|r| name.eq_ignore_ascii_case(r))
    {
        anyhow::bail!("'{}' is reserved by AGM, choose another source name", name);
    }
    Ok(())
}

#[derive(Debug, Default, Clone)]
pub struct RenameReport {
    pub skills_relinked: usize,
    pub agents_relinked: usize,
    pub commands_relinked: usize,
    pub relink_failures: Vec<String>,
}

pub fn rename_source(
    old: &str,
    new: &str,
    source_dir: &Path,
    skills_dir: &Path,
    agents_dir: &Path,
    commands_dir: &Path,
    mut on_progress: impl FnMut(CloneProgress),
) -> anyhow::Result<RenameReport> {
    validate_source_name(new)?;

    let group = resolve_source_target(old, source_dir, skills_dir, agents_dir, commands_dir)?;

    if matches!(group.kind, SourceKind::Migrated { .. }) {
        anyhow::bail!(
            "Migrated sources cannot be renamed (they belong to tool '{}')",
            group.name
        );
    }

    // Determine old/new paths, including the local/ prefix if applicable.
    let (old_path, new_path) = match &group.kind {
        SourceKind::Local => (
            source_dir.join("local").join(&group.name),
            source_dir.join("local").join(new),
        ),
        _ => (source_dir.join(&group.name), source_dir.join(new)),
    };

    if new_path.exists() {
        anyhow::bail!(
            "Target '{}' already exists at {}",
            new,
            contract_tilde(&new_path)
        );
    }

    on_progress(CloneProgress::Start {
        name: group.name.clone(),
        url: format!("→ {}", new),
        action: CloneAction::Pull,
    });

    // Snapshot installed items by name.
    let installed = |it: &[(String, SkillInstallStatus)]| -> Vec<String> {
        it.iter()
            .filter(|(_, st)| *st == SkillInstallStatus::Installed)
            .map(|(n, _)| n.clone())
            .collect()
    };
    let installed_skills = installed(
        &group
            .skills
            .iter()
            .map(|s| (s.name.clone(), s.install_status))
            .collect::<Vec<_>>(),
    );
    let installed_agents = installed(
        &group
            .agents
            .iter()
            .map(|a| (a.name.clone(), a.install_status))
            .collect::<Vec<_>>(),
    );
    let installed_commands = installed(
        &group
            .commands
            .iter()
            .map(|c| (c.name.clone(), c.install_status))
            .collect::<Vec<_>>(),
    );

    // Rename the directory first: if it fails, nothing else has been touched.
    if let Err(e) = fs::rename(&old_path, &new_path) {
        on_progress(CloneProgress::Done {
            name: group.name.clone(),
            success: false,
            message: format!("rename failed: {}", e),
        });
        anyhow::bail!("rename failed: {}", e);
    }

    // The old links now dangle: remove them (without blocklisting), then re-link
    // from a fresh scan of the renamed directory.
    for n in &installed_skills {
        unlink_skill(n, skills_dir)?;
    }
    for n in &installed_agents {
        unlink_agent(n, agents_dir)?;
    }
    for n in &installed_commands {
        unlink_command(n, commands_dir)?;
    }

    let mut report = RenameReport::default();
    for (n, sp) in &scan_skills(&new_path) {
        if installed_skills.contains(n) {
            match install_skill(n, sp, skills_dir) {
                Ok(()) => report.skills_relinked += 1,
                Err(_) => report.relink_failures.push(format!("skill {}", n)),
            }
        }
    }
    for (n, sp) in &scan_agents(&new_path) {
        if installed_agents.contains(n) {
            match install_agent(n, sp, agents_dir) {
                Ok(()) => report.agents_relinked += 1,
                Err(_) => report.relink_failures.push(format!("agent {}", n)),
            }
        }
    }
    for (n, sp) in &scan_commands(&new_path) {
        if installed_commands.contains(n) {
            match install_command(n, sp, commands_dir) {
                Ok(()) => report.commands_relinked += 1,
                Err(_) => report.relink_failures.push(format!("command {}", n)),
            }
        }
    }

    let mut done_msg = format!(
        "Renamed {} → {}; relinked {} skill(s), {} agent(s), {} command(s)",
        group.name, new, report.skills_relinked, report.agents_relinked, report.commands_relinked
    );
    if !report.relink_failures.is_empty() {
        done_msg.push_str(&format!(
            "; relink failures: {}",
            report.relink_failures.join(", ")
        ));
    }
    on_progress(CloneProgress::Done {
        name: new.to_string(),
        success: true,
        message: done_msg,
    });

    Ok(report)
}

#[cfg(test)]
mod audit_fix_tests {
    use super::*;

    #[test]
    fn repo_name_handles_trailing_slash_and_ssh() {
        assert_eq!(repo_name_from_url("https://github.com/u/repo/"), "repo");
        assert_eq!(repo_name_from_url("git@github.com:u/repo.git"), "repo");
        assert_eq!(repo_name_from_url("https://host/"), "host");
    }

    #[test]
    fn is_url_accepts_more_schemes() {
        assert!(is_url("ssh://git@host/u/r"));
        assert!(is_url("git://host/u/r"));
        assert!(!is_url("./local"));
    }

    #[test]
    fn https_and_ssh_forms_compare_equal() {
        assert_eq!(
            normalize_git_url("https://github.com/U/Repo.git"),
            normalize_git_url("git@github.com:u/repo")
        );
        assert_eq!(
            normalize_git_url("ssh://git@github.com/u/repo"),
            normalize_git_url("https://github.com/u/repo/")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linker;
    use tempfile::TempDir;

    #[test]
    fn test_normalize_git_source_https() {
        assert_eq!(
            normalize_git_source("https://github.com/user/repo"),
            "https://github.com/user/repo"
        );
    }

    #[test]
    fn test_normalize_git_source_ssh() {
        assert_eq!(
            normalize_git_source("git@github.com:user/repo.git"),
            "git@github.com:user/repo.git"
        );
    }

    #[test]
    fn test_normalize_git_source_shorthand() {
        assert_eq!(
            normalize_git_source("superyngo/Wenget"),
            "https://github.com/superyngo/Wenget"
        );
    }

    #[test]
    fn test_normalize_git_source_local_path() {
        assert_eq!(
            normalize_git_source("/home/user/my-skills"),
            "/home/user/my-skills"
        );
        assert_eq!(normalize_git_source("./skills"), "./skills");
        assert_eq!(normalize_git_source("../skills"), "../skills");
    }

    #[test]
    fn test_normalize_git_source_no_false_positive() {
        // Paths with spaces or backslashes are NOT treated as shorthand
        let p = "C:\\Users\\foo\\repo";
        assert_eq!(normalize_git_source(p), p);
    }

    #[test]
    fn test_scan_skills_single() {
        let tmp = TempDir::new().unwrap();
        let skill_dir = tmp.path().join("my-skill");
        fs::create_dir(&skill_dir).unwrap();
        fs::write(skill_dir.join("SKILL.md"), "# Skill").unwrap();

        let skills = scan_skills(&skill_dir);
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].0, "my-skill");
    }

    #[test]
    fn test_scan_skills_multiple() {
        let tmp = TempDir::new().unwrap();
        let repo = tmp.path().join("repo");
        fs::create_dir(&repo).unwrap();

        let skill1 = repo.join("skills/skill1");
        let skill2 = repo.join("skills/skill2");
        fs::create_dir_all(&skill1).unwrap();
        fs::create_dir_all(&skill2).unwrap();
        fs::write(skill1.join("SKILL.md"), "# Skill1").unwrap();
        fs::write(skill2.join("SKILL.md"), "# Skill2").unwrap();

        let skills = scan_skills(&repo);
        assert_eq!(skills.len(), 2);
    }

    #[test]
    fn test_prune_broken_skills() {
        let tmp = TempDir::new().unwrap();
        let skills_dir = tmp.path().join("skills");
        fs::create_dir(&skills_dir).unwrap();

        // Create a valid skill and a broken symlink
        let skill_source = tmp.path().join("real-skill");
        fs::create_dir(&skill_source).unwrap();
        fs::write(skill_source.join("SKILL.md"), "# Skill").unwrap();
        platform::link_dir(&skill_source, &skills_dir.join("real-skill")).unwrap();

        let ghost = tmp.path().join("ghost-skill");
        // On Windows, junctions require existing target, so create then delete
        fs::create_dir(&ghost).unwrap();
        platform::link_dir(&ghost, &skills_dir.join("ghost-skill")).unwrap();
        fs::remove_dir(&ghost).unwrap();

        let removed = prune_broken_skills(&skills_dir).unwrap();
        assert_eq!(removed, 1);
        assert!(skills_dir.join("real-skill").exists());
        assert!(!skills_dir.join("ghost-skill").exists());
    }

    #[test]
    fn test_install_skill() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source/my-skill");
        let skills_dir = dir.path().join("skills");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("SKILL.md"), "# My Skill").unwrap();
        fs::create_dir_all(&skills_dir).unwrap();

        install_skill("my-skill", &source, &skills_dir).unwrap();
        let link = skills_dir.join("my-skill");
        assert!(link.exists());
        assert!(platform::is_dir_link(&link));
    }

    #[test]
    fn test_install_skill_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let source_a = dir.path().join("source-a/my-skill");
        let source_b = dir.path().join("source-b/my-skill");
        let skills_dir = dir.path().join("skills");
        fs::create_dir_all(&source_a).unwrap();
        fs::create_dir_all(&source_b).unwrap();
        fs::write(source_a.join("SKILL.md"), "# A").unwrap();
        fs::write(source_b.join("SKILL.md"), "# B").unwrap();
        fs::create_dir_all(&skills_dir).unwrap();

        install_skill("my-skill", &source_a, &skills_dir).unwrap();
        let result = install_skill("my-skill", &source_b, &skills_dir);
        assert!(result.is_err());
    }

    #[test]
    fn test_uninstall_skill() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source/my-skill");
        let skills_dir = dir.path().join("skills");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("SKILL.md"), "# My Skill").unwrap();
        fs::create_dir_all(&skills_dir).unwrap();

        install_skill("my-skill", &source, &skills_dir).unwrap();
        assert!(skills_dir.join("my-skill").exists());

        uninstall_skill("my-skill", &skills_dir).unwrap();
        assert!(!skills_dir.join("my-skill").exists());
        assert!(source.exists());
    }

    #[test]
    fn test_uninstall_nonexistent() {
        let dir = tempfile::tempdir().unwrap();
        let skills_dir = dir.path().join("skills");
        fs::create_dir_all(&skills_dir).unwrap();
        let result = uninstall_skill("nonexistent", &skills_dir);
        assert!(result.is_ok());
    }

    #[test]
    fn test_scan_all_sources_empty() {
        let dir = tempfile::tempdir().unwrap();
        let source_dir = dir.path().join("source");
        let skills_dir = dir.path().join("skills");
        let agents_dir = dir.path().join("agents");
        let commands_dir = dir.path().join("commands");
        let groups = scan_all_sources(&source_dir, &skills_dir, &agents_dir, &commands_dir);
        assert!(groups.is_empty());
    }

    #[test]
    fn test_scan_all_sources_repo() {
        let dir = tempfile::tempdir().unwrap();
        let source_dir = dir.path().join("source");
        let skills_dir = dir.path().join("skills");
        let agents_dir = dir.path().join("agents");
        let commands_dir = dir.path().join("commands");
        fs::create_dir_all(&skills_dir).unwrap();
        fs::create_dir_all(&agents_dir).unwrap();

        let repo = source_dir.join("my-repo");
        let skill_a = repo.join("skill-a");
        let skill_b = repo.join("skill-b");
        fs::create_dir_all(&skill_a).unwrap();
        fs::create_dir_all(&skill_b).unwrap();
        fs::write(skill_a.join("SKILL.md"), "# A").unwrap();
        fs::write(skill_b.join("SKILL.md"), "# B").unwrap();

        let groups = scan_all_sources(&source_dir, &skills_dir, &agents_dir, &commands_dir);

        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name, "my-repo");
        assert_eq!(groups[0].skills.len(), 2);
        match &groups[0].kind {
            SourceKind::Repo => {
                // URL resolved from git remote; in test env it will be None (no real git repo)
            }
            _ => panic!("Expected Repo"),
        }
        assert!(groups[0]
            .skills
            .iter()
            .all(|s| s.install_status == SkillInstallStatus::NotInstalled));
    }

    #[test]
    fn test_scan_all_sources_local() {
        let dir = tempfile::tempdir().unwrap();
        let source_dir = dir.path().join("source");
        let skills_dir = dir.path().join("skills");
        let agents_dir = dir.path().join("agents");
        let commands_dir = dir.path().join("commands");
        fs::create_dir_all(&skills_dir).unwrap();
        fs::create_dir_all(&agents_dir).unwrap();

        let local = source_dir.join("local").join("my-local");
        let skill = local.join("my-skill");
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "# Local").unwrap();

        let groups = scan_all_sources(&source_dir, &skills_dir, &agents_dir, &commands_dir);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name, "my-local");
        assert!(matches!(groups[0].kind, SourceKind::Local));
    }

    #[test]
    fn test_scan_all_sources_migrated() {
        let dir = tempfile::tempdir().unwrap();
        let source_dir = dir.path().join("source");
        let skills_dir = dir.path().join("skills");
        let agents_dir = dir.path().join("agents");
        let commands_dir = dir.path().join("commands");
        fs::create_dir_all(&skills_dir).unwrap();
        fs::create_dir_all(&agents_dir).unwrap();

        let migrated = source_dir.join("agm_tools").join("claude");
        let skill = migrated.join("my-skill");
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "# Migrated").unwrap();

        let groups = scan_all_sources(&source_dir, &skills_dir, &agents_dir, &commands_dir);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name, "agm_tools/claude");
        match &groups[0].kind {
            SourceKind::Migrated { tool } => assert_eq!(tool, "claude"),
            _ => panic!("Expected Migrated"),
        }
    }

    #[test]
    fn test_scan_all_sources_installed_status() {
        let dir = tempfile::tempdir().unwrap();
        let source_dir = dir.path().join("source");
        let skills_dir = dir.path().join("skills");
        let agents_dir = dir.path().join("agents");
        let commands_dir = dir.path().join("commands");
        fs::create_dir_all(&skills_dir).unwrap();
        fs::create_dir_all(&agents_dir).unwrap();

        let repo = source_dir.join("my-repo");
        let skill_path = repo.join("cool-skill");
        fs::create_dir_all(&skill_path).unwrap();
        fs::write(skill_path.join("SKILL.md"), "# Cool").unwrap();

        install_skill("cool-skill", &skill_path, &skills_dir).unwrap();

        let groups = scan_all_sources(&source_dir, &skills_dir, &agents_dir, &commands_dir);
        assert_eq!(
            groups[0].skills[0].install_status,
            SkillInstallStatus::Installed
        );
    }

    #[test]
    fn test_scan_all_sources_conflict_status() {
        let dir = tempfile::tempdir().unwrap();
        let source_dir = dir.path().join("source");
        let skills_dir = dir.path().join("skills");
        let agents_dir = dir.path().join("agents");
        let commands_dir = dir.path().join("commands");
        fs::create_dir_all(&skills_dir).unwrap();
        fs::create_dir_all(&agents_dir).unwrap();

        let repo_a = source_dir.join("repo-a");
        let skill_a = repo_a.join("common-skill");
        fs::create_dir_all(&skill_a).unwrap();
        fs::write(skill_a.join("SKILL.md"), "# A").unwrap();

        let repo_b = source_dir.join("repo-b");
        let skill_b = repo_b.join("common-skill");
        fs::create_dir_all(&skill_b).unwrap();
        fs::write(skill_b.join("SKILL.md"), "# B").unwrap();

        install_skill("common-skill", &skill_a, &skills_dir).unwrap();

        let groups = scan_all_sources(&source_dir, &skills_dir, &agents_dir, &commands_dir);
        let group_a = groups.iter().find(|g| g.name == "repo-a").unwrap();
        let group_b = groups.iter().find(|g| g.name == "repo-b").unwrap();
        assert_eq!(
            group_a.skills[0].install_status,
            SkillInstallStatus::Installed
        );
        assert_eq!(
            group_b.skills[0].install_status,
            SkillInstallStatus::Conflict
        );
    }

    #[test]
    fn test_add_local_copy() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("original");
        let skill = original.join("my-skill");
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "# Test").unwrap();

        let source_dir = dir.path().join("source");
        fs::create_dir_all(&source_dir).unwrap();

        let (dest, skills) = add_local_copy(&original, &source_dir, None, |_| {}).unwrap();

        // Copied to source_dir/local/{name}
        assert!(dest.starts_with(source_dir.join("local")));
        assert!(dest.exists());
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].0, "my-skill");
        // Original still exists
        assert!(original.exists());
    }

    #[test]
    fn test_add_local_copy_no_skills() {
        let dir = tempfile::tempdir().unwrap();
        let empty = dir.path().join("empty");
        fs::create_dir_all(&empty).unwrap();
        let source_dir = dir.path().join("source");
        fs::create_dir_all(&source_dir).unwrap();

        let result = add_local_copy(&empty, &source_dir, None, |_| {});
        assert!(result.is_err());
        // Should not have created any directory
        assert!(!source_dir.join("local").exists());
    }

    #[test]
    fn test_add_local_copy_already_exists() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("original");
        let skill = original.join("my-skill");
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "# Test").unwrap();

        let source_dir = dir.path().join("source");
        let existing = source_dir.join("local").join("original");
        fs::create_dir_all(&existing).unwrap();

        let result = add_local_copy(&original, &source_dir, None, |_| {});
        assert!(result.is_err()); // Already exists
    }

    #[test]
    fn test_delete_source() {
        let dir = tempfile::tempdir().unwrap();
        let source_dir = dir.path().join("source");
        let skills_dir = dir.path().join("skills");

        // Create a source with 2 skills
        let repo = source_dir.join("my-repo");
        let skill_a = repo.join("skill-a");
        let skill_b = repo.join("skill-b");
        fs::create_dir_all(&skill_a).unwrap();
        fs::create_dir_all(&skill_b).unwrap();
        fs::write(skill_a.join("SKILL.md"), "# A").unwrap();
        fs::write(skill_b.join("SKILL.md"), "# B").unwrap();
        fs::create_dir_all(&skills_dir).unwrap();

        // Install both
        install_skill("skill-a", &skill_a, &skills_dir).unwrap();
        install_skill("skill-b", &skill_b, &skills_dir).unwrap();

        let group = SourceGroup {
            name: "my-repo".to_string(),
            kind: SourceKind::Repo,
            path: repo.clone(),
            skills: vec![
                ItemInfo {
                    name: "skill-a".to_string(),
                    source_path: skill_a,
                    install_status: SkillInstallStatus::Installed,
                    is_new: false,
                    preload_chars: 0,
                },
                ItemInfo {
                    name: "skill-b".to_string(),
                    source_path: skill_b,
                    install_status: SkillInstallStatus::Installed,
                    is_new: false,
                    preload_chars: 0,
                },
            ],
            agents: vec![],
            commands: vec![],
        };

        delete_source(
            &group,
            &skills_dir,
            &dir.path().join("agents"),
            &dir.path().join("commands"),
        )
        .unwrap();

        // agm links removed
        assert!(!skills_dir.join("skill-a").exists());
        assert!(!skills_dir.join("skill-b").exists());
        // Source directory removed
        assert!(!repo.exists());
    }

    #[test]
    fn installed_agents_and_commands_are_recognised_and_removed_with_their_source() {
        let dir = tempfile::tempdir().unwrap();
        let source_dir = dir.path().join("source");
        let store = |n: &str| dir.path().join(n);
        let (skills, agents, commands) = (store("skills"), store("agents"), store("commands"));
        let agent = source_dir.join("repo/agents/helper.md");
        let command = source_dir.join("repo/commands/deploy.md");
        for p in [&agent, &command] {
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, "# body").unwrap();
        }
        install_agent("helper", &agent, &agents).unwrap();
        install_command("deploy", &command, &commands).unwrap();

        let groups = scan_all_sources(&source_dir, &skills, &agents, &commands);
        let group = groups.iter().find(|g| g.name == "repo").unwrap();
        assert_eq!(
            group.agents[0].install_status,
            SkillInstallStatus::Installed
        );
        assert_eq!(
            group.commands[0].install_status,
            SkillInstallStatus::Installed
        );

        delete_source(group, &skills, &agents, &commands).unwrap();
        assert!(agents.join("helper.md").symlink_metadata().is_err());
        assert!(commands.join("deploy.md").symlink_metadata().is_err());
    }

    #[test]
    fn a_different_file_with_the_same_name_is_a_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source.md");
        let agents = dir.path().join("agents");
        fs::create_dir(&agents).unwrap();
        fs::write(&source, "same").unwrap();
        fs::write(agents.join("helper.md"), "same").unwrap();
        assert_eq!(
            check_md_install_status("helper", &source, &agents),
            SkillInstallStatus::Conflict
        );
    }

    #[test]
    fn test_scan_agents() {
        let tmp = TempDir::new().unwrap();
        let repo = tmp.path().join("my-repo");
        let agents = repo.join("agents");
        fs::create_dir_all(&agents).unwrap();
        fs::write(agents.join("helper.md"), "# Helper").unwrap();
        fs::write(agents.join("reviewer.md"), "# Reviewer").unwrap();
        fs::write(agents.join("README.txt"), "not an agent").unwrap();

        let found = scan_agents(&repo);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].0, "helper");
        assert_eq!(found[1].0, "reviewer");
    }

    #[test]
    fn test_scan_agents_no_dir() {
        let tmp = TempDir::new().unwrap();
        let found = scan_agents(tmp.path());
        assert!(found.is_empty());
    }

    #[test]
    fn test_install_agent() {
        let dir = TempDir::new().unwrap();
        let source = dir.path().join("source/agents/helper.md");
        let agents_dir = dir.path().join("agents");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "# Helper Agent").unwrap();
        fs::create_dir_all(&agents_dir).unwrap();

        install_agent("helper", &source, &agents_dir).unwrap();
        let link = agents_dir.join("helper.md");
        assert!(link.exists());
        assert_eq!(fs::read_to_string(&link).unwrap(), "# Helper Agent");
    }

    #[test]
    fn test_install_agent_conflict() {
        let dir = TempDir::new().unwrap();
        let source_a = dir.path().join("a/agents/helper.md");
        let source_b = dir.path().join("b/agents/helper.md");
        let agents_dir = dir.path().join("agents");
        fs::create_dir_all(source_a.parent().unwrap()).unwrap();
        fs::create_dir_all(source_b.parent().unwrap()).unwrap();
        fs::write(&source_a, "# A").unwrap();
        fs::write(&source_b, "# B").unwrap();
        fs::create_dir_all(&agents_dir).unwrap();

        install_agent("helper", &source_a, &agents_dir).unwrap();
        let result = install_agent("helper", &source_b, &agents_dir);
        assert!(result.is_err());
    }

    #[test]
    fn test_uninstall_agent() {
        let dir = TempDir::new().unwrap();
        let source = dir.path().join("source/agents/helper.md");
        let agents_dir = dir.path().join("agents");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "# Helper").unwrap();
        fs::create_dir_all(&agents_dir).unwrap();

        install_agent("helper", &source, &agents_dir).unwrap();
        assert!(agents_dir.join("helper.md").exists());

        uninstall_agent("helper", &agents_dir).unwrap();
        assert!(!agents_dir.join("helper.md").exists());
        assert!(source.exists());
    }

    // On Windows, link_file uses hard links which cannot become "broken"
    // when the source is deleted — the data persists through the hard link.
    #[test]
    fn test_prune_broken_agents() {
        if !platform::links_can_dangle() {
            return;
        }
        let tmp = TempDir::new().unwrap();
        let agents_dir = tmp.path().join("agents");
        fs::create_dir(&agents_dir).unwrap();

        // Create a valid agent link
        let real_source = tmp.path().join("real.md");
        fs::write(&real_source, "# Real").unwrap();
        install_agent("real", &real_source, &agents_dir).unwrap();

        // Create a broken agent link
        let ghost = tmp.path().join("ghost.md");
        fs::write(&ghost, "# Ghost").unwrap();
        install_agent("ghost", &ghost, &agents_dir).unwrap();
        fs::remove_file(&ghost).unwrap();

        let removed = prune_broken_agents(&agents_dir).unwrap();
        assert_eq!(removed, 1);
        assert!(agents_dir.join("real.md").exists());
        assert!(!agents_dir.join("ghost.md").exists());
    }

    #[test]
    fn test_scan_all_sources_with_agents() {
        let dir = TempDir::new().unwrap();
        let source_dir = dir.path().join("source");
        let skills_dir = dir.path().join("skills");
        let agents_dir = dir.path().join("agents");
        let commands_dir = dir.path().join("commands");
        fs::create_dir_all(&skills_dir).unwrap();
        fs::create_dir_all(&agents_dir).unwrap();

        let repo = source_dir.join("my-repo");
        let skill = repo.join("my-skill");
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "# Skill").unwrap();

        let agent_dir = repo.join("agents");
        fs::create_dir_all(&agent_dir).unwrap();
        fs::write(agent_dir.join("helper.md"), "# Helper").unwrap();

        let groups = scan_all_sources(&source_dir, &skills_dir, &agents_dir, &commands_dir);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].skills.len(), 1);
        assert_eq!(groups[0].agents.len(), 1);
        assert_eq!(groups[0].agents[0].name, "helper");
    }

    #[test]
    fn test_update_all_with_progress_empty_source() {
        let tmp = tempfile::TempDir::new().unwrap();
        let skills_dir = tmp.path().join("skills");
        let agents_dir = tmp.path().join("agents");
        let commands_dir = tmp.path().join("commands");
        let source_dir = tmp.path().join("source");
        fs::create_dir_all(&skills_dir).unwrap();
        fs::create_dir_all(&agents_dir).unwrap();
        fs::create_dir_all(&source_dir).unwrap();

        let mut events = Vec::new();
        update_all_with_progress(&skills_dir, &agents_dir, &commands_dir, &source_dir, |e| {
            events.push(e);
        });

        assert_eq!(events.len(), 1);
        match &events[0] {
            UpdateProgress::AllDone { total, updated } => {
                assert_eq!(*total, 0);
                assert_eq!(*updated, 0);
            }
            other => panic!("Expected AllDone, got {:?}", other),
        }
    }

    #[test]
    fn test_update_all_with_progress_nonexistent_source() {
        let tmp = tempfile::TempDir::new().unwrap();
        let skills_dir = tmp.path().join("skills");
        let agents_dir = tmp.path().join("agents");
        let commands_dir = tmp.path().join("commands");
        let source_dir = tmp.path().join("nonexistent");
        fs::create_dir_all(&skills_dir).unwrap();
        fs::create_dir_all(&agents_dir).unwrap();
        // source_dir intentionally not created

        let mut events = Vec::new();
        update_all_with_progress(&skills_dir, &agents_dir, &commands_dir, &source_dir, |e| {
            events.push(e);
        });

        assert_eq!(events.len(), 1);
        match &events[0] {
            UpdateProgress::AllDone { total, .. } => assert_eq!(*total, 0),
            other => panic!("Expected AllDone, got {:?}", other),
        }
    }

    // ------------------------------------------------------------------
    // migrate_tool_dir_quiet tests
    // ------------------------------------------------------------------

    #[test]
    fn test_migrate_tool_dir_quiet_basic() {
        let tmp = TempDir::new().unwrap();
        // Tool's local skills dir with 2 skills
        let skills_dir = tmp.path().join("tool_skills");
        let s1 = skills_dir.join("alpha");
        let s2 = skills_dir.join("beta");
        fs::create_dir_all(&s1).unwrap();
        fs::create_dir_all(&s2).unwrap();
        fs::write(s1.join("SKILL.md"), "# alpha").unwrap();
        fs::write(s2.join("SKILL.md"), "# beta").unwrap();

        let store = tmp.path().join("store");
        let agm = tmp.path().join("agm");

        let (count, msgs) = migrate_tool_dir_quiet(&skills_dir, &store, &agm, "test").unwrap();

        assert_eq!(count, 2);
        assert!(!msgs.is_empty());
        // Original dir removed
        assert!(!skills_dir.exists());
        // Items in store
        assert!(store.join("alpha").join("SKILL.md").exists());
        assert!(store.join("beta").join("SKILL.md").exists());
        // Links in agm
        assert!(platform::is_dir_link(&agm.join("alpha")));
        assert!(platform::is_dir_link(&agm.join("beta")));
    }

    #[test]
    fn test_migrate_tool_dir_quiet_conflict_rename() {
        let tmp = TempDir::new().unwrap();
        let skills_dir = tmp.path().join("tool_skills");
        let s1 = skills_dir.join("shared");
        fs::create_dir_all(&s1).unwrap();
        fs::write(s1.join("SKILL.md"), "# shared").unwrap();

        let store = tmp.path().join("store");
        let agm = tmp.path().join("agm");
        // Pre-existing skill with same name in agm
        fs::create_dir_all(agm.join("shared")).unwrap();

        let (count, msgs) = migrate_tool_dir_quiet(&skills_dir, &store, &agm, "mytool").unwrap();

        assert_eq!(count, 1);
        // Should be renamed with tool prefix
        assert!(store.join("mytool_shared").exists());
        assert!(agm.join("mytool_shared").exists());
        // Messages mention the rename
        assert!(msgs.iter().any(|m| m.contains("renaming")));
    }

    #[test]
    fn test_migrate_tool_dir_quiet_empty() {
        let tmp = TempDir::new().unwrap();
        let skills_dir = tmp.path().join("empty_skills");
        fs::create_dir_all(&skills_dir).unwrap();
        // No skills inside

        let store = tmp.path().join("store");
        let agm = tmp.path().join("agm");

        let (count, _msgs) = migrate_tool_dir_quiet(&skills_dir, &store, &agm, "test").unwrap();
        assert_eq!(count, 0);
        // Original dir still removed
        assert!(!skills_dir.exists());
    }

    // ------------------------------------------------------------------
    // migrate_agents_dir_quiet tests
    // ------------------------------------------------------------------

    #[test]
    fn test_migrate_agents_dir_quiet_basic() {
        let tmp = TempDir::new().unwrap();
        let agents_dir = tmp.path().join("tool_agents");
        fs::create_dir_all(&agents_dir).unwrap();
        fs::write(agents_dir.join("helper.md"), "# helper agent").unwrap();
        fs::write(agents_dir.join("reviewer.md"), "# reviewer agent").unwrap();
        fs::write(agents_dir.join("README"), "not an agent").unwrap(); // non-.md file

        let store = tmp.path().join("store_agents");
        let agm = tmp.path().join("agm_agents");

        let (count, msgs) =
            migrate_agents_dir_quiet(&agents_dir, &store, &agm, "test", "").unwrap();

        assert_eq!(count, 2);
        assert!(!msgs.is_empty());
        // Original dir removed
        assert!(!agents_dir.exists());
        // Items in store
        assert!(store.join("helper.md").exists());
        assert!(store.join("reviewer.md").exists());
        // Non-md file not migrated (lost with dir removal — intentional)
        // Links in agm (file links)
        assert!(platform::same_file(&agm.join("helper.md"), &store.join("helper.md")).unwrap());
        assert!(platform::same_file(&agm.join("reviewer.md"), &store.join("reviewer.md")).unwrap());
    }

    #[test]
    fn test_migrate_agents_dir_quiet_conflict_rename() {
        let tmp = TempDir::new().unwrap();
        let agents_dir = tmp.path().join("tool_agents");
        fs::create_dir_all(&agents_dir).unwrap();
        fs::write(agents_dir.join("shared.md"), "# shared agent").unwrap();

        let store = tmp.path().join("store_agents");
        let agm = tmp.path().join("agm_agents");
        // Pre-existing agent with same name in agm
        fs::create_dir_all(&agm).unwrap();
        fs::write(agm.join("shared.md"), "# existing agent").unwrap();

        let (count, msgs) =
            migrate_agents_dir_quiet(&agents_dir, &store, &agm, "mytool", "").unwrap();

        assert_eq!(count, 1);
        assert!(store.join("mytool_shared.md").exists());
        assert!(platform::same_file(
            &agm.join("mytool_shared.md"),
            &store.join("mytool_shared.md")
        )
        .unwrap());
        // Original preserved
        assert_eq!(
            fs::read_to_string(agm.join("shared.md")).unwrap(),
            "# existing agent"
        );
        assert!(msgs.iter().any(|m| m.contains("renaming")));
    }

    #[test]
    fn test_migrate_agents_dir_quiet_empty() {
        let tmp = TempDir::new().unwrap();
        let agents_dir = tmp.path().join("empty_agents");
        fs::create_dir_all(&agents_dir).unwrap();

        let store = tmp.path().join("store_agents");
        let agm = tmp.path().join("agm_agents");

        let (count, _msgs) =
            migrate_agents_dir_quiet(&agents_dir, &store, &agm, "test", "").unwrap();
        assert_eq!(count, 0);
        assert!(!agents_dir.exists());
    }

    // ------------------------------------------------------------------
    // Full cycle: migrate → link → unlink → restore
    // ------------------------------------------------------------------

    #[test]
    fn test_skills_full_cycle_migrate_link_unlink_restore() {
        let tmp = TempDir::new().unwrap();
        // Setup: tool has local skills dir with content
        let tool_skills = tmp.path().join("tool_skills");
        let s1 = tool_skills.join("my-skill");
        fs::create_dir_all(&s1).unwrap();
        fs::write(s1.join("SKILL.md"), "# My Skill").unwrap();
        fs::write(s1.join("code.py"), "print('hi')").unwrap();

        let store = tmp.path().join("agm_tools").join("testtool");
        let agm = tmp.path().join("agm_skills");

        // Step 1: Migrate (simulating handle_blocked_link for skills)
        let (count, _) = migrate_tool_dir_quiet(&tool_skills, &store, &agm, "testtool").unwrap();
        assert_eq!(count, 1);
        assert!(!tool_skills.exists());
        assert!(store.join("my-skill").join("SKILL.md").exists());
        assert!(store.join("my-skill").join("code.py").exists());

        // Step 2: Create link
        linker::create_link_quiet(&tool_skills, &agm, "skills", true).unwrap();
        assert_eq!(
            linker::check_link(&tool_skills, &agm, true),
            linker::LinkStatus::Linked
        );

        // Step 3: Unlink
        linker::remove_link_quiet(&tool_skills, &agm, "skills", true).unwrap();
        assert!(!tool_skills.exists());

        // Step 4: Restore (simulating recover_after_unlink for Skills)
        fs::create_dir_all(&tool_skills).unwrap();
        let mut restored = 0;
        for entry in fs::read_dir(&store).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();
            if !path.is_dir() || !path.join("SKILL.md").exists() {
                continue;
            }
            let dest = tool_skills.join(&name);
            if !dest.exists() {
                fs::rename(&path, &dest).unwrap();
                restored += 1;
            }
        }
        assert_eq!(restored, 1);
        assert!(tool_skills.join("my-skill").join("SKILL.md").exists());
        assert!(tool_skills.join("my-skill").join("code.py").exists());
    }

    #[test]
    fn test_agents_full_cycle_migrate_link_unlink_restore() {
        let tmp = TempDir::new().unwrap();
        // Setup: tool has local agents dir with .md files
        let tool_agents = tmp.path().join("tool_agents");
        fs::create_dir_all(&tool_agents).unwrap();
        fs::write(tool_agents.join("coder.md"), "# Coder Agent").unwrap();
        fs::write(tool_agents.join("tester.md"), "# Tester Agent").unwrap();

        let store_agents = tmp.path().join("agm_tools").join("testtool").join("agents");
        let agm = tmp.path().join("agm_agents");

        // Step 1: Migrate
        let (count, _) =
            migrate_agents_dir_quiet(&tool_agents, &store_agents, &agm, "testtool", "").unwrap();
        assert_eq!(count, 2);
        assert!(!tool_agents.exists());
        assert!(store_agents.join("coder.md").exists());
        assert!(store_agents.join("tester.md").exists());

        // Step 2: Create link
        linker::create_link_quiet(&tool_agents, &agm, "agents", true).unwrap();
        assert_eq!(
            linker::check_link(&tool_agents, &agm, true),
            linker::LinkStatus::Linked
        );

        // Step 3: Unlink
        linker::remove_link_quiet(&tool_agents, &agm, "agents", true).unwrap();
        assert!(!tool_agents.exists());

        // Step 4: Restore (simulating recover_after_unlink for Agents)
        assert!(store_agents.exists());
        fs::rename(&store_agents, &tool_agents).unwrap();
        assert!(tool_agents.join("coder.md").exists());
        assert!(tool_agents.join("tester.md").exists());
        assert_eq!(
            fs::read_to_string(tool_agents.join("coder.md")).unwrap(),
            "# Coder Agent"
        );
    }

    #[test]
    fn test_prompt_full_cycle_backup_link_unlink_restore() {
        let tmp = TempDir::new().unwrap();
        // Setup: tool has a local prompt file
        let prompt_path = tmp.path().join("AGENTS.md");
        fs::write(&prompt_path, "# My Custom Prompt").unwrap();

        let agm_prompt = tmp.path().join("agm").join("MASTER.md");
        fs::create_dir_all(agm_prompt.parent().unwrap()).unwrap();
        fs::write(&agm_prompt, "# agm Prompt").unwrap();

        // Step 1: Backup (with_extension replaces .md, so AGENTS.md → AGENTS.{ts}.bak)
        let backup = prompt_path.with_extension("20990101_120000.bak");
        fs::rename(&prompt_path, &backup).unwrap();
        assert!(!prompt_path.exists());
        assert!(backup.exists());

        // Step 2: Create link
        linker::create_link_quiet(&prompt_path, &agm_prompt, "prompt", false).unwrap();
        assert_eq!(
            linker::check_link(&prompt_path, &agm_prompt, false),
            linker::LinkStatus::Linked
        );
        assert_eq!(fs::read_to_string(&prompt_path).unwrap(), "# agm Prompt");

        // Step 3: Unlink
        linker::remove_link_quiet(&prompt_path, &agm_prompt, "prompt", false).unwrap();
        assert!(!prompt_path.exists());

        // Step 4: Restore (simulating recover_after_unlink for Prompt)
        // Use file_stem to match backup pattern (same logic as tool.rs)
        let stem = "AGENTS";
        let prefix = format!("{}.", stem);
        let parent = tmp.path();
        let mut backups: Vec<_> = fs::read_dir(parent)
            .unwrap()
            .flatten()
            .filter(|e| {
                let n = e.file_name().to_string_lossy().to_string();
                n.starts_with(&prefix) && n.ends_with(".bak")
            })
            .collect();
        backups.sort_by_key(|b| std::cmp::Reverse(b.file_name()));
        assert!(!backups.is_empty());
        let latest = backups.first().unwrap();
        fs::rename(latest.path(), &prompt_path).unwrap();

        // Verify original content restored
        assert!(prompt_path.exists());
        assert_eq!(
            fs::read_to_string(&prompt_path).unwrap(),
            "# My Custom Prompt"
        );
    }

    // ------------------------------------------------------------------
    // Commands tests
    // ------------------------------------------------------------------

    #[test]
    fn test_scan_commands() {
        let tmp = tempfile::tempdir().unwrap();
        let commands_dir = tmp.path().join("commands");
        fs::create_dir_all(&commands_dir).unwrap();
        fs::write(commands_dir.join("fix.md"), "# Fix command").unwrap();
        fs::write(commands_dir.join("review.md"), "# Review command").unwrap();
        fs::write(commands_dir.join("not-a-command.txt"), "ignored").unwrap();

        let result = scan_commands(tmp.path());
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].0, "fix");
        assert_eq!(result[1].0, "review");
    }

    #[test]
    fn test_scan_commands_empty() {
        let tmp = tempfile::tempdir().unwrap();
        let result = scan_commands(tmp.path());
        assert!(result.is_empty());
    }

    #[test]
    fn test_install_uninstall_command() {
        let tmp = tempfile::tempdir().unwrap();
        let source_dir = tmp.path().join("source");
        let agm_dir = tmp.path().join("agm");
        fs::create_dir_all(&source_dir).unwrap();
        fs::create_dir_all(&agm_dir).unwrap();

        let cmd_file = source_dir.join("deploy.md");
        fs::write(&cmd_file, "# Deploy command").unwrap();

        // Install
        install_command("deploy", &cmd_file, &agm_dir).unwrap();
        let link = agm_dir.join("deploy.md");
        assert!(link.symlink_metadata().is_ok());
        assert!(link.exists());

        // Install again (idempotent)
        install_command("deploy", &cmd_file, &agm_dir).unwrap();

        // Uninstall
        uninstall_command("deploy", &agm_dir).unwrap();
        assert!(agm_dir.join("deploy.md").symlink_metadata().is_err());

        // Uninstall again (idempotent)
        uninstall_command("deploy", &agm_dir).unwrap();
    }

    #[test]
    fn test_install_command_conflict() {
        let tmp = tempfile::tempdir().unwrap();
        let source1 = tmp.path().join("source1");
        let source2 = tmp.path().join("source2");
        let agm = tmp.path().join("agm");
        fs::create_dir_all(&source1).unwrap();
        fs::create_dir_all(&source2).unwrap();
        fs::create_dir_all(&agm).unwrap();

        let cmd1 = source1.join("test.md");
        let cmd2 = source2.join("test.md");
        fs::write(&cmd1, "# Command from source 1").unwrap();
        fs::write(&cmd2, "# Command from source 2").unwrap();

        install_command("test", &cmd1, &agm).unwrap();
        let result = install_command("test", &cmd2, &agm);
        assert!(result.is_err());
    }

    #[test]
    fn test_prune_broken_commands() {
        if !platform::links_can_dangle() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source");
        let agm = tmp.path().join("agm");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&agm).unwrap();

        let cmd_file = source.join("ephemeral.md");
        fs::write(&cmd_file, "# Ephemeral").unwrap();

        install_command("ephemeral", &cmd_file, &agm).unwrap();
        assert!(agm.join("ephemeral.md").exists());

        // Remove source — link is now broken
        fs::remove_file(&cmd_file).unwrap();
        assert!(!agm.join("ephemeral.md").exists()); // target gone

        let removed = prune_broken_commands(&agm).unwrap();
        assert_eq!(removed, 1);
        assert!(agm.join("ephemeral.md").symlink_metadata().is_err());
    }

    #[test]
    fn test_migrate_commands_dir_quiet() {
        let tmp = tempfile::tempdir().unwrap();
        let tool_commands = tmp.path().join("tool_commands");
        let store = tmp.path().join("store");
        let agm = tmp.path().join("agm");
        fs::create_dir_all(&tool_commands).unwrap();

        fs::write(tool_commands.join("build.md"), "# Build").unwrap();
        fs::write(tool_commands.join("test.md"), "# Test").unwrap();

        let (count, msgs) =
            migrate_commands_dir_quiet(&tool_commands, &store, &agm, "claude", "").unwrap();
        assert_eq!(count, 2);
        assert!(!msgs.is_empty());

        // Original dir should be removed
        assert!(!tool_commands.exists());

        // Store should have files
        assert!(store.join("build.md").exists());
        assert!(store.join("test.md").exists());

        // agm should have symlinks
        assert!(agm.join("build.md").symlink_metadata().is_ok());
        assert!(agm.join("test.md").symlink_metadata().is_ok());
    }
}

#[cfg(test)]
mod file_links_tests {
    use super::*;

    /// What a pull does to a hardlinked agent: git writes a new file and renames it into place.
    #[test]
    fn a_replaced_source_file_is_linked_again() {
        let tmp = tempfile::tempdir().unwrap();
        let (repo, store) = (tmp.path().join("repo"), tmp.path().join("agents"));
        let other = tmp.path().join("commands");
        fs::create_dir_all(repo.join("agents")).unwrap();
        fs::create_dir_all(&store).unwrap();
        for name in ["changed", "removed", "foreign"] {
            let file = repo.join("agents").join(format!("{name}.md"));
            fs::write(&file, "old").unwrap();
            if name != "foreign" {
                fs::hard_link(&file, store.join(format!("{name}.md"))).unwrap();
            }
        }
        fs::write(store.join("foreign.md"), "mine").unwrap();

        let links = FileLinks::note([repo.clone()], &store, &other);
        fs::write(repo.join("tmp"), "new").unwrap();
        fs::rename(repo.join("tmp"), repo.join("agents/changed.md")).unwrap();
        fs::remove_file(repo.join("agents/removed.md")).unwrap();
        let read = |n: &str| fs::read_to_string(store.join(n)).unwrap();
        assert_eq!(
            read("changed.md"),
            "old",
            "the hardlink must be broken here"
        );

        links.restore().unwrap();

        assert_eq!(read("changed.md"), "new");
        assert!(!store.join("removed.md").exists());
        assert_eq!(read("foreign.md"), "mine");
    }
}

#[cfg(test)]
mod blocklist_rename_tests {
    use super::*;

    #[test]
    fn uninstalled_agent_and_command_are_blocklisted_per_kind() {
        let t = tempfile::tempdir().unwrap();
        let agents = t.path().join("agents");
        let cmds = t.path().join("commands");
        let src = t.path().join("x.md");
        fs::write(&src, "x").unwrap();
        install_agent("x", &src, &agents).unwrap();
        install_command("x", &src, &cmds).unwrap();
        uninstall_agent("x", &agents).unwrap();
        let set = blocklist_read(&agents);
        assert!(set.contains("agent:x"));
        assert!(!set.contains("command:x"));
        assert!(!set.contains("x"));
        // Explicit reinstall clears the entry.
        install_agent("x", &src, &agents).unwrap();
        assert!(!blocklist_read(&agents).contains("agent:x"));
    }

    #[test]
    fn failed_install_keeps_the_blocklist_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let skills = tmp.path().join("skills");
        let source = tmp.path().join("source/foo");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(skills.join("foo")).unwrap();
        blocklist_add(&skills, "foo").unwrap();

        assert!(install_skill("foo", &source, &skills).is_err());
        assert!(blocklist_read(&skills).contains("foo"));

        fs::remove_dir(skills.join("foo")).unwrap();
        install_skill("foo", &source, &skills).unwrap();
        assert!(!blocklist_read(&skills).contains("foo"));
    }

    #[test]
    fn unlink_skill_does_not_blocklist() {
        let t = tempfile::tempdir().unwrap();
        let skills = t.path().join("skills");
        let src = t.path().join("s");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("SKILL.md"), "s").unwrap();
        install_skill("s", &src, &skills).unwrap();
        unlink_skill("s", &skills).unwrap();
        assert!(blocklist_read(&skills).is_empty());
        assert!(skills.join("s").symlink_metadata().is_err());
    }
}
