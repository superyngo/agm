use agm::{config, editor, init, linker, paths, platform, skills, status, tui};

use clap::{CommandFactory, Parser, Subcommand};
use colored::Colorize;
use std::fs;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "agm", about = "AI Agent Manager", disable_version_flag = true)]
struct Cli {
    /// Print version information
    #[arg(short = 'v', long = "version")]
    version: bool,

    /// Override config file path
    #[arg(long, global = true, value_name = "PATH")]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize agm config and agm directories
    Init,
    /// Open the agm config file in $EDITOR (or the platform default)
    Config,
    /// Manage tools, links, and configuration
    Tool {
        #[command(subcommand)]
        action: Option<ToolAction>,
    },
    /// Manage source repos, skills, and agents
    Source {
        #[command(subcommand)]
        action: Option<SourceAction>,
    },
}

#[derive(Subcommand)]
enum ToolAction {
    /// Link all installed tools (non-interactive)
    Link,
    /// Unlink all installed tools (non-interactive)
    Unlink,
    /// Show status table (non-interactive)
    Status,
}

#[derive(Subcommand)]
enum SourceAction {
    /// Add a source (URL or local path)
    Add {
        source: String,
        /// Override target directory name
        #[arg(short = 'n', long)]
        name: Option<String>,
        /// Install every skill, agent and command without prompting
        #[arg(long)]
        all: bool,
    },
    /// Update all source repos (git pull) and list new items
    Update {
        /// Install every new item instead of only listing it
        #[arg(long)]
        all: bool,
    },
    /// List all skills/agents grouped by source
    List,
    /// Delete a source by folder name or repo URL
    Del {
        target: String,
        /// Confirm deleting content migrated from a tool (`agm_tools/<tool>`)
        #[arg(long)]
        yes: bool,
    },
    /// Rename a source folder
    Rename { old: String, new: String },
}

type FoundItem = (skills::ItemKind, String, PathBuf);

/// Split `items` into (install, decline). One item, or `all`, installs without asking;
/// otherwise a MultiSelect dialog decides.
fn select_items(
    items: Vec<FoundItem>,
    all: bool,
) -> anyhow::Result<(Vec<FoundItem>, Vec<FoundItem>)> {
    use anyhow::Context;

    if items.len() <= 1 || all {
        return Ok((items, Vec::new()));
    }

    use dialoguer::{theme::ColorfulTheme, MultiSelect};

    let labels: Vec<String> = items
        .iter()
        .map(|(kind, name, _)| format!("{:<8}{}", kind.label(), name))
        .collect();
    let selected = MultiSelect::with_theme(&ColorfulTheme::default())
        .with_prompt(format!("Select items to install ({} found)", items.len()))
        .items(&labels)
        .defaults(&vec![true; items.len()])
        .interact()
        .context(
            "The source was added but nothing was installed. \
             Choose its items in `agm source`, or use --all to install every item",
        )?;

    let mut index = 0..;
    Ok(items
        .into_iter()
        .partition(|_| index.next().is_some_and(|i| selected.contains(&i))))
}

fn print_clone_progress(evt: &skills::CloneProgress) {
    use skills::CloneProgress::*;
    match evt {
        Start { name, url, action } => {
            let verb = match action {
                skills::CloneAction::Clone => "Cloning",
                skills::CloneAction::Pull => "Updating",
            };
            println!("{} {} from {}...", verb, name, url);
        }
        GitLine { line, is_err } => {
            if *is_err {
                eprintln!("{}", line);
            } else {
                println!("{}", line);
            }
        }
        Done {
            success, message, ..
        } => {
            if *success {
                println!("{} {}", " ok ".green(), message);
            } else {
                println!("{} {}", "fail".red(), message);
            }
        }
    }
}

/// A linkable part of a tool's config: the prompt file or a directory of items.
struct Feature {
    key: &'static str,
    is_dir: bool,
}

const FEATURES: [Feature; 4] = [
    Feature {
        key: "prompt",
        is_dir: false,
    },
    Feature {
        key: "skills",
        is_dir: true,
    },
    Feature {
        key: "agents",
        is_dir: true,
    },
    Feature {
        key: "commands",
        is_dir: true,
    },
];

fn feature_source(config: &config::Config, feature: &Feature) -> std::path::PathBuf {
    let raw = match feature.key {
        "prompt" => &config.agm.prompt_source,
        "skills" => &config.agm.skills_source,
        "agents" => &config.agm.agents_source,
        _ => &config.agm.commands_source,
    };
    paths::expand_tilde(raw)
}

/// Resolve where an existing link points, relative links resolved against its parent.
fn resolved_link_target(link: &std::path::Path) -> Option<std::path::PathBuf> {
    let target = fs::read_link(link).ok()?;
    Some(linker::resolve_link_target(link, target))
}

/// Clear whatever is at `link` so a fresh link can be created, without destroying content:
/// foreign links are replaced, real directories are migrated into the store (leftovers
/// are kept as `.bak`), real prompt files are backed up.
fn prepare_link(
    config: &config::Config,
    key: &str,
    tool: &config::ToolConfig,
    feature: &Feature,
    link: &std::path::Path,
    source: &std::path::Path,
) -> anyhow::Result<()> {
    use anyhow::Context;

    let is_link = platform::is_dir_link(link) || fs::read_link(link).is_ok();
    if is_link {
        let expected = source
            .canonicalize()
            .unwrap_or_else(|_| source.to_path_buf());
        match resolved_link_target(link) {
            Some(actual) if actual == expected => {}
            other => {
                if feature.is_dir {
                    platform::remove_link(link)
                } else {
                    fs::remove_file(link)
                }
                .with_context(|| format!("removing old {} link {}", feature.key, link.display()))?;
                println!(
                    "  {} Removed old {} link{}",
                    " ok ".green(),
                    feature.key,
                    other
                        .map(|t| format!(" (pointed to {})", paths::contract_tilde(&t)))
                        .unwrap_or_default()
                );
            }
        }
        return Ok(());
    }
    if link.symlink_metadata().is_err() {
        return Ok(());
    }

    if !feature.is_dir {
        if platform::same_file(link, source).unwrap_or(false) {
            return Ok(());
        }
        // A prompt that cannot be read (not UTF-8, no permission) is not blank: back it up.
        if fs::read_to_string(link).is_ok_and(|s| s.trim().is_empty()) {
            fs::remove_file(link)?;
        } else {
            let backup = linker::backup_path(link);
            fs::rename(link, &backup)?;
            println!(
                "  {} Backed up prompt to {}",
                " ok ".green(),
                paths::contract_tilde(&backup)
            );
        }
        return Ok(());
    }

    let source_dir = paths::expand_tilde(&config.agm.source_dir);
    let (added, msgs) = skills::migrate_feature_dir(
        feature.key,
        link,
        &source_dir,
        source,
        key,
        &tool.prompt_filename,
    )?;
    for m in &msgs {
        println!("{}", m);
    }
    if added > 0 {
        println!("  {} Migrated {} {}", " ok ".green(), added, feature.key);
    }
    Ok(())
}

fn link_tool(config: &config::Config, key: &str, tool: &config::ToolConfig) -> anyhow::Result<()> {
    let mut missing_prompt = None;
    for feature in &FEATURES {
        if config.agm.is_disabled(feature.key) {
            continue;
        }
        let link = match tool.resolve_link(feature.key) {
            config::LinkPath::Path(p) => p,
            config::LinkPath::NotConfigured => continue,
            config::LinkPath::CollidesWithConfigDir(dir) => {
                println!(
                    "  {} Skipping {}: link path resolves to config_dir ({})",
                    "warn".yellow(),
                    feature.key,
                    paths::contract_tilde(&dir)
                );
                continue;
            }
            config::LinkPath::EscapesConfigDir(dir) => {
                println!(
                    "  {} Skipping {}: relative link path leaves config_dir ({}) via `..`",
                    "warn".yellow(),
                    feature.key,
                    paths::contract_tilde(&dir)
                );
                continue;
            }
        };
        let source = feature_source(config, feature);
        // Leave the tool's prompt alone rather than swap it for a dangling link, and still
        // link the other features before failing.
        if !feature.is_dir && !source.exists() {
            println!(
                "  {} {} not linked: {} does not exist",
                "warn".yellow(),
                feature.key,
                paths::contract_tilde(&source)
            );
            missing_prompt = Some(source);
            continue;
        }
        prepare_link(config, key, tool, feature, &link, &source)?;
        linker::create_link(&link, &source, feature.key, feature.is_dir)?;
    }
    if let Some(source) = missing_prompt {
        anyhow::bail!(
            "central prompt {} does not exist",
            paths::contract_tilde(&source)
        );
    }
    Ok(())
}

/// Run `f` for every installed tool, keep going after a failure, and fail at the end
/// with a summary so one broken tool never leaves the others untouched.
fn for_each_installed_tool(
    config: &config::Config,
    heading: &str,
    f: impl Fn(&str, &config::ToolConfig) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let mut failures = Vec::new();
    for (key, tool) in config.tools.iter().filter(|(_, tc)| tc.is_installed()) {
        println!("\n{}{} ({}):", heading, key, tool.name);
        if let Err(e) = f(key, tool) {
            println!("  {} {:#}", "fail".red(), e);
            failures.push(format!("{}: {:#}", key, e));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        anyhow::bail!(
            "{} tool(s) failed:\n  {}",
            failures.len(),
            failures.join("\n  ")
        )
    }
}

fn link_all(config: &config::Config) -> anyhow::Result<()> {
    let agm_skills = paths::expand_tilde(&config.agm.skills_source);
    let agm_agents = paths::expand_tilde(&config.agm.agents_source);
    let agm_commands = paths::expand_tilde(&config.agm.commands_source);

    // Prune broken links from the agm stores
    for (what, dir, prune) in [
        (
            "skill",
            &agm_skills,
            skills::prune_broken_skills as fn(&std::path::Path) -> anyhow::Result<usize>,
        ),
        ("agent", &agm_agents, skills::prune_broken_agents),
        ("command", &agm_commands, skills::prune_broken_commands),
    ] {
        if dir.is_dir() {
            let pruned = prune(dir)?;
            if pruned > 0 {
                println!(
                    "{} Removed {} broken {} link(s)",
                    "warn".yellow(),
                    pruned,
                    what
                );
            }
        }
    }

    if !config.agm.disabled.is_empty() {
        println!(
            "\n{} Disabled features: {}",
            "note".yellow(),
            config.agm.disabled.join(", ")
        );
    }
    for_each_installed_tool(config, "", |key, tool| link_tool(config, key, tool))
}

fn unlink_tool(config: &config::Config, tool: &config::ToolConfig) -> anyhow::Result<()> {
    for feature in &FEATURES {
        if config.agm.is_disabled(feature.key) {
            continue;
        }
        let link = match tool.resolve_link(feature.key) {
            config::LinkPath::Path(p) => p,
            config::LinkPath::NotConfigured => continue,
            config::LinkPath::CollidesWithConfigDir(dir) => {
                println!(
                    "  {} Skipping {}: link path resolves to config_dir ({})",
                    "warn".yellow(),
                    feature.key,
                    paths::contract_tilde(&dir)
                );
                continue;
            }
            config::LinkPath::EscapesConfigDir(dir) => {
                println!(
                    "  {} Skipping {}: relative link path leaves config_dir ({}) via `..`",
                    "warn".yellow(),
                    feature.key,
                    paths::contract_tilde(&dir)
                );
                continue;
            }
        };
        let source = feature_source(config, feature);
        if linker::remove_link(&link, &source, feature.key, feature.is_dir)?
            && linker::detach_copy(&source, &link, feature.is_dir)?
        {
            println!("  {} {} copied back", " ok ".green(), feature.key);
        }
    }
    Ok(())
}

fn unlink_all(config: &config::Config) -> anyhow::Result<()> {
    for_each_installed_tool(config, "Unlinking ", |_, tool| unlink_tool(config, tool))
}

fn source_add(
    source: &str,
    name: Option<&str>,
    all: bool,
    source_dir: &std::path::Path,
    skills_dir: &std::path::Path,
    agents_dir: &std::path::Path,
    commands_dir: &std::path::Path,
) -> anyhow::Result<()> {
    use skills::ItemKind;

    let normalized = skills::normalize_git_source(source);
    let is_url = skills::is_url(&normalized);
    let (dest, found_skills) = if is_url {
        // The repo may already be there; then this is a pull.
        let links =
            skills::FileLinks::note(skills::source_roots(source_dir), agents_dir, commands_dir);
        let added = skills::clone_or_pull(&normalized, source_dir, name, |evt| {
            print_clone_progress(&evt)
        });
        links.restore()?;
        added?
    } else {
        let source_path = paths::expand_tilde(source);
        println!("Adding {}...", paths::contract_tilde(&source_path));
        skills::add_local_copy(&source_path, source_dir, name, |evt| {
            print_clone_progress(&evt)
        })?
    };

    let of =
        |kind, found: Vec<(String, PathBuf)>| found.into_iter().map(move |(n, p)| (kind, n, p));
    let items = of(ItemKind::Skill, found_skills)
        .chain(of(ItemKind::Agent, skills::scan_agents(&dest)))
        .chain(of(ItemKind::Command, skills::scan_commands(&dest)))
        .collect();
    let dir_of = |kind| match kind {
        ItemKind::Skill => skills_dir,
        ItemKind::Agent => agents_dir,
        ItemKind::Command => commands_dir,
    };
    let (chosen, declined) = select_items(items, all)?;
    let mut counts = [0usize; 3];
    for (kind, name, path) in &chosen {
        if install_and_report(*kind, name, path, dir_of(*kind)) {
            counts[*kind as usize] += 1;
        }
    }
    // Only repo items are ever listed as new, so only those need to be declined.
    if is_url {
        for (kind, name, _) in &declined {
            skills::decline_item(*kind, name, dir_of(*kind))?;
        }
    }
    println!(
        "\n{} skill(s), {} agent(s), {} command(s) installed from {}.",
        counts[0],
        counts[1],
        counts[2],
        paths::contract_tilde(&dest)
    );
    Ok(())
}

/// Install one item and print the result. Returns whether it is installed.
fn install_and_report(
    kind: skills::ItemKind,
    name: &str,
    path: &std::path::Path,
    dir: &std::path::Path,
) -> bool {
    match skills::install_item(kind, name, path, dir) {
        Ok(()) => {
            println!(
                "  {} {} {} → {}",
                " ok ".green(),
                kind.label(),
                name,
                paths::contract_tilde(path)
            );
            true
        }
        Err(e) => {
            println!("  {} {} {}: {}", "warn".yellow(), kind.label(), name, e);
            false
        }
    }
}

fn source_update(
    skills_dir: &std::path::Path,
    agents_dir: &std::path::Path,
    commands_dir: &std::path::Path,
    source_dir: &std::path::Path,
    install_new: bool,
) -> anyhow::Result<()> {
    use skills::UpdateProgress::*;
    let (mut failed, mut all) = (0, 0);
    skills::update_all_with_progress(
        skills_dir,
        agents_dir,
        commands_dir,
        source_dir,
        |p| match p {
            RepoStart { name } => println!("Updating {}...", name),
            RepoComplete {
                name,
                success,
                message,
            } => {
                let tag = if success {
                    " ok ".green()
                } else {
                    "fail".red()
                };
                println!("  {} {}: {}", tag, name, message);
            }
            AllDone { total, updated } => {
                (failed, all) = (total - updated, total);
                println!("\nUpdated {}/{}.", updated, total);
            }
        },
    );

    let groups = skills::scan_all_sources(source_dir, skills_dir, agents_dir, commands_dir);
    let new: Vec<_> = groups
        .iter()
        .flat_map(|g| g.new_items().map(move |(kind, i)| (g, kind, i)))
        .collect();
    if !new.is_empty() && install_new {
        println!("Installing {} new item(s):", new.len());
        for (_, kind, item) in &new {
            let dir = match kind {
                skills::ItemKind::Skill => skills_dir,
                skills::ItemKind::Agent => agents_dir,
                skills::ItemKind::Command => commands_dir,
            };
            install_and_report(*kind, &item.name, &item.source_path, dir);
        }
    } else if !new.is_empty() {
        println!("{} new item(s), not installed:", new.len());
        for (group, kind, item) in &new {
            println!(
                "  {} {:<8}{} ({})",
                "new".cyan(),
                kind.label(),
                item.name,
                group.name
            );
        }
        println!("Choose them in `agm source`, or install all with `agm source update --all`.");
    }
    if failed > 0 {
        anyhow::bail!("{} of {} source(s) failed to update", failed, all);
    }
    Ok(())
}

fn source_list(
    skills_dir: &std::path::Path,
    agents_dir: &std::path::Path,
    commands_dir: &std::path::Path,
    source_dir: &std::path::Path,
) -> anyhow::Result<()> {
    for (what, dir, prune) in [
        (
            "skill",
            skills_dir,
            skills::prune_broken_skills as fn(&std::path::Path) -> anyhow::Result<usize>,
        ),
        ("agent", agents_dir, skills::prune_broken_agents),
        ("command", commands_dir, skills::prune_broken_commands),
    ] {
        let pruned = prune(dir)?;
        if pruned > 0 {
            println!(
                "  {} Removed {} broken {} link(s)",
                "warn".yellow(),
                pruned,
                what
            );
        }
    }
    let groups = skills::scan_all_sources(source_dir, skills_dir, agents_dir, commands_dir);
    if groups.is_empty() {
        println!("No sources found. Use 'agm source add <url>' to add a source.");
        return Ok(());
    }
    println!();
    // (total, installed) per category: skills, agents, commands.
    let mut totals = [(0usize, 0usize); 3];
    for group in &groups {
        let icon = match &group.kind {
            skills::SourceKind::Repo { .. } => "📦",
            skills::SourceKind::Local | skills::SourceKind::Migrated { .. } => "📁",
        };
        let detail = match &group.kind {
            skills::SourceKind::Repo { url } => url
                .as_deref()
                .map(|u| format!("repo: {}", u))
                .unwrap_or_else(|| "repo".into()),
            skills::SourceKind::Local => "local".into(),
            skills::SourceKind::Migrated { tool } => format!("migrated from {}", tool),
        };
        println!("{} {} ({})", icon, group.name.bold(), detail);

        let sections = [
            ("Skills:", &group.skills),
            ("Agents:", &group.agents),
            ("Commands:", &group.commands),
        ];
        for (idx, (heading, items)) in sections.iter().enumerate() {
            if items.is_empty() {
                continue;
            }
            println!("  {}", heading.dimmed());
            for item in items.iter() {
                totals[idx].0 += 1;
                let (indicator, status_text) = match item.install_status {
                    skills::SkillInstallStatus::Installed => {
                        totals[idx].1 += 1;
                        ("✓".green().to_string(), "installed".green().to_string())
                    }
                    skills::SkillInstallStatus::NotInstalled if item.is_new => {
                        ("✗".cyan().to_string(), "new".cyan().to_string())
                    }
                    skills::SkillInstallStatus::NotInstalled => (
                        "✗".dimmed().to_string(),
                        "not installed".dimmed().to_string(),
                    ),
                    skills::SkillInstallStatus::Conflict => {
                        ("⚡".yellow().to_string(), "conflict".yellow().to_string())
                    }
                };
                println!("   {} {:<24} {}", indicator, item.name, status_text);
            }
        }
        println!();
    }
    println!(
        "── {} ──",
        format!(
            "{} source(s), {} skill(s) ({} installed), {} agent(s) ({} installed), {} command(s) ({} installed)",
            groups.len(),
            totals[0].0,
            totals[0].1,
            totals[1].0,
            totals[1].1,
            totals[2].0,
            totals[2].1,
        )
        .bold()
    );
    Ok(())
}

fn source_del(
    target: &str,
    yes: bool,
    source_dir: &std::path::Path,
    skills_dir: &std::path::Path,
    agents_dir: &std::path::Path,
    commands_dir: &std::path::Path,
) -> anyhow::Result<()> {
    let group =
        skills::resolve_source_target(target, source_dir, skills_dir, agents_dir, commands_dir)?;
    if !yes && matches!(group.kind, skills::SourceKind::Migrated { .. }) {
        anyhow::bail!(
            "{} was moved here from a tool and may be the only copy ({} skill(s), {} agent(s), {} command(s)). Pass --yes to delete it.",
            group.name,
            group.skills.len(),
            group.agents.len(),
            group.commands.len()
        );
    }
    skills::delete_source(&group, skills_dir, agents_dir, commands_dir)?;
    println!("{} Deleted source {}", " ok ".green(), group.name);
    Ok(())
}

fn source_rename(
    old: &str,
    new: &str,
    source_dir: &std::path::Path,
    skills_dir: &std::path::Path,
    agents_dir: &std::path::Path,
    commands_dir: &std::path::Path,
) -> anyhow::Result<()> {
    let report = skills::rename_source(
        old,
        new,
        source_dir,
        skills_dir,
        agents_dir,
        commands_dir,
        |evt| print_clone_progress(&evt),
    )?;
    println!(
        "Relinked: {} skill(s), {} agent(s), {} command(s)",
        report.skills_relinked, report.agents_relinked, report.commands_relinked
    );
    Ok(())
}

fn main() -> anyhow::Result<()> {
    // Parse CLI with custom error handling
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            use clap::error::ErrorKind;
            match e.kind() {
                ErrorKind::MissingRequiredArgument
                | ErrorKind::InvalidSubcommand
                | ErrorKind::MissingSubcommand => {
                    // Show full help instead of brief error
                    let mut cmd = Cli::command();
                    cmd.print_help()?;
                    println!(); // Add newline after help
                    std::process::exit(1);
                }
                _ => {
                    // Keep default error handling for other errors
                    e.exit();
                }
            }
        }
    };

    // Handle version flag
    if cli.version {
        println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    // Extract command (required if not showing version)
    let command = match cli.command {
        Some(cmd) => cmd,
        None => {
            init::print_dependency_report(&init::check_dependencies());
            return tui::shell::run(cli.config.clone(), tui::shell::Tab::Tool);
        }
    };

    match command {
        Commands::Init => init::run(cli.config.clone()),
        Commands::Config => {
            let config = init::ensure_config(cli.config.clone())?;
            let path = cli
                .config
                .clone()
                .unwrap_or_else(config::Config::config_path);
            let ed = editor::get_editor(&config);
            editor::open_files(&ed, &[&path])
        }
        Commands::Tool { action } => match action {
            None => tui::shell::run(cli.config.clone(), tui::shell::Tab::Tool),
            Some(ToolAction::Link) => {
                let config = init::ensure_config(cli.config.clone())?;
                link_all(&config)
            }
            Some(ToolAction::Unlink) => {
                let config = init::ensure_config(cli.config.clone())?;
                unlink_all(&config)
            }
            Some(ToolAction::Status) => status::status(cli.config.clone()),
        },
        Commands::Source { action } => {
            let config = init::ensure_config(cli.config.clone())?;
            let skills_dir = paths::expand_tilde(&config.agm.skills_source);
            let agents_dir = paths::expand_tilde(&config.agm.agents_source);
            let commands_dir = paths::expand_tilde(&config.agm.commands_source);
            let source_dir = paths::expand_tilde(&config.agm.source_dir);
            match action {
                None => tui::shell::run(cli.config.clone(), tui::shell::Tab::Source),
                Some(SourceAction::Add { source, name, all }) => source_add(
                    &source,
                    name.as_deref(),
                    all,
                    &source_dir,
                    &skills_dir,
                    &agents_dir,
                    &commands_dir,
                ),
                Some(SourceAction::Update { all }) => {
                    source_update(&skills_dir, &agents_dir, &commands_dir, &source_dir, all)
                }
                Some(SourceAction::List) => {
                    source_list(&skills_dir, &agents_dir, &commands_dir, &source_dir)
                }
                Some(SourceAction::Del { target, yes }) => source_del(
                    &target,
                    yes,
                    &source_dir,
                    &skills_dir,
                    &agents_dir,
                    &commands_dir,
                ),
                Some(SourceAction::Rename { old, new }) => source_rename(
                    &old,
                    &new,
                    &source_dir,
                    &skills_dir,
                    &agents_dir,
                    &commands_dir,
                ),
            }
        }
    }
}
