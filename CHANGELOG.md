# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### 2026-12-30

- docs: update to repo-guides 5.13.0 (instructions v10: the pins name the pace the owner may set, `conduct.pace`; no new MUST; new SHOULD `docs.working-preferences`, `conduct.pace`)

### 2026-12-29

- docs: update to repo-guides 5.11.0 (version stamps only; no new MUST, no template hunk applies; new SHOULD `conduct.route-work`)

### 2026-12-27

- feat: FreeHand (`freehand`, `~/.freehand`) is a pre-registered tool; an existing `config.toml` needs the `[tools.freehand]` table added by hand
- docs: add a note on where FreeHand keeps its configuration; open BACKLOG B90 (`FREEHAND_HOME`) and B91 (check on a real install)
- ci: pause the macOS job, because GitHub has no free macOS runners; release builds keep macOS

### 2026-12-26

- docs: update to repo-guides 5.7.1 (version stamps only; `docs.rewrite-compare` and `docs.adapted-source` apply to later changes)
- docs: update to repo-guides 5.6.1 (instructions v9): facts about the host or another repo are found through the host index
- docs: a session start reads the three most recent changelog days, not the whole file (`CONTEXT.md` §Reading order)
- docs: open BACKLOG B89 (backups beside the original in the tools' config folders)

### 2026-12-25

- docs: the six lessons are absorbed by the skills repo; open BACKLOG B88 (glibc of the gnu builds, tests before publishing)
- docs: add `docs/note/` with six lessons from the 2026-12-23 audit fixes, sent to the skills repo (harvest-lessons)
- docs: re-pin to repo-guides 5.4.0 (instructions v8)

## [v0.19.1] - 2026-12-23

### 2026-12-23

- docs: close BACKLOG B86, confirmed on the v0.19.0 Release page
- fix: adding or deleting a source by URL works when a git `insteadOf` rule rewrites that URL, and lists show the URL as typed, not a rewritten one that may hold a token (B87)
- docs: close BACKLOG B87

## [v0.19.0] - 2026-12-23

### 2026-12-23

- fix: show the tag's notes on the GitHub Release page instead of the commit message (B86)
- docs: file the 2026-12-23 code audit (28 findings) and open BACKLOG B56–B83; owner decision on B70: list new source items instead of installing them automatically
- ci: run formatting, clippy and tests on Linux, macOS and Windows for pushes to `main` and pull requests (B61)
- fix: `agm tool link` backs up a tool's prompt it cannot read (not UTF-8, or no permission) instead of deleting it (B56)
- fix: linking with a missing central prompt leaves the tool's prompt in place; `agm tool link` still links the other features, then exits with an error (B62)
- fix: unlink removes only links that point at the configured store. `agm tool unlink` now leaves links marked `wrong`, and on Windows real prompt files, in place instead of overwriting them with a copy (B59)
- fix: on Windows, installed agents and commands show as installed instead of `Conflict`, so they can be uninstalled and are cleaned up with their source (B60)
- docs: close BACKLOG B56 and B59–B62, open B84 (Tool Manager can still create a dangling prompt link), archive five older Done rows
- fix: `agm tool link` after `agm tool unlink` no longer imports the copied-back skills, agents and commands again under `<tool>_<name>`; a copy identical to the store's item is dropped, an edited one is still imported (B57)
- fix: `agm tool link` keeps symlinked skills, agents and commands working: items that live outside the tool's directory stay there and the store links to them, instead of moving a relative link that then dangled and was pruned (B58)
- fix: a failed `agm source add <local path>` removes its partial copy so a retry works, names the file that failed, stops at symlink loops at once, and refuses a directory that contains AGM's source directory (B63)
- feat!: `agm source del agm_tools/<tool>` is refused unless `--yes` is passed, because that content may be the only copy; other sources are deleted as before (B65)
- fix: the Tool Manager no longer shows `✓` when a migration or copy-back failed; toggling a feature or a whole tool shows how many failed (B66)
- fix: with the central prompt missing, the Tool Manager leaves the tool's prompt location as it is instead of creating a dangling link or removing a `wrong` one (B84)
- docs: close BACKLOG B57, B58, B63, B65, B66 and B84, open B85 (relative links inside a migrated skill), archive six older Done rows
- fix: saving from the Tool Manager keeps a symlinked `config.toml` a symlink and keeps edits made elsewhere; an invalid config is left alone and no link is touched (B68)
- fix: a central path changed on the Tool tab is used by the Source tab as soon as you switch to it (B67)
- fix: a source typed in the add prompt is kept when an update is still running (B79)
- fix: `local` and `agm_tools` are refused as source names, in any letter case; use `-n <name>` to add a folder or repo called that (B64)
- fix: `agm source update` still tries every repo but now exits 1 when a pull failed (B69)
- fix: a failed skill install keeps the Blocklist entry, so updates still skip that skill (B76)
- fix: the preload count covers the whole description when it starts with `>-`, `|-` or similar (B77)
- fix: adding a repo that is already there and has nothing to install no longer says "Clone removed" (B78)
- fix: the terminal is restored when the TUI ends with an error, for example with redirected input on macOS (B80)
- chore: remove the unused `check_link_capability`, `spawn_with` and `OperationResult`, the tests that covered only them, and a stale comment (B81)
- docs: `cli.md` and `sources.md` match the code (commands, `ssh://` and `git://` URLs, when pruning runs); `AGENTS.md` names the installed guide version (B82)
- docs: add the MIT licence and fix the README install commands: real repository name, and the install script's current file name (B83)
- chore: `cargo update`; `cargo audit` no longer reports vulnerabilities
- docs: close BACKLOG B64, B67–B69 and B76–B83, archive older Done rows
- test: compare the saved path, not its separators, so the config test passes on Windows
- test: run `tests/cli.rs` on a throwaway home instead of the developer's own (part of B72)
- feat!: list new items from repos instead of installing them; `x` skips them in the Source Manager and `agm source update --all` installs them (closes B70)
- feat: `agm source add` offers agents and commands in the same selection as skills; without a terminal, several items need `--all`
- fix: on Windows, installed agents and commands follow their source after an update instead of keeping the old version (B75)
- perf: scanning sources no longer runs `git` once per repo; with 40 repos `agm tool status` went from 1.0 s to 0.04 s (B73)
- fix: `agm tool link` keeps relative links inside a migrated skill working when they lead out of the skill (B85)
- test: cover reserved names, renaming, repeated disable/enable and the update on opening the Source Manager; line coverage is 64%, up from 47% (B72)
- docs: close BACKLOG B70, B72, B73, B75 and B85, move B74 to Watching, archive older Done rows
- ci: pin the release workflow's actions and `cross` to fixed commits, allow writing only in the publish job, and check the tag of a manual run instead of pasting it into a script (B71)
- docs: close BACKLOG B71 and the 2026-12-23 code audit
- docs: open BACKLOG B87 (git `insteadOf` rules confuse adding and deleting a source by URL)

### 2026-12-17

- docs: re-pin to repo-guides 5.2.0 (5.1.2 nest-only, 5.1.3 work-only, 5.2.0 new SHOULDs conduct.sync-on-touch/conduct.backup-ledger — none apply here, no new MUST, no template change)

### 2026-12-16

- docs: re-pin to repo-guides 5.1.1 (5.1.0 new SHOULDs docs.backlog-archive/docs.changelog-window/docs.summary-line; 5.1.1 a procedure wording fix): no new MUST, instructions stays v7. Thresholds: Done had 53 rows: 41 older rows moved verbatim to docs/plan/BACKLOG-done.md (10 kept); changelog window n/a (cuts releases)
- docs: `docs/plan/README.md` now names `BACKLOG-done.md` (the earlier split missed this per the template)

### 2026-12-11

- docs: re-pin to repo-guides 5.0.0 (instructions v7; 5.0.0 changes only the work profile): CONTEXT gains `VCS: git`. Skipped instructions v7 hunks: H1 (work MUST rules in the precedence line), H2/H3 (`VCS: none` readings)

### 2026-12-10
- docs: adopt repo-guides 4.0.0, replacing the frozen repo-docs: `CONTEXT.md` gets `Guide: repo-guides 4.0.0` and
  cites `docs.folder-set` for the layout; `AGENTS.md` is the v6 index pinning the conduct and dev MUST rules — its
  layout, freeze, glossary, ADR, backlog and per-task-commit lines are dropped as covered by those pins and
  `docs.freeze`, `docs.glossary`, `docs.adr-scope`, `docs.deviation-adr`, `docs.backlog`, `docs.folder-set`,
  `docs.reference-current`; its code limits (no printing under `src/tui/`, platform `#[cfg]` only in
  `src/platform.rs`, destruction stays with the caller and is announced, link changes verified on the real binary)
  stay as `## This repo` lines; the `anyhow::Result` error convention moves to
  [architecture.md](docs/reference/architecture.md), which already held the build and test commands; no `Overrides`
  line, no new ADR; `CLAUDE.md` is `@AGENTS.md`.

### 2026-12-09
- docs: agent instruction file is `AGENTS.md`; `CLAUDE.md` is the single line `@AGENTS.md` (repo-guides `docs.instruction-file`, wensdev T11)

## [v0.18.0] - 2026-11-22

### 2026-11-22
- Missing `Config` no longer hard-fails every command: `init::ensure_config` prints `Config not
  found at <path>.` and prompts `Run `agm init` now?` (default yes); accepting runs `agm init` in
  place before continuing. Non-interactive contexts (no TTY) keep the original hard error. Used
  by every command that loads a `Config` (`main.rs`, `status.rs`, `tui/shell.rs`) except `agm
  init` itself.
- `agm init` and the bare `agm` TUI entry now print a dependency check for `git` and, on Windows,
  the Visual C++ Redistributable, with a platform-specific install hint (`winget` on Windows,
  `brew`/`xcode-select` on macOS, `apt` on Linux) when something is missing
  (`init::check_dependencies`, `platform::install_hint`, `platform::vcredist_installed`).
- Release workflow: upload the Windows zips to VirusTotal (`crazy-max/ghaction-virustotal@v5`, 4 req/min) and add the analysis links to the release body; skipped when the `VT_API_KEY` secret is unset. Documented in `docs/reference/releasing.md`.
- Release workflow: bump `softprops/action-gh-release` v1 → v2 (v1's Node runtime is no longer supported on GitHub Actions; flagged by actionlint).

### 2026-11-20
- Docs: align with repo-docs rules — `Profile: dev` in `CONTEXT.md`; `Status:` on line 2 with fixed-set values in the debug note and the 2026-09-29 code / 2026-11-17 config audits; duplicate pre-template status lines removed from three frozen specs; audit, debug, spec and ADR indexes synced (ADR 0005 status `Implemented (2026-04-01)` with the 0006 partial supersession as a note line).
- Docs: repo-docs wave B — BACKLOG: Open row B51 (v0.17.0 Windows release build failure), Done rows carry closing commit hashes, residuals of B45/B46/B50 and the i686 e2e failure moved to Watching (B52–B55); debug note cites file + symbol instead of line numbers; `AGENTS.md` links `docs/reference/linking.md` instead of restating linker behavior and names `repo-docs`; B51/B52 closed by `23e9bca` after the green v0.17.1 Windows release jobs (debug note Resolved, BACKLOG `Resolved (2026-11-20)`); `.github/copilot-instructions.md` conduct points at `AGENTS.md`; `.gitignore` ignores only `docs/tmp/*-scratch/`; glossary **Tool**/**Tool key** include OMP/`omp`.

## [v0.17.1] - 2026-11-17
- Fix Windows e2e failure `link_creates_missing_parent_of_nested_feature_dir`: add an `AGM_HOME` override (`paths::home_dir`) because `dirs::home_dir` ignores `$HOME` on Windows, so e2e tests ran against the real home; the e2e harness now sets it. Default behavior unchanged.

## [v0.17.0] - 2026-11-17
- Add OMP (`~/.omp/agent`) to the default config; Antigravity CLI defaults now follow the official layout (`AGENTS.md`, `config/skills`, `config/agents`, no commands).
- Fix config audit 2026-11-17 findings: nested Feature link dirs get their parent created (agy on CLI-only installs no longer fails); Feature fields expand `~`/`$VAR` via `resolve_path`; relative `..` Feature values are refused; `Config::save_to` is atomic; `[tools.x]` section editing tolerates comments/quotes and keeps spacing and trailing newline; OMP default `mcp = ["mcp.json"]`; dropped the Unix-wrong drive-letter heuristic. Migration: run `agm tool unlink` before switching an existing `[tools.agy]` to the new layout.

## [v0.16.1] - 2026-09-29
### Fixed
- Fixed every open backlog finding from the 2026-09-29 code audit (B1–B50): safer migration and unlink (no silent deletions, `.bak` leftovers kept), per-kind blocklists, source rename, Source Manager state and footer, CLI link/unlink feature table including commands, `$`/`~` path resolution, link-path collision refusal, git output routed through progress callbacks, `#[cfg]` confined to `src/platform.rs`, and config-editor schema validation with atomic writes.
### Changed
- Refactors (S1–S4): shared scan/install/link helpers, split oversized TUI handlers and renderers, one runtime path resolver, `StatusCache` to remove render-time filesystem I/O, and new e2e tests running the real binary against a temporary `$HOME`.
### Docs
- Updated `docs/reference/*`, `KEYMAP.md`, the glossary and the backlog; the audit report is marked resolved.

## [v0.16.0] - 2026-09-03

### Added
- 2026-09-02: `src/tui/shell.rs` — a unified shell process hosting the **Tool Manager** and
  **Source Manager** as two screens switched with `Tab` / `Shift+Tab`. `Tab` is intercepted only
  when the active screen has no modal open, so search input, add/rename prompts, confirmations,
  and the Help/About panel's own `Tab` cycle are unaffected. A screen is built lazily on first
  visit; once built it stays alive (cursor, expanded rows, log preserved across switches), and
  the Source Manager's background `git` work keeps draining every tick regardless of which
  screen is active. See [ADR 0006](docs/adr/0006-unified-shell-with-tab-switching.md).
- 2026-09-02: `docs/reference/` — the new source of truth for current behavior: `glossary.md` (canonical vocabulary), `architecture.md`, `cli.md`, `config.md`, `linking.md`, `sources.md`, `tui.md`, `KEYMAP.md`.
- 2026-09-02: `docs/adr/` — six ADRs recording decisions: config-only tool registry (0001), links not copies (0002), Windows junction/hardlink abstraction (0003), `SKILL.md` marker with filesystem-derived state (0004), ratatui TUI as primary interface (0005), unified shell with Tab switching (0006).

### Changed
- 2026-09-02: Bare `agm` (no subcommand) now opens the unified shell on the Tool Manager tab,
  instead of printing help and exiting 1. `agm tool` and `agm source` now open the same shell,
  focused on the matching screen. `agm tool link|unlink|status` and
  `agm source add|update|list|del|rename` are unchanged.
- 2026-09-02: Removed `tool::run` and `source::run` (the two former standalone TUI entry
  points); their terminal-lifecycle and event-loop code moved into `shell::run`. Switching into
  the Source Manager now refreshes its config from the Tool Manager's in-memory copy
  (`App::sync_config`), fixing a pre-existing dead write where the old `source::run` mutated a
  `&mut Config` its caller never persisted.
- 2026-09-02: Documentation restructured to the `wens-dev-principles docs` layout. Root `CONTEXT.md` is now the single documentation entry point; `docs/` holds the fixed folder set `reference/ adr/ spec/ plan/ debug/ audit/ tmp/`, each with an indexing `README.md`. `docs/specs/` + `docs/superpowers/specs/` merged into `docs/spec/`, `docs/plans/` + `docs/superpowers/plans/` into `docs/plan/`, filenames normalized to `YYYY-MM-DD-kebab-title.md` so a spec and its plan pair by slug, and all 20 historical records given a `Status:` line. `RELEASE.md` moved to `docs/reference/releasing.md`; `tui-mockups.html` moved into `docs/spec/2026-04-01-tui-redesign/`.
- 2026-09-02: `GEMINI.md` and `.github/copilot-instructions.md` reduced to repo conduct plus a pointer to `CONTEXT.md`; they no longer restate behavior, which now lives only in `docs/reference/`. Fixed the README link to a design doc that no longer existed.

### Docs
- 2026-09-02: `docs/reference/cli.md`, `tui.md`, `KEYMAP.md`, `architecture.md`, `glossary.md`,
  and `README.md` updated for the unified shell; added
  [ADR 0006](docs/adr/0006-unified-shell-with-tab-switching.md) and its paired
  [spec](docs/spec/2026-09-02-unified-shell-tab-switching.md) /
  [plan](docs/plan/2026-09-02-unified-shell-tab-switching.md).

## [v0.15.0] - 2026-07-18

### Added
- 2026-07-18: Help / About panel in both TUIs (Tool Manager and Source Manager). Press `?` to open a scrollable popup with two tabs — `Help` (surface-specific keybindings) and `About` (app name, version, description, single-sourced from `CARGO_PKG_*`). The title bar shows BOTH tabs at once (`▸ Help  ·  About`) so it is obvious the panel is switchable; `Tab` cycles tabs, `?`/`Esc` closes. The footer hints now include `?` for help.
- 2026-07-18: `NO_COLOR` is now honored by the TUIs (not just the CLI). When the env var is set, the TUI strips fg/bg colors at the buffer level while keeping bold/italic modifiers, so the cursor marker and headers remain visible in monochrome.

### Changed
- 2026-07-18: Both TUI title bars now derive the app name from `CARGO_PKG_NAME` (`agm — Tool Manager`, `agm — Source Manager`) instead of a hardcoded `"AGM …"` string, so the manifest stays the single source of truth.
- 2026-07-18: `Esc` is now consistent across both TUIs — it peels ONE layer (closes the open popup, clears the status line, or clears the search/selection filter) and no longer quits the Tool Manager. Use `q` or `Ctrl+C` to quit either TUI (matches the Source Manager's pre-existing behavior; principle 14).
- 2026-07-18: Extracted shared TUI helpers (`hint_key`, `hint_text`, `StatusLine`, NO_COLOR strip) into `src/tui/style.rs` to deduplicate `tool.rs` and `source.rs`.

### Fixed
- 2026-07-18: Path-editor popup (`e` on agm skills/agents/commands/source paths in the Tool Manager) no longer panics on non-ASCII paths. The popup now uses the char-indexed `TextInput` instead of byte-indexed `String::insert`/`remove`, which panicked when the cursor sat inside a multibyte codepoint (CJK, emoji).
- 2026-07-18: Fuzzy search input in the Source Manager no longer panics when the trailing character of the query is multibyte and the user presses `Backspace`. The query is now a `TextInput`; the previous `String::pop` removed the last byte and could slice mid-codepoint.
- 2026-07-18: Multi-selection in the Source Manager is now preserved across rescans (refresh, source add, source delete, source rename). Previously the selection was dropped whenever the underlying groups were re-scanned; now it is snapshotted by (group name, item name) and re-resolved against the new indices.
- 2026-07-18: README corrected — the Tool Manager log popup is opened with `o`, not `l`.
- Update Cargo.lock to match v0.14.0 (CI builds were failing due to lock file mismatch)

## [v0.14.0] - 2026-06-26

### Changed
- Shift+↑/↓ multi-select now uses a temporary preview overlay — the shift-drag range is shown visually but not committed to the selection until Shift is released (any non-Shift action). This prevents accidentally clearing manually-selected items when the shift range overlaps them. Anchor-based: reversing direction shrinks the preview instead of accumulating.

### Added
- `Ctrl+A` in the Source Manager TUI selects all items belonging to the same source/repo as the cursor. Works on SourceHeader, SkillItem, AgentItem, and CommandItem rows.

## [v0.13.0] - 2026-06-22

### Added
- 2026-06-22: Multi-select in the Source Manager TUI. Press `s` to toggle-select the item under the cursor and `Shift+↑/↓` to continuously range-select across items (header rows are skipped). With items selected, `l` installs or uninstalls them all in one confirmed batch (direction is install-all if any selected item is not installed, otherwise uninstall-all). `Esc` clears the selection. Selected items show a `●` marker and a count in the status line.

## [v0.12.0] - 2026-06-22

### Added
- 2026-06-22: The Source Manager and Tool Manager TUI headers now show the current version (`v{x.y.z}`) right-aligned in the title bar.

### Changed
- 2026-06-22: Adding a source in the Source Manager TUI now runs the clone/copy on a background thread, so the UI stays responsive for large repos (previously the terminal froze during the clone). The add no longer auto-installs every skill it finds — the new source appears in the list and you expand it to link the skills you want.
- 2026-06-22: `git clone` now uses `--depth 1` (shallow clone) to drastically reduce download size for large source repos. `git pull` updates still work.
- 2026-06-22: Bulk install in the Source Manager now reports skills/agents/commands skipped because their name is already in use (duplicate/vendored copies of the same skill). The status line and log explain the gap (e.g. `Installed 369 skill(s); skipped 143 duplicate-named`) instead of silently linking fewer than the total shown.
- 2026-06-22: The info popup (`i`) now summarizes duplicate-named entries: the repo info shows per-category duplicate counts within that source, and the category (skills/agents/commands root) info shows the total duplicate-named count across all sources — making it clear why the linked count can't reach the total.

## [v0.11.0] - 2026-06-03

### Added
- New `agm config` subcommand opens the config file (`~/.config/agm/config.toml`, or `--config` override) in `$EDITOR`, falling back to the platform default editor.

### Changed
- Removed the `config` entry from the TUI `agm` section. The config file is now edited via the dedicated `agm config` command rather than from inside the tool tree.
- Replaced the default `gemini` (Gemini CLI) tool with `agy` (Antigravity CLI), Google's successor terminal agent. It shares `~/.gemini` as its config dir, with settings at `antigravity-cli/settings.json`, MCP at `config/mcp_config.json`, and `GEMINI.md` as its global instructions file.

## [v0.10.0] - 2026-05-25

### Changed
- 2026-05-25: Renamed the `central` concept to `agm` throughout — the TUI tree section now reads `agm`, the config section is `[agm]`, and internal types are `AgmConfig`/`AgmField`. Existing configs using `[central]` still load via a serde alias and are re-saved as `[agm]`.

### Fixed
- 2026-05-25: Source skill/agent info popup can now scroll to the true bottom of word-wrapped content. Scroll bounds and the page indicator are now computed from the wrapped row count (via `Paragraph::line_count`) instead of the pre-wrap logical line count, so `End`/`PageDown` no longer stop short of the last section. The page indicator also snaps to the last page (e.g. `6/6`) once the bottom is reached, instead of reading `5/6`.

## [v0.9.1] - 2026-05-20

### Fixed
- `rename_relinks_installed_skill_only` test now checks the renamed segment via path components instead of a hardcoded `/new/` substring, fixing the Windows CI build where symlink targets use `\` separators.

## [v0.9.0] - 2026-05-20

### Breaking
- CLI restructured to use explicit subcommands. Removed: `agm tool -l/-u/-s`, `agm source -a/-u/-l/--add/--update/--list`. Replacements: `agm tool link|unlink|status`, `agm source add|update|list`.

### Added
- `agm source del <name|url>` — delete a source.
- `agm source rename <old> <new>` — rename a source folder and relink installed items.
- `agm source add -n,--name <name>` — override the cloned/copied directory name.
- TUI: `r` opens rename for the focused source row; `F5` refreshes the list.
- TUI info popups now display preload-char counts (`name` + `description` for skills; whole file for agents/commands) with rollups at source and category levels.

### Fixed
- `resolve_source_target` now canonicalizes shorthand `user/repo` URLs via `normalize_git_source` before matching, so `agm source del user/repo` correctly resolves repos cloned from `https://github.com/user/repo` (2026-05-20)
- TUI screen tearing when adding a source. All git stdout/stderr now flows through `LogBuffer`.
- TUI source rename input now supports the same keys as add input (Home/End, Left/Right, Delete); both share a new `TextInput` widget (2026-05-20)
- Clippy `lines_filter_map_ok` warnings in `clone_or_pull` stream readers; replaced `lines().flatten()` with `lines().map_while(Result::ok)`.
- `tui::tool::LinkContext` visibility raised to `pub` to match its use in `PopupState::Info`.
- Removed unused `editor` import from `src/main.rs`.

## [v0.8.2] - 2026-05-07

### Added
- Source repo entries in TUI now show installed/total count (e.g. `[7/7]`) instead of just `[7 skills]`
- Source TUI 'a' (add) now uses an inline input box instead of leaving the TUI; supports Home/End, Left/Right, Delete, Enter to confirm, Esc to cancel

### Fixed
- Update no longer re-installs skills that were explicitly uninstalled; a blocklist file (`.agm_uninstalled`) tracks intentional uninstalls and is respected during updates

## [v0.8.1] - 2026-04-28

### Fixed
- Windows tilde expansion, git shorthand URLs, source info popup 'e' key

## [v0.8.0] - 2026-04-17

### Added
- Info popup for CategoryHeader in source TUI (i key)
- Refactored tool TUI view with improved layout and rendering

### Changed
- Remove `source_repos` config field and related methods (`add_source_repo`, `remove_source_repo`)
- Simplify CLI by removing source repo management commands

## [v0.7.4] - 2026-04-04

### Fixed
- Prevent dangerous link operations when skills/agents/commands/prompt fields are empty or resolve to config_dir itself (e.g. `""`, `"."`)
- Centralize link path resolution via `ToolConfig::resolved_link_path()` with built-in safety checks
- Fix clippy warnings: collapse nested `if` blocks in `src/main.rs`

### Security
- Add `resolved_link_path()` safety guard to prevent config_dir collision when skills/agents/commands/prompt fields are empty or set to `"."`
- Centralize all link path resolution through `resolved_link_path()` for defense-in-depth against accidental data loss

## [v0.7.3] - 2026-04-03

### Fixed
- Fix Windows CI: use `platform::same_file` for idempotency check in install_command/install_agent
- Gate `test_prune_broken_commands` with `#[cfg(unix)]` (hard links can't become broken)

## [v0.7.2] - 2026-04-03

### Added
- Show link path for disabled features in tool TUI status rows (e.g., `commands disabled → ~/.claude/commands`)
- Central feature toggle — reorder, `i` key, popup, rendering, guards
- CLI `link_all`, `unlink_all`, and `status` skip disabled features
- Gray out disabled categories in source view with `i` key guard

### Changed
- Use `TOGGLEABLE_FEATURES` constant in `execute_toggle_feature`
- Review fixes — info popup disabled guard, `compute_tool_status`, refactor

## [v0.7.1] - 2026-04-02

### Fixed
- Fix Windows CI: use `platform::same_file` instead of `fs::read_link` in agent migration tests (hard links on Windows don't support `read_link`)

## [v0.7.0] - 2026-04-02

### Breaking Changes
- **CLI consolidation:** Removed subcommands `link`, `unlink`, `status`, `config`, `prompt`, `auth`, `mcp`. All tool management is now under `agm tool`:
  - `agm tool` — Interactive TUI for managing tools, links, and configuration
  - `agm tool --link` — Link all tools (replaces `agm link`)
  - `agm tool --unlink` — Unlink all tools (replaces `agm unlink`)
  - `agm tool --status` — Show status table (replaces `agm status`)
  - Editing config/prompt/auth/mcp files is done via the TUI (`e` key)

### Added
- **Tool TUI** (`agm tool`): Interactive terminal UI for managing tools
  - View and toggle link status (prompt, skills, agents) per tool
  - Edit files with `e` key, file picker popup for multi-file fields
  - Inline path editing for central config paths
  - Expand/collapse sections with space/enter, 0/9 for all
  - Log popup (`l` key) showing operation history
- **Source TUI improvements:**
  - Non-blocking background updates (TUI stays responsive during `git pull`)
  - Scrollable info popup (`i` key) showing skill/agent details and SKILL.md content
  - Log popup (`l` key) with timestamped operation history
- Shared TUI infrastructure: `ScrollablePopup`, `LogBuffer`, `BackgroundTask` modules
- Integration tests for new CLI structure

### Changed
- Moved `manage.rs` → `src/tui/source.rs` as part of TUI module reorganization
- Extracted `migrate_tool_dir()` and `copy_dir_all()` to `skills.rs` for reuse
- Added quiet linker variants (`create_link_quiet`, `remove_link_quiet`) for TUI use

## [v0.6.0] - 2026-04-01

### Fixed
- Fix Windows CI test failure: gate `test_prune_broken_agents` with `#[cfg(unix)]`
  since hard links (used on Windows) cannot become "broken" like symlinks

### Added
- **Agents management**: Support for agent `.md` files alongside directory-based skills
  - Central agents store at `~/.local/share/agm/agents/`
  - `agents_dir` field in each tool config for per-tool agent directories
  - Agent discovery from `agents/` folders in source repos
  - Agent install/uninstall/prune operations
- **3 new default tools** (7 total): Codex CLI, Pi, Crush
- **Interactive TUI overhaul** with 3-level hierarchy (Category → Source → Item)
  - Collapse/expand with space/enter, `0` (collapse all), `9` (expand all)
  - Fuzzy search with `/` key
  - Quick keys: `a` (add), `u` (update), `d` (delete)
  - Auto-update on TUI launch
  - Dual-panel view: Skills section + Agents section

### Changed
- **BREAKING**: `agm skills` command renamed to `agm source`
  - Subcommands replaced with flags: `--add/-a`, `--update/-u`, `--list/-l`
  - No arguments opens interactive TUI directly
- **BREAKING**: Config schema changes
  - `skill_repos` renamed to `source_repos` in `[central]`
  - `agents_source` added to `[central]` (default: `~/.local/share/agm/agents`)
  - `agents_dir` added to `[tools.*]` (default: `agents`)
- `agm link`/`agm unlink` now handle agents in addition to prompts and skills

### Removed
- **BREAKING**: Removed `files_base` and `files` from config (central and per-tool)
- Removed `files.rs` module and all file-linking logic
- Removed per-source management from `agm source` (use TUI instead)

## [v0.5.0] - 2026-03-21

### Added
- Interactive TUI skill manager using ratatui and crossterm
- Status display shows skill install count from scan_all_sources
- Delete source function for managing skill sources
- Add local copy function to copy skills from source directory
- Clone or pull function split from install operation
- Scan all sources with source grouping and install status tracking
- Install skill and uninstall skill functions
- SkillInfo, SourceGroup, and SkillInstallStatus types
- Remove skill repo method to Config
- Ratatui and crossterm dependencies for TUI support

### Changed
- Refactor: remove old add_local, add_from_url, remove_skill, list_skills functions
- Update CLI to add multi-select and manage subcommand
- Deprecate remove command (use manage instead)
- Update_all now uses source_dir scanning and install_skill

### Fixed
- Normalize git URLs for comparison and track bulk toggle errors
- Resolve clippy warnings (boolean simplification, loop indexing, print literal)
- Fix Cargo.toml version conflicts
- Remove empty prompt files before linking
- Show file path in blocked status display
- Use platform-native path separators in contract_tilde

### Docs
- Add implementation plan for prompt blocked and display fixes
- Add design spec for prompt blocked handling and display fixes

## [v0.4.0] - 2026-03-20

### Added
- Windows platform support with NTFS junctions for directories and hardlinks for files
- Platform abstraction layer for cross-platform link operations
- Windows CI/CD targets in GitHub Actions
- Link capability detection for Windows systems

### Changed
- Code formatting improvements via cargo fmt
- Improve link error message formatting

## [v0.3.1] - 2026-03-18

### Removed
- Remove `agm list` command - functionality now covered by `agm status`
- Remove `agm check` command - functionality now covered by `agm status`

## [v0.3.0] - 2026-03-06

### Added
- Add `agm skills list` subcommand
- Add interactive action picker for `agm skills` without argument (list/add/remove/update)

### Changed
- Promote `edit` subcommands to top-level commands (`prompt`, `config`, `auth`, `mcp`)
- Add global `--config <path>` override option
- Replace multi-file open-all with interactive `dialoguer` picker
- `--config` now propagates to `init` command
- `skills update` re-syncs central symlinks after git pull
- `link`/`unlink` replace `--all` flag with positional `target` (all/central/tool)
- Rename `agm` target to `central` in `prompt`/`config` commands
- All commands with optional target now show interactive `dialoguer` picker instead of exiting

## [v0.2.1] - 2026-03-04

### Changed
- Improve config and status handling internals

## [v0.2.0] - 2026-02-25

### Added
- Add centralized file path management
- Add file status checking (linked, broken, wrong, missing, etc.)
- Add link/unlink file operations with proper handling
- Add comprehensive test coverage for file operations

### Changed
- Refactor paths, skills, and status modules

## [v0.1.2] - 2026-02-25

### Fixed
- Fix opencode default auth path to `~/.local/share/opencode/auth.json`
- Fix `agm link`: prompt with wrong symlink target now prompts user to re-link (same as skills behavior)

## [v0.1.1] - 2026-02-14

### Added
- Support for lowercase `-v` flag to display version information
- Interactive tool selection menu for `agm edit auth` and `agm edit mcp` commands when tool not specified
- Full help text display when required command parameters are missing (instead of brief error)
- GitHub Actions release workflow for automated releases

### Fixed
- Fixed panic when running `agm` with no arguments - now shows help text instead

### Changed
- **BREAKING**: Unified edit command syntax from `agm edit <tool> <file_type>` to `agm edit <file_type> [tool]`
  - Old: `agm edit claude config`
  - New: `agm edit config claude`
- Version flag now uses lowercase `-v` instead of uppercase `-V`

### Migration Guide

**Edit Command Syntax Change:**
- Before (v0.1.0): `agm edit <tool> <file_type>`
- After (v0.1.1): `agm edit <file_type> [tool]`

Examples:
- `agm edit claude config` → `agm edit config claude`
- `agm edit gemini auth` → `agm edit auth gemini`
- `agm edit prompt` → **unchanged** (opens MASTER.md)
- `agm edit config` → **unchanged** (opens agm config.toml)

## [v0.1.0] - 2026-02-14

### Added
- Initial AGM (AI Agent Manager) v0.1.0 implementation
- Core commands: init, status, list, check, link, unlink, skills, edit
- Registry-driven tool configuration with 4 default tools (claude, gemini, copilot, opencode)
- Symlink management for prompts and skills directories
- Skills management: local path and git URL support
- Auto-update for skill repositories
- Editor integration with $EDITOR support
- Comprehensive test suite with 20 unit tests
- Full documentation: README.md and design doc
