# Backlog
Status: In progress

The one living record of open work. Rows move to Done with the commit that closed them and are
never deleted. Evidence is file + symbol, never a line number. `Verified` is the date the row was
last checked against the tree — not when it was opened.

## Open

| ID | Opened | Verified | Pri | Finding | Evidence | Effort | Acceptance |
|---|---|---|---|---|---|---|---|
| B88 | 2026-12-25 | 2026-12-25 | P3 | Release workflow, behind `create-release-workflow` 1.4.0: the gnu builds run on `ubuntu-latest` and ask for glibc 2.39, so they do not start on Debian 12 or Ubuntu 22.04; the musl files do not have this limit; publishing does not wait for the tests on Linux and macOS | `.github/workflows/release.yml` `build` matrix, `release` `needs: build`; v0.19.1 aarch64 on `debian:12-slim`: `GLIBC_2.39 not found`, and a build of the same version on Ubuntu 22.04 starts there | S | gnu legs name their image and check their glibc; the release text names the musl file first; the `release` job needs a test job |
| B89 | 2026-12-26 | 2026-12-26 | P3 | Backups are kept beside the original in the tool's own config folder (`~/.claude/commands.agm-<time>.bak`, `~/.claude/CLAUDE.<time>.bak`) and pile up there. If a tool loads such a folder whole, it loads the backup too, as wenv found with `~/.bashrc.d`. By reading; whether any supported tool does so was not tested, except FreeHand 0.1.6, which does not (2026-12-27, [note](../note/freehand-config-layout.md)) | `src/linker.rs` `backup_path` (used in `src/main.rs` `prepare_link` and `src/tui/tool.rs`); `src/skills.rs` `finish_migration_dir` | S | Known for each supported tool whether it loads a `.bak` beside its prompt, skills, agents or commands; if one does, or the owner prefers it, backups go to agm's own state folder under the full path (`wens-dev-principles files.backup-elsewhere`) |
| B90 | 2026-12-27 | 2026-12-27 | P3 | FreeHand's home can be moved with `FREEHAND_HOME`, but the default `config_dir` is fixed at `~/.freehand`, and `config_dir` expands only `~`, not `$VAR`. With the variable set, AGM links into the wrong folder or shows FreeHand as not found, until `config_dir` is edited by hand | `src/config.rs` `ToolConfig::resolved_config_dir` (calls `expand_tilde`, while `resolve_path` calls `expand_path`) | S | Decided whether AGM follows such variables; if so, `config_dir` resolves them and falls back to the default when they are unset |

## Pending verification

| ID | Opened | Item | How to verify |
|---|---|---|---|
| B91 | 2026-12-27 | FreeHand entry on a real install. Checked so far in a temporary home only, against FreeHand 0.1.6 | Add `[tools.freehand]` to the real `config.toml` (defaults only seed a fresh one), run `agm tool link`, start a new FreeHand session and see the shared prompt, skills and commands in it; read the paths again on 0.2.0 |

## Awaiting external

_None._

## Watching

| Item | Why not now | Trigger | Re-read |
|---|---|---|---|
| B53: `src/skills.rs` module split not done (residual of B50 / audit §S8) | Tests already moved to the end; a split is churn without a feature driving it | Next feature that adds a responsibility to `src/skills.rs` | 2026-11-20 |
| B54: blocked-link orchestration still lives in the Tool Manager only (`src/tui/tool.rs` `ToolApp::handle_blocked_link`) — residual of B45 / audit §S3 | Migration dispatch and TOML splicing are shared; the CLI path works; B56 and B62 changed both sides by one condition each, not enough to merge them | Next change to blocked-link handling in either front-end | 2026-12-23 |
| B55: linear render/hint builders slightly over the 100-line lint — residual of B46 / audit §S4 | Linear builders; splitting them adds indirection | `clippy::too_many_lines` enabled, or a builder grows further | 2026-11-20 |
| B74: leftovers of S1–S3 (audit M13): the four **Feature**s listed in several places (`src/main.rs` `FEATURES`, `src/tui/tool.rs` `LinkField`, `src/status.rs`, `src/config.rs`), `linker`↔`skills` cycle (`src/linker.rs` `detach_copy`). The three identical Info structs were merged with B70 | Owner decision 2026-12-23: reduce as the code is touched, no standalone project | Next change to a **Feature** list or to `detach_copy` | 2026-12-23 |

## Done

| ID | Finding | Closed by |
|---|---|---|
| B82 | L7: doc drift in cli.md, sources.md and the `AGENTS.md` guide version | `8244ba8` |
| B83 | L8: README install commands contain `YOUR_USERNAME`; no `LICENSE` | `379b723` |
| B70 | M9: opening the Source tab installs newly pushed items without asking. Owner decision 2026-12-23: list new items, user chooses | `4354aad` |
| B72 | M11: 47% line coverage; `tests/cli.rs` uses the developer's real home | `39b12d7` |
| B73 | M12: every scan spawns `git` per repo, on the UI thread | `55f9cd7` |
| B75 | M14: Windows pull breaks hardlinks, so installed agents/commands keep the old version | `ef93aff` |
| B85 | A real skill directory holding a relative link to something outside it (`shared -> ../_shared`) has that link broken when it is moved into the store (found while fixing B58; by reading) | `14a5788` |
| B71 | M10: release workflow supply chain (mutable action tags, broad permissions, `cross` from HEAD, tag input in shell) | `5a71b5e` |
| B86 | GitHub Release page showed the commit message instead of the tag's notes; confirmed on the v0.19.0 page | `f707bc0` |
| B87 | With a git `insteadOf` rule that changes the host or path, `agm source add <url>` of a repo already there fails with "belongs to a different repo", and `agm source del <url>` finds nothing. `agm source update` and deleting by name work. Reproduced on the real binary | `e883077` |
