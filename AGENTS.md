<!-- repo-guides template instructions v9 @5.11.0 -->
# AGENTS — agm

Start at [CONTEXT.md](CONTEXT.md). Guide: repo-guides 5.11.0, Profile: dev.
Follow the conduct of that profile (`repo-guides` skill, references/profiles/dev.md).
User-level instructions win a contradiction with this file, except for `conduct.no-destroy`,
`conduct.no-secrets`, `conduct.backup-outside-git`, and `ops.remote-gate`: there the stricter applies.

## Pinned MUST rules

- `conduct.record-now` — write findings, decisions, follow-ups to their file in the same turn.
- `conduct.align-done` — state facts, unknowns, what done looks like and how it is checked; confirm understanding before execution (pure questions exempt).
- `conduct.approve-change` — every change waits for explicit approval, except records `conduct.record-now` requires and kinds listed under `## Authorized without asking`; an approved plan covers only its listed steps.
- `conduct.scratch-not-evidence` — committed docs never cite gitignored scratch.
- `conduct.no-destroy` — no permanent deletion unless the owner names it; trash or archive.
- `conduct.verify-real` — claim done only after checking the real result, not an exit code.
- `conduct.no-secrets` — no secret written or printed; never guess one; ask the owner.
- `conduct.backup-outside-git` — back up anything git does not track before changing it.
- `conduct.task-commit` — each task ends with its changelog entry, docs, and one commit before the next.
- `conduct.service-inbox` — if the repo has or reads a service inbox, triage it at session start, before other work.
- `dev.plan-before-code` — before writing code, present the plan (files, approach, checks) and wait for approval.
- `dev.bugfix-report` — a bug fix starts with a diagnosis report that ends the turn and waits for approval; no fix is exempt.

## This repo

- Host or cross-repo facts this repo lacks: `~/.config/repo-guides/index.md`, if it exists (`docs.host-index`).
- No printing below the interface layer: anything reachable from `src/tui/` returns messages instead of writing to stdout or stderr ([ADR 0005](docs/adr/0005-ratatui-tui-as-primary-interface.md)).
- No `#[cfg(unix)]` / `#[cfg(windows)]` outside `src/platform.rs`; `#[cfg(test)]` is not a platform gate ([ADR 0003](docs/adr/0003-platform-abstraction-for-windows-links.md)).
- Never widen destruction: keep destructive handling in the caller, and keep it announced; what `linker` refuses is in [linking.md](docs/reference/linking.md).
- Verify link changes on the real binary, not only in unit tests.
- Commands, architecture and code conventions: [architecture.md](docs/reference/architecture.md).
