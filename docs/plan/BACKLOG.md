# Backlog
Status: In progress

The one living record of open work. Rows move to Done with the commit that closed them and are
never deleted. Evidence is file + symbol, never a line number. `Verified` is the date the row was
last checked against the tree — not when it was opened.

## Open

| ID | Opened | Verified | Pri | Finding | Evidence | Effort | Acceptance |
|---|---|---|---|---|---|---|---|
| B87 | 2026-12-23 | 2026-12-23 | Low | With a git `insteadOf` rule that changes the host or path, `agm source add <url>` of a repo already there fails with "belongs to a different repo", and `agm source del <url>` finds nothing. `agm source update` and deleting by name work. Reproduced on the real binary | `src/skills.rs` `repo_url`: `git remote get-url` returns the rewritten URL, compared with the typed one in `clone_or_pull` and `resolve_source_target` | XS | Both commands work with such a rule; the Source list shows the URL the user typed |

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
| B74: leftovers of S1–S3 (audit M13): the four **Feature**s listed in several places (`src/main.rs` `FEATURES`, `src/tui/tool.rs` `LinkField`, `src/status.rs`, `src/config.rs`), `linker`↔`skills` cycle (`src/linker.rs` `detach_copy`). The three identical Info structs were merged with B70 | Owner decision 2026-12-23: reduce as the code is touched, no standalone project | Next change to a **Feature** list or to `detach_copy` | 2026-12-23 |

## Done

| ID | Finding | Closed by |
|---|---|---|
| B80 | L5: I/O error in the TUI loop skips terminal restore | `cb516e8` |
| B81 | L6: dead code and a stale comment | `d0549a7` |
| B82 | L7: doc drift in cli.md, sources.md and the `AGENTS.md` guide version | `8244ba8` |
| B83 | L8: README install commands contain `YOUR_USERNAME`; no `LICENSE` | `379b723` |
| B70 | M9: opening the Source tab installs newly pushed items without asking. Owner decision 2026-12-23: list new items, user chooses | `4354aad` |
| B72 | M11: 47% line coverage; `tests/cli.rs` uses the developer's real home | `39b12d7` |
| B73 | M12: every scan spawns `git` per repo, on the UI thread | `55f9cd7` |
| B75 | M14: Windows pull breaks hardlinks, so installed agents/commands keep the old version | `ef93aff` |
| B85 | A real skill directory holding a relative link to something outside it (`shared -> ../_shared`) has that link broken when it is moved into the store (found while fixing B58; by reading) | `14a5788` |
| B71 | M10: release workflow supply chain (mutable action tags, broad permissions, `cross` from HEAD, tag input in shell) | `5a71b5e` |
