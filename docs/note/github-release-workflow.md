# GitHub release workflow

What a tag-triggered release workflow should be allowed to do, and what it may depend on.

### 1. A release workflow is read-only except in the publish job, and pins its actions and tools to commits

The workflow gave every job `contents: write` and `actions: write`, used actions by mutable tag,
installed `cross` from the head of its repository, and pasted the manual tag input into a shell script
(M10). A changed upstream tag or a crafted input could thus alter a release. `5a71b5e` sets
`contents: read` for the workflow and `contents: write` in the publish job only, drops `actions: write`,
pins every action and `cross` to a commit with the version in a comment, sets
`persist-credentials: false` in the build jobs, and passes the tag input through `env` and checks its
form.

A manual draft release and the tag-triggered releases v0.19.0 and v0.19.1 succeeded this way, so
`actions: write` was not needed. The weakness was found by reading; no attack was tried. Nothing updates
the pins automatically, so they need a reminder or a bot. Not tested: a private repository.

- Sent (2026-12-25) → create-release-workflow: correct §Workflow Requirements, §Cross-Compilation and §Audit, which ask for workflow-wide write permissions, mutable action tags and an unpinned `cross`

## Cases

- [2026-12-23 code audit](../audit/2026-12-23-code-audit.md): M10
- [Backlog, Done](../plan/BACKLOG.md): B71
- [Release guide](../reference/releasing.md), §Pinned tools
