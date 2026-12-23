# Backlog
Status: In progress

The one living record of open work. Rows move to Done with the commit that closed them and are
never deleted. Evidence is file + symbol, never a line number. `Verified` is the date the row was
last checked against the tree — not when it was opened.

## Open

B56–B83 come from the [2026-12-23 code audit](../audit/2026-12-23-code-audit.md).

| ID | Opened | Verified | Pri | Finding | Evidence | Effort | Acceptance |
|---|---|---|---|---|---|---|---|
| B56 | 2026-12-23 | 2026-12-23 | Critical | C1: `agm tool link` deletes a prompt it cannot read (non-UTF-8 or no permission), no backup | `src/main.rs` `prepare_link` | XS | Unreadable prompt ends up in a `.bak`; e2e test |
| B57 | 2026-12-23 | 2026-12-23 | High | H1: unlink then link re-imports every item once per tool | `src/skills.rs` `migrate_tool_dir_quiet`, `migrate_md_dir_quiet` | S–M | Store item count unchanged after an unlink/link cycle; e2e test |
| B58 | 2026-12-23 | 2026-12-23 | High | H2: migrating a relative symlinked item leaves it dangling, then pruned | `src/skills.rs` `migrate_tool_dir_quiet`, `migrate_md_dir_quiet` | S | Item still resolves after two links; e2e test |
| B59 | 2026-12-23 | 2026-12-23 | High | H3: unlink removes links and (Windows) plain files that are not AGM's | `src/main.rs` `unlink_tool`; `src/linker.rs` `remove_link`, `remove_link_quiet` | S | Foreign link and never-linked prompt untouched; e2e test green on Windows |
| B60 | 2026-12-23 | 2026-12-23 | High | H4: Windows shows installed agents/commands as `Conflict` | `src/skills.rs` `link_points_to`, `check_md_install_status` | XS | Status is `Installed` after install; unit test green on Windows |
| B61 | 2026-12-23 | 2026-12-23 | High | H5: no CI on push/PR; Linux and macOS never run tests | `.github/workflows/release.yml` | S | fmt, clippy and tests run on Linux, macOS and Windows for each push/PR |
| B62 | 2026-12-23 | 2026-12-23 | Medium | M1: link backs up the prompt and creates a dangling link when the central prompt is missing | `src/main.rs` `prepare_link`; `src/tui/tool.rs` `handle_blocked_link` | XS | Tool prompt untouched, link reports failure; e2e test |
| B63 | 2026-12-23 | 2026-12-23 | Medium | M2: failed local `source add` leaves a partial copy that blocks the retry | `src/skills.rs` `add_local_copy`, `copy_dir_recursive` | S | Failed add leaves nothing behind |
| B64 | 2026-12-23 | 2026-12-23 | Medium | M3: `local` and `agm_tools` accepted as source names | `src/skills.rs` `validate_source_name` | XS | Both rejected by add and rename |
| B65 | 2026-12-23 | 2026-12-23 | Medium | M4: CLI `source del agm_tools/<tool>` deletes the only copy without asking | `src/main.rs` `source_del` | S | Refused without an explicit confirmation |
| B66 | 2026-12-23 | 2026-12-23 | Medium | M5: TUI reports success when migration or copy-back failed | `src/tui/tool.rs` `execute_toggle_feature`, `recover_after_unlink` | S | Failures counted and shown |
| B67 | 2026-12-23 | 2026-12-23 | Medium | M6: central path change in the Tool tab does not reach the Source tab | `src/tui/source.rs` `sync_config` | XS | Source tab uses the new directories at once |
| B68 | 2026-12-23 | 2026-12-23 | Medium | M7: TUI config save replaces a symlinked config and overwrites outside edits | `src/config.rs` `save_to`; `src/tui/tool.rs` section editor | S | Symlink kept; outside edit survives a save |
| B69 | 2026-12-23 | 2026-12-23 | Medium | M8: `agm source update` exits 0 when pulls fail | `src/main.rs` `source_update` | XS | Non-zero exit on any failed pull |
| B70 | 2026-12-23 | 2026-12-23 | Medium | M9: opening the Source tab installs newly pushed items without asking. Owner decision 2026-12-23: list new items, user chooses | `src/tui/source.rs` `do_update`; `src/skills.rs` `update_all_with_progress` | S | Opening the tab installs nothing new; new items are listed until chosen. Settle CLI `source add`/`update` in the plan |
| B71 | 2026-12-23 | 2026-12-23 | Medium | M10: release workflow supply chain (mutable action tags, broad permissions, `cross` from HEAD, tag input in shell) | `.github/workflows/release.yml` | S | Actions and `cross` pinned; write access only in the release job |
| B72 | 2026-12-23 | 2026-12-23 | Medium | M11: 47% line coverage; `tests/cli.rs` uses the developer's real home | `tests/e2e.rs`; `tests/cli.rs` | M | Each reproduced finding has an e2e test; all tests set `AGM_HOME` |
| B73 | 2026-12-23 | 2026-12-23 | Medium | M12: every scan spawns `git` per repo, on the UI thread | `src/skills.rs` `resolve_repo_url`, `scan_all_sources` | S | `tool status` spawns no `git` |
| B74 | 2026-12-23 | 2026-12-23 | Medium | M13: leftovers of S1–S3: repeated Feature lists, `linker`↔`skills` cycle, identical Info structs | `src/main.rs` `FEATURES`; `src/tui/tool.rs` `LinkField`; `src/status.rs`; `src/config.rs`; `src/linker.rs` `detach_copy` | M–L | Reduced as the code is touched; no standalone project |
| B75 | 2026-12-23 | 2026-12-23 | Medium | M14: Windows pull breaks hardlinks, so installed agents/commands keep the old version | `src/skills.rs` `install_md_item`, `update_all_with_progress` | S | Changed item is relinked after a pull; test green on Windows |
| B76 | 2026-12-23 | 2026-12-23 | Low | L1: failed install clears the Blocklist entry | `src/skills.rs` `install_skill` | XS | Entry kept when install fails |
| B77 | 2026-12-23 | 2026-12-23 | Low | L2: preload count wrong for `>-` and `\|-` descriptions | `src/skills.rs` `extract_key_value_chars` | XS | Full description counted |
| B78 | 2026-12-23 | 2026-12-23 | Low | L3: "Clone removed" printed after a pull | `src/skills.rs` `clone_or_pull` | XS | Message matches what happened |
| B79 | 2026-12-23 | 2026-12-23 | Low | L4: typed URL discarded while a task runs | `src/tui/source.rs` `do_add_submit` | XS | Input kept |
| B80 | 2026-12-23 | 2026-12-23 | Low | L5: I/O error in the TUI loop skips terminal restore | `src/tui/shell.rs` `run` | XS | Terminal restored on every exit path |
| B81 | 2026-12-23 | 2026-12-23 | Low | L6: dead code and a stale comment | `src/platform.rs` `check_link_capability`; `src/tui/background.rs` `spawn_with`, `OperationResult` | XS | Removed |
| B82 | 2026-12-23 | 2026-12-23 | Low | L7: doc drift in cli.md, sources.md and the `AGENTS.md` guide version | `docs/reference/cli.md`, `docs/reference/sources.md`, `AGENTS.md` | XS | Docs match the code |
| B83 | 2026-12-23 | 2026-12-23 | Low | L8: README install commands contain `YOUR_USERNAME`; no `LICENSE` | `README.md`, `CONTEXT.md` | XS | Install command works; licence settled by the owner |

## Pending verification

_None._

## Awaiting external

_None._

## Watching

| Item | Why not now | Trigger | Re-read |
|---|---|---|---|
| B53: `src/skills.rs` module split not done (residual of B50 / audit §S8) | Tests already moved to the end; a split is churn without a feature driving it | Next feature that adds a responsibility to `src/skills.rs` | 2026-11-20 |
| B54: blocked-link orchestration still lives in the Tool Manager only (`src/tui/tool.rs` `ToolApp::handle_blocked_link`) — residual of B45 / audit §S3 | Migration dispatch and TOML splicing are shared; the CLI path works | Next change to blocked-link handling in either front-end | 2026-11-20 |
| B55: linear render/hint builders slightly over the 100-line lint — residual of B46 / audit §S4 | Linear builders; splitting them adds indirection | `clippy::too_many_lines` enabled, or a builder grows further | 2026-11-20 |

## Done

| ID | Finding | Closed by |
|---|---|---|
| B8 | Linker unit tests miss `Broken`, create-refusal (`Wrong`/`Blocked`), and remove-refusal branches | `7bbeb7b` |
| B10 | The only test pinning "git output never reaches stdout" is `#[ignore]` (needs network) | `7bbeb7b` |
| B11 | Code breaks two ADR rules: `#[cfg]` outside `platform.rs` (ADR 0003) and printing reachable from `tui/` (ADR 0005) | `7bbeb7b` |
| B12 | Footer is fixed at 3 rows (1 content line), so the Source Manager's two-line branch never runs: background `⟳` progress and the selection count are never drawn | `0d8a2dd` |
| B43 | S1: Skill/Agent/Command are copy-pasted, not modeled | `1783814` |
| B44 | S2: The four Features are hand-unrolled | `441fe9d` |
| B45 | S3: Orchestration lives in two front-ends (residual → Watching B54) | `1190538` |
| B46 | S4: giant functions (residual → Watching B55) | `42cbda1` |
| B51 | v0.17.0 Windows release jobs failed `link_creates_missing_parent_of_nested_feature_dir`: `dirs::home_dir` ignores `HOME` on Windows, so e2e ran on the real home ([debug note](../debug/2026-11-17-windows-nested-feature-link.md)); verified by the green v0.17.1 Release Build run 44029347488 | `23e9bca` |
| B52 | `link_migrates_existing_agents_instead_of_deleting` failed only on `i686-pc-windows-msvc` in the v0.17.0 run; same real-home cause, i686 job green in the v0.17.1 run | `23e9bca` |
