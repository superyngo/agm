# Backlog — Done archive

Older Done rows moved verbatim from [BACKLOG.md](BACKLOG.md) (`docs.backlog-archive`), order kept.

| ID | Finding | Closed by |
|---|---|---|
| B1 | `agm tool link` deletes a tool's non-empty real `agents/` directory without migrating or announcing it (auto-answered `yes`) | `a0904d7` |
| B2 | `agm tool link` never links `commands`, while `unlink_all` and the Tool Manager do | `0bbacee` |
| B13 | C1: Migration deletes unrecognized tool content and the tool's copy of conflicting items | `a0904d7` |
| B14 | C2: `agm tool unlink` "copies back" symlinks, not content | `a0904d7` |
| B15 | C3: CLI and TUI unlink have contradictory semantics | `db19d2e` |
| B16 | H1: Source Manager keys UI state by `usize` group index across rescans | `4431017` |
| B17 | H2: Background task can wedge forever | `092d1f5` |
| B18 | H3: Uninstalled agents/commands come back on update | `3681ba2` |
| B19 | H4: `delete_source` blocklists every skill it unlinks | `3681ba2` |
| B20 | H5: `rename_source` is fragile and mis-handles Migrated sources | `3681ba2` |
| B21 | H6: Tool config editor can write a config AGM can't load | `092d1f5` |
| B22 | M1: `agm tool status` ignores `--config` | `092d1f5` |
| B23 | M2: Editors with arguments fail, and the TUI hides the failure | `092d1f5` |
| B24 | M3: Derived source names are never validated | `092d1f5` |
| B25 | M4: URL handling gaps | `092d1f5` |
| B26 | M5: git can prompt on the TUI's terminal | `092d1f5` |
| B27 | M6: Filesystem I/O inside render | `4431017` |
| B28 | M7: Bulk toggle mutates `install_status` in memory without rescanning | `0bbacee` |
| B29 | M8: Delete/rename/toggle/refresh allowed while a background git task runs | `0bbacee` |
| B30 | M9: `link_all`/`unlink_all` abort on the first error | `0bbacee` |
| B31 | M10: `handle_blocked_link` claims "restored backup" after an ignored restore failure | `a2ffc23` |
| B32 | M11: Agent-only/command-only sources are rejected | `c052d23` |
| B33 | M12: `agm source add <local path>` ignores agents and commands | `c052d23` |
| B34 | L1: `collapse_all` forgets `expanded_commands_sources` | `092d1f5` |
| B35 | L2: `select_all_in_group` counts only visible rows → 0 on a collapsed source | `a2ffc23` |
| B36 | L3: Footer advertises `d del` / `r rename` on rows where they are no-ops | `a2ffc23` |
| B37 | L4: `linker::check_*_link` classifies a missing target reached via a relative/uncanonical | `c052d23` |
| B38 | L5: Prompt backup `with_extension("<ts>.bak")` drops `.md` and can collide within one second | `092d1f5` |
| B39 | L6: Dead interactivity: `let yes = true` makes six `prompt_yes_no` calls unreachable | `0bbacee` |
| B41 | L8: Blocklist writes swallow errors | `3681ba2` |
| B42 | L9: `init::run` loads config twice | `d4d0717` |
| B47 | S5: Source screen modal state is 7 loose fields | `c8f197a` |
| B48 | S6: Shared TUI helpers duplicated | `d4d0717` |
| B49 | S7: One "does this link point at X?" idiom, seven copies | `72bb39f` |
| B50 | S8: `skills.rs` mixed responsibilities with tests mid-file (tests moved to the end; module split → Watching B53) | `092d1f5` |
| B40 | L7: column padding counted bytes and `TextInput` did not scroll horizontally | `ef06f49` |
| B3 | `agm source list` omits commands | `b3b5a57` |
| B4 | `agm init` tells the user to run `agm link`, which does not exist | `d4d0717` |
| B5 | Log popup ignores `⏎`/`␣` (callers drop `PopupAction::Close`) unlike every other scrollable popup | `b3b5a57` |
| B6 | Help panel lists `Ctrl+C` for the Source screen only; `shell::run` handles it on both | `b3b5a57` |
| B7 | `ToolConfig::resolve_path` is dead (`#[allow(dead_code)]`, test-only) and diverges from the runtime resolver | `1f91fe9` |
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
| B56 | C1: `agm tool link` deletes a prompt it cannot read (non-UTF-8 or no permission), no backup | `26b4b93` |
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
| B64 | M3: `local` and `agm_tools` accepted as source names | `60ee125` |
| B67 | M6: central path change in the Tool tab does not reach the Source tab | `e146b02` |
| B68 | M7: TUI config save replaces a symlinked config and overwrites outside edits | `e88b050` |
| B69 | M8: `agm source update` exits 0 when pulls fail | `595d3b7` |
| B76 | L1: failed install clears the Blocklist entry | `f77fb11` |
| B77 | L2: preload count wrong for `>-` and `\|-` descriptions | `c688396` |
| B78 | L3: "Clone removed" printed after a pull | `15550f3` |
| B79 | L4: typed URL discarded while a task runs | `7ad2539` |
| B80 | L5: I/O error in the TUI loop skips terminal restore | `cb516e8` |
| B81 | L6: dead code and a stale comment | `d0549a7` |
