# Where FreeHand keeps its configuration

Microsoft FreeHand (`freehand-ai`, <https://github.com/microsoft/FreeHand>), read from the source of the
installed 0.1.6 on 2026-12-27. 0.2.0 was already announced then and has not been read.

## User level

Everything is under `$FREEHAND_HOME`, by default `~/.freehand`.

| What | Path | Defined in |
|---|---|---|
| Prompt, loaded in every session | `AGENTS.md` (fixed name, no `CLAUDE.md` fallback) | `session.py` `user_file` |
| Skills | `skills/<name>/SKILL.md` | `session.py` `skill_dirs` |
| Slash commands | `commands/*.md` | `usercommands.py` `command_dirs` |
| Settings | `config.json` | `session.py` `settings_path` |
| MCP servers | `mcp_servers` in `config.json`; no file of their own | `mcp.py` `servers` |
| Hooks | `hooks` in `config.json` (`pre_bash`, `post_bash`, `post_turn`) | `hooks.py` |
| Credentials | `auth.json`, mode 0600 | `runtime/auth.py` |

There is no agents directory. The rest is runtime data and not for sharing: `sessions/`, `trace/`, `snapshots/`,
`trash/`, `workspaces/`, `worktrees/`, `mcp/` (sockets), `models.json`, `history`, `update.json`, `web.json`.

## Project level

- `AGENTS.md` from the git root down to the working directory; where one is missing, the names in the setting
  `instruction_fallbacks` (default `CLAUDE.md`).
- Skills in `.agents/skills/` and `.freehand/skills/`, commands in `.freehand/commands/`, at the git root and the
  working directory. A project skill replaces a user skill of the same name.
- All of these load only in a folder marked `trusted` under `projects` in `config.json`.
- A repository cannot add MCP servers or hooks.

## What to know when sharing files with it

- **Links work.** With `AGENTS.md`, `skills` and `commands` as symlinks, all three load. Backups beside them
  (`AGENTS.<time>.bak`, `skills.agm-<time>.bak`, `commands.agm-<time>.bak`) do not. Tested with FreeHand's own
  loaders in a temporary home on macOS.
- **Do not link `config.json`.** FreeHand saves it with a temporary file and a rename (`session.py`
  `_atomic_write_json`), which replaces a symlink with a plain file. It also mixes shareable settings
  (`mcp_servers`, `hooks`) with the state of one machine (`projects`, `connections`). AGM does not link it; it only
  opens it for editing.
- **The web page writes through a linked `skills`.** Saving a skill there writes into the shared store, and removing
  one deletes its `SKILL.md` for good, for every tool (`workbench.py`, action `skill`). Only real directories in the
  store are affected; a skill that is itself a link to somewhere else is refused. By reading, not tested.
- **Claude as the backend does not bring Claude Code's files.** FreeHand starts `claude` with an empty
  `--setting-sources` and `--strict-mcp-config`, so user files meant for it have to be in `~/.freehand`. Seen on the
  command line of the running process.
