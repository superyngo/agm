# Files the user owns

What a tool has to respect when it links, moves, saves or deletes files that belong to the user.

### 1. Delete or replace a user's file only after proving that it is empty, a copy, or the tool's own

`agm tool link` read a prompt with `read_to_string(..).unwrap_or_default()`, so a file that was not
UTF-8 or not readable counted as blank and was deleted without a backup (C1, fixed in `26b4b93`).
`agm tool unlink` removed any link at a managed path, and on Windows any plain file there, without
checking that it led to the store (H3, fixed in `6e0dcfb`). In both cases "unknown" was handled like
"safe to delete". A failed read, a failed comparison or an unknown owner has to mean: keep the file, or
back it up. The comparison added in `f407d12` follows this: whatever cannot be read counts as different.

Reproduced on the real binary on macOS; the Windows half of H3 failed on a Windows CI runner before the
fix.

- Sent (2026-12-25) → wens-dev-principles: new `cli` rule, proof before a destructive step; unknown means keep or back up

### 2. Saving a config changes only the tool's own setting

The Tool Manager saved with a temp file and a rename. That replaced a symlinked `config.toml` (dotfiles)
with a plain file, and writing the copy held in memory overwrote edits made elsewhere while the TUI was
open (M7, fixed in `e88b050`). An atomic save therefore resolves the symlink first and stages next to the
real file; the file is read again before the save and only the changed setting is applied; a file that
does not parse is left alone.

Reproduced on macOS. Not covered: two programs saving at the same moment, and comments, which AGM still
drops when it saves. The symlink part is also lesson 4 of `~/repos/confy/docs/note/editing-user-files.md`,
which asks the user when the file changed outside; new here is that a settings change needs no question,
because it can be applied to the file as it is now.

- Sent (2026-12-25) → wens-dev-principles: new `cli` rule on saving a config: symlink kept, outside edits kept, invalid file not overwritten

### 3. A Windows hardlink is not a symlink: compare identity, and link again after a replacement

Where symlinks need a privilege, a file link on Windows can be a hardlink. Three faults followed from
treating it like a symlink:

- `read_link` fails on it, so installed items showed as `Conflict` and could not be uninstalled (H4,
  fixed in `6b1834e` by comparing file identity).
- It looks like any plain file, so a plain file at the expected path does not prove that it is the
  tool's link (H3, fixed in `6e0dcfb`).
- Whatever replaces the file instead of writing into it breaks the link: a `git pull`, or an editor's
  atomic save. The other name silently keeps the old content (M14, fixed in `ef93aff`: note the links
  before the pull, link again after it).

The first two failed on a Windows CI runner before the fix. The third was only simulated, by renaming a
new file over the old one in a unit test; no real pull was run on Windows.

- Sent (2026-12-25) → rust-crossplatform-app: platform practices gain the behavior of Windows hardlinks used as file links

### 4. Before moving a user's directory, handle the relative links in it

A relative symlink resolves from where it stands, so moving it breaks it. Migration moved a skill that
was itself a relative symlink; it dangled, was reported as migrated, and the next link pruned it (H2,
fixed in `376ca31`). That fix missed links inside a real skill directory that lead out of it (B85, fixed
in `14a5788`). There are three cases to check: the item is a link, the item contains links that leave it,
and items link to each other. A target outside the moved directory is linked by absolute path, never
moved; a target that moves too is copied, before anything moves.

H2 was reproduced on macOS. B85 was found by reading the code and is covered by an e2e test.

- Sent (2026-12-25) → wens-dev-principles: new `cli` rule on relative links when moving a user's files

### 5. Test a command and its inverse over several cycles, not once

Unlink leaves real copies in each tool, and the next link imported every copy as a new item because its
name was taken. With two tools, one skill became 3, 7, then 15 over three cycles, and the reference
documentation recommended that very sequence (H1, fixed in `f407d12`). Each command was correct on its
own; only repeating the pair shows the growth. Run do, undo, do again more than once and assert that the
state after each cycle is the same.

Reproduced on the real binary on macOS.

- Sent (2026-12-25) → wens-dev-principles: new `debug` rule on testing inverse commands over repeated cycles

## Cases

- [2026-12-23 code audit](../audit/2026-12-23-code-audit.md): C1, H1–H4, M7, M14
- [Backlog, Done](../plan/BACKLOG.md): B75, B85; [archive](../plan/BACKLOG-done.md): B56–B60, B68
