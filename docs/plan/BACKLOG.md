# Backlog
Status: In progress

The one living record of open work. Rows move to Done with the commit that closed them and are
never deleted. Evidence is file + symbol, never a line number. `Verified` is the date the row was
last checked against the tree — not when it was opened.

## Open

B56–B83 come from the [2026-12-23 code audit](../audit/2026-12-23-code-audit.md).

| ID | Opened | Verified | Pri | Finding | Evidence | Effort | Acceptance |
|---|---|---|---|---|---|---|---|
| B64 | 2026-12-23 | 2026-12-23 | Medium | M3: `local` and `agm_tools` accepted as source names | `src/skills.rs` `validate_source_name` | XS | Both rejected by add and rename |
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
| B85 | 2026-12-23 | 2026-12-23 | Low | A real skill directory holding a relative link to something outside it (`shared -> ../_shared`) has that link broken when it is moved into the store (found while fixing B58; by reading) | `src/skills.rs` `move_into_store` | S | The inner link still resolves after `agm tool link`; e2e test |

## Pending verification

| Item | Closed by | Verifies when | Fallback |
|---|---|---|---|
| B86 — GitHub Release page showed the commit message instead of the tag's notes: `actions/checkout` before v6.0.2, without a `ref:` input, replaces the annotated tag with its commit. The publish job in `.github/workflows/release.yml` now fetches the tag again before reading it | `fix: show the tag's notes on the GitHub Release page` (2026-12-23) | The next release's page shows the tag's notes without a manual edit | `gh release edit <tag> --notes-file <file>` |

## Awaiting external

_None._

## Watching

| Item | Why not now | Trigger | Re-read |
|---|---|---|---|
| B53: `src/skills.rs` module split not done (residual of B50 / audit §S8) | Tests already moved to the end; a split is churn without a feature driving it | Next feature that adds a responsibility to `src/skills.rs` | 2026-11-20 |
| B54: blocked-link orchestration still lives in the Tool Manager only (`src/tui/tool.rs` `ToolApp::handle_blocked_link`) — residual of B45 / audit §S3 | Migration dispatch and TOML splicing are shared; the CLI path works; B56 and B62 changed both sides by one condition each, not enough to merge them | Next change to blocked-link handling in either front-end | 2026-12-23 |
| B55: linear render/hint builders slightly over the 100-line lint — residual of B46 / audit §S4 | Linear builders; splitting them adds indirection | `clippy::too_many_lines` enabled, or a builder grows further | 2026-11-20 |

## Done

| ID | Finding | Closed by |
|---|---|---|
| B59 | H3: unlink removes links and (Windows) plain files that are not AGM's | `6e0dcfb` |
| B60 | H4: Windows shows installed agents/commands as `Conflict` | `6b1834e` |
| B61 | H5: no CI on push/PR; Linux and macOS never run tests | `9a6a0d1` |
| B62 | M1: link backs up the prompt and creates a dangling link when the central prompt is missing | `c9ec8a8` |
| B57 | H1: unlink then link re-imports every item once per tool | `f407d12` |
| B58 | H2: migrating a relative symlinked item leaves it dangling, then pruned | `376ca31` |
| B63 | M2: failed local `source add` leaves a partial copy that blocks the retry | `16a3d7a` |
| B65 | M4: CLI `source del agm_tools/<tool>` deletes the only copy without asking | `4ef4c67` |
| B66 | M5: TUI reports success when migration or copy-back failed | `30d2712` |
| B84 | With the central prompt missing, the Tool Manager still creates a dangling link when the tool has no prompt or a `wrong` link (found while fixing B62; by reading) | `30d2712` |
