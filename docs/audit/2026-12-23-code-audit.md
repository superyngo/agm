# Code Audit Report — agm v0.18.0
Status: Resolved (2026-12-23)
Summary: Fix the 28 findings below (BACKLOG B56–B83), data loss first.
Date: 2026-12-23 · Commit: `5074667` · Scope: `src/`, `tests/`, `Cargo.*`, `.github/`, `docs/reference/`, `README.md`
Depth: standard, all six dimensions. No tracked file was changed.

Evidence: **✅ reproduced** on `target/debug/agm` (macOS, throwaway homes) · **✔ read** in the code, not run.
TUI cases were driven through a real pty. Line numbers are from the commit above.
Step 1 of the action plan (H5, C1, H3, H4, M1) is fixed; H3 and H4 were reproduced on a Windows CI runner first.
Step 2 (H1, H2, M2, M4, M5) is fixed.
Step 3 (M3, M6, M7, M8, L1–L8, `cargo update`) is fixed; L5 was reproduced on macOS with redirected input.
Step 4: M9–M12 and M14 are fixed (M10 was tried with a draft release); the rest of M13 moved to BACKLOG Watching (B74).
BACKLOG IDs: C1 = B56 · H1–H5 = B57–B61 · M1–M14 = B62–B75 · L1–L8 = B76–B83.
Effort: XS < S < M < L (relative size, not time).

## Executive Summary
- Health: **6.5/10**. Clippy, rustfmt and all 217 tests are clean; the September structure work held.
  The remaining defects sit in migration/unlink edge cases that no test reaches.
- Critical 1 · High 5 · Medium 14 · Low 8
- Top 3: **C1** link deletes unreadable prompts · **H1** unlink→link multiplies the store · **H5** no CI before a release tag

## Findings

### Integrity & Correctness

#### 🔴 Critical
- **C1 ✅ `agm tool link` permanently deletes a prompt it cannot read.** `src/main.rs:214`
  - `read_to_string(link).unwrap_or_default()` turns "not UTF-8" or "permission denied" into "blank", and blank files are deleted.
    No backup, no message, exit 0. Big5 and UTF-16 files (Windows Notepad / PowerShell) qualify.
  - Fix: treat a file as blank only when the read succeeds; otherwise rename to `.bak`. The TUI already always backs up
    (`handle_blocked_link`), so this is the residual of Watching item B54. **XS**

#### 🔴 High
- **H1 ✅ Unlink then link multiplies the Central store.** `src/skills.rs:1180`, `:1283`
  - Unlink leaves real copies in every tool; the next link migrates each copy as a new item because the name is taken.
    2 tools + 1 skill: 1 → 3 → 7 → 15 skills over three cycles. Disable + enable in the TUI does the same.
    First cycle = skills × (1 + tools). `docs/reference/config.md:92` recommends this exact sequence.
  - Fix: when the store already has an item of that name with identical content, do not import it. Test: cycle is idempotent. **S–M**
- **H2 ✅ Migration breaks skills that are relative symlinks.** `src/skills.rs:1197` (same pattern for .md items, `:1303`)
  - `~/.claude/skills/foo -> ../../.agents/skills/foo` is moved as-is, dangles, is reported as migrated, and the next link prunes it.
    The original content survives, but the skill disappears from every tool.
  - Fix: for a symlinked item, link the store to its resolved target instead of renaming the symlink. **S**
- **H3 Unlink never checks that the link belongs to AGM.** `src/main.rs:373`, `src/linker.rs:191`, `:216`
  - ✅ A user's own symlink (status `wrong`) is removed and replaced by a copy of AGM's content.
  - ✔ Windows, not run: any plain file at the prompt path is assumed to be our hardlink, so a never-linked `CLAUDE.md`, or one whose
    hardlink an editor's atomic save broke, is deleted and overwritten with the central prompt. That is data loss.
  - Fix: remove only when `check_link` returns `Linked` or `Broken` (it already uses `same_file`). The TUI already does this. **S**
- **H4 ✔ Windows, not run: installed agents and commands always show as `Conflict`.** `src/skills.rs:184`, `:404`
  - Status uses `read_link`, which fails on a hardlink; install uses `same_file`. So they cannot be uninstalled from the TUI, `delete_source`
    leaves them behind, and `rename_source` does not relink them.
  - Fix: fall back to `platform::same_file` for file links. Confirm on a Windows runner. **XS**
- **H5 ✔ No CI before a release tag.** `.github/workflows/release.yml`
  - The only workflow runs on tags, and only its Windows jobs run tests (`:189`); Linux and macOS binaries ship untested.
    v0.16.1 needed at least four tagged runs and v0.17.0 failed after tagging.
  - Fix: a push/PR workflow with fmt, clippy and tests on Linux, macOS, Windows. Do this first: it covers H3/H4. **S**

#### 🟡 Medium
- **M1 ✅ Link reports `ok` with a missing central prompt.** `src/main.rs:276`. The tool's prompt is backed up and replaced by a dangling link. Fix: refuse when the source is missing. **XS**
- **M2 ✅ A failed local `source add` leaves a partial copy that blocks the retry.** `src/skills.rs:895`, `:1108`. One dangling symlink aborts the copy; a symlink cycle copies about 30 nested levels first. Fix: copy to a staging directory, then rename; do not follow symlinks blindly. **S**
- **M3 ✅ `local` and `agm_tools` are accepted as source names.** `src/skills.rs:1563`. Renaming a repo to `local` makes its `.git` appear as a source and the repo unreachable. Fix: reject both names. **XS**
- **M4 ✅ CLI `source del agm_tools/<tool>` destroys the only copy without asking.** `src/main.rs:652`. The TUI requires typing `delete` for the same action. Fix: refuse without an explicit flag. **S**
- **M5 ✅ TUI shows `✓ Enabled` when migration failed.** `src/tui/tool.rs:1116`. The failure is only in the log. A failed copy-back after unlink (`:943`) is masked the same way. Fix: return a result from both. **S**
- **M6 ✅ Changing a central path in the Tool tab does not reach the Source tab.** `src/tui/source.rs:212`. `sync_config` keeps the old directories, even after F5; installs keep going to the old store. `tui.md:25` says otherwise. **XS**
- **M7 ✅ Saving config from the TUI damages it in two ways.** `src/config.rs:109`, `src/tui/tool.rs:1195`, `:1635`. A symlinked config (dotfiles) becomes a plain file, and edits made elsewhere while the TUI is open are overwritten. Fix: write through the resolved path; reload before saving. **S**
- **M14 ✔ Windows, not run: a pull leaves installed agents and commands on the old version.** `src/skills.rs:347`. Git replaces a changed file, which breaks the hardlink; the old copy stays in the store and reinstalling fails as a conflict. The H4 fix does not cover this. Fix: relink after a pull. **S**
- **M8 ✅ `agm source update` exits 0 when every repo failed.** `src/main.rs:493`. **XS**

### Security
- **M9 ✅ Opening the Source tab pulls every repo and installs whatever is new.** `src/tui/source.rs:201`. Skills, agents and commands pushed upstream reach every linked tool with no prompt. These are instructions an AI tool will follow. This is documented behavior. Owner decision (2026-12-23): list new items and let the user choose. **S**
- **M10 ✔ Release supply chain.** `release.yml:19-21`, `:103`, `:320`. Third-party actions use mutable tags with `contents: write` and `actions: write`; `cross` is installed from git HEAD; the tag input is interpolated into shell. Fix: pin SHAs, pin `cross`, drop `actions: write`, grant write only to the release job, pass inputs via `env`. **S**
- Dependencies: `cargo audit` lists 3 vulnerabilities, all `serde_json`, which is only a lockfile entry for a WASI dependency and is not compiled. Warnings: `anyhow` and `rustix` are fixed by `cargo update`; `lru` and `paste` come from ratatui 0.29; `chrono` is flagged unmaintained and used only for timestamps.
- No secrets in the reviewed files. The one `unsafe` block (`platform.rs:237`) looks sound.

### Testing
- **M11 Coverage is 47% of lines and lowest where files are changed:** `main.rs` 32%, `tui/tool.rs` 14%, `tui/source.rs` 2%, `status.rs` 2%, `shell.rs` 0%. None of C1–H4 had a test. Fix: turn each reproduced finding into a `tests/e2e.rs` case. **M**
  - `tests/cli.rs:59`, `:69` run `source del` / `source add` against the developer's real home (no `AGM_HOME`), and the second asserts nothing.

### Performance
- **M12 ✅ Every scan spawns `git` once per repo, on the UI thread.** `src/skills.rs:726`. 40 repos: 1.37 s for `agm tool status`, 0.25 s with git stubbed out. The TUI pays this on every refresh; `status` does not even use the URL. Fix: read `.git/config`, or fetch the URL only when shown. **S**

### Architecture & Maintainability
- **M13 ✔ Leftovers of S1–S3 (closed as B43–B45).** **M–L**, do it alongside the fixes above, not as a project of its own.
  - The four Features are still listed separately in `main.rs:132`, `tui/tool.rs:41`, `status.rs:35` and `config.rs`.
  - `linker` calls `skills` (`linker.rs:75`) and `skills` calls `linker` (`skills.rs:196`): a cycle the layering diagram does not show.
  - `SkillInfo` / `AgentInfo` / `CommandInfo` are identical, and the four store paths travel as separate arguments through about ten functions.
  - Link orchestration differs between CLI and TUI. C1, H3 and M5 are each a case of one side being right and the other wrong.
- 17 functions exceed 100 lines (max 162, `tui/source.rs:1388`); mostly linear, not urgent.
- Invariants that hold: no `#[cfg]` platform gates outside `platform.rs`; no printing in `tui/` or `skills.rs`.

#### 🟢 Low
- **L1 ✔** `install_skill` clears the Blocklist entry before it detects a conflict (`skills.rs:204`), so a failed install forgets the user's uninstall. **XS**
- **L2 ✔** Preload count returns 2 for `description: >-` and `|-` (`skills.rs:1431`). **XS**
- **L3 ✔** "Clone removed" is also printed after a pull, when nothing was removed (`skills.rs:1063`). **XS**
- **L4 ✔** A URL typed in the add prompt is discarded if the startup update is still running (`tui/source.rs:1619-1634`). **XS**
- **L5 ✔** An I/O error inside the TUI loop returns without restoring the terminal (`tui/shell.rs:55`). **XS**
- **L6 ✔** Dead code: `check_link_capability`, `spawn_with`, `TaskEvent::OperationResult`; stale "doesn't exist yet" comment (`tui/background.rs:89`). **XS**
- **L7 ✔** Doc drift: `cli.md:49`, `:88` and `sources.md:75`, `:92` omit commands (or agents); `sources.md:82` omits `ssh://` and `git://`; `AGENTS.md:4` says repo-guides 5.1.1, `CONTEXT.md` says 5.2.0. **XS**
- **L8 ✔** `README.md:27,32,52,77` still contain `YOUR_USERNAME`, so the install command fails as written; `CONTEXT.md` mentions a `LICENSE` that does not exist. **XS**

## Prioritized Action Plan
1. **Stop data loss, with CI first:** H5, then C1, H3, H4, M1. Each fix starts from its repro as a failing test.
2. **Make link/unlink safe to repeat:** H1, H2, M2, M4, M5.
3. **Small independent fixes:** M3, M6, M7, M8, L1–L8, `cargo update`.
4. **Then:** M9 (decided: list new items, user chooses), M10, M11, M12, M14, and M13 as code is touched.

## Metrics
- Rust files: 23 · 14,549 lines including tests
- Tests: 217 passed, 0 failed · Line coverage: 47.0% (regions 50.7%)
- Clippy: 0 warnings · rustfmt: clean · Functions > 100 lines: 17
- Findings: 1 Critical, 5 High, 14 Medium, 8 Low; 14 of the 20 Critical–Medium findings have a repro (H3 on Unix only)

## Limits
- Nothing was run on Windows or Linux. H4, M14 and the Windows half of H3 come from reading the code.
- TUI rendering, search and selection code was skimmed, not fully reviewed.
