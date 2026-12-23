// End-to-end tests run the real binary against a throwaway $HOME.
#![allow(deprecated)]
use assert_cmd::Command;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

fn agm(home: &Path) -> Command {
    let mut c = Command::cargo_bin("agm").unwrap();
    c.env("HOME", home).env("AGM_HOME", home);
    c
}

fn setup() -> TempDir {
    let home = tempfile::tempdir().unwrap();
    agm(home.path()).arg("init").assert().success();
    fs::create_dir_all(home.path().join(".claude")).unwrap();
    home
}

fn write(p: &Path, s: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap();
}

/// Every file under `root` (recursive, following nothing) whose content equals `content`.
fn find_content(root: &Path, content: &str) -> bool {
    let Ok(rd) = fs::read_dir(root) else {
        return false;
    };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(m) = fs::symlink_metadata(&p) else {
            continue;
        };
        if m.is_dir() {
            if find_content(&p, content) {
                return true;
            }
        } else if m.is_file() && fs::read_to_string(&p).is_ok_and(|s| s == content) {
            return true;
        }
    }
    false
}

#[test]
fn link_keeps_unrecognised_files_and_conflicting_copy() {
    let home = setup();
    let h = home.path();
    let skills = h.join(".claude/skills");
    write(&skills.join("real/SKILL.md"), "real-skill");
    write(&skills.join("notes-dir/important.txt"), "important-notes");
    write(&skills.join("README.md"), "readme-body");
    write(&skills.join("dup/SKILL.md"), "tool-edited-dup");
    // `dup` already exists in the tool's store dir with different content.
    write(
        &h.join(".local/share/agm/source/agm_tools/claude/dup/SKILL.md"),
        "store-dup",
    );

    agm(h).args(["tool", "link"]).assert().success();

    for c in [
        "important-notes",
        "readme-body",
        "tool-edited-dup",
        "real-skill",
    ] {
        assert!(find_content(h, c), "content {c:?} was lost");
    }
    // On Windows without developer mode, agm falls back to a real copy.
    if cfg!(unix) {
        assert!(fs::symlink_metadata(&skills)
            .unwrap()
            .file_type()
            .is_symlink());
    }
}

#[test]
fn unlink_leaves_real_copies_not_links_into_store() {
    let home = setup();
    let h = home.path();
    write(&h.join(".claude/skills/real/SKILL.md"), "real-skill");
    agm(h).args(["tool", "link"]).assert().success();
    agm(h).args(["tool", "unlink"]).assert().success();

    let skill = h.join(".claude/skills/real");
    let meta = fs::symlink_metadata(&skill).unwrap();
    assert!(!meta.file_type().is_symlink(), "skill is still a symlink");
    assert_eq!(
        fs::read_to_string(skill.join("SKILL.md")).unwrap(),
        "real-skill"
    );
}

#[test]
fn status_honours_config_flag() {
    let home = setup();
    agm(home.path())
        .args(["--config", "/nonexistent/x.toml", "tool", "status"])
        .assert()
        .failure();
}

#[test]
fn link_migrates_existing_agents_instead_of_deleting() {
    let home = setup();
    let h = home.path();
    write(&h.join(".claude/agents/reviewer.md"), "agent-body");
    agm(h).args(["tool", "link"]).assert().success();
    assert!(find_content(h, "agent-body"), "agent file was lost");
}

#[test]
fn link_links_commands_and_continues_past_a_failing_tool() {
    let home = setup();
    let h = home.path();
    write(&h.join(".claude/commands/deploy.md"), "cmd-body");
    agm(h).args(["tool", "link"]).assert().success();
    assert!(find_content(h, "cmd-body"), "command file was lost");
    let link = h.join(".claude/commands");
    // On Windows without developer mode, agm falls back to a real copy.
    if cfg!(unix) {
        assert!(fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
    }
}

#[test]
fn link_creates_missing_parent_of_nested_feature_dir() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    agm(h).arg("init").assert().success();
    // Antigravity CLI without the App: `~/.gemini` exists, `~/.gemini/config` does not.
    fs::create_dir_all(h.join(".gemini")).unwrap();
    agm(h).args(["tool", "link"]).assert().success();
    assert!(fs::symlink_metadata(h.join(".gemini/config/skills")).is_ok());
    assert!(fs::symlink_metadata(h.join(".gemini/config/agents")).is_ok());
}

/// The prompt is a real file that AGM never linked. On Windows a link is a hardlink, which
/// looks like a plain file, so this must be told apart by file identity.
#[test]
fn unlink_leaves_a_never_linked_prompt_alone() {
    let home = setup();
    let h = home.path();
    write(&h.join(".local/share/agm/prompts/MASTER.md"), "central");
    let prompt = h.join(".claude/CLAUDE.md");
    write(&prompt, "my-own-prompt");
    agm(h).args(["tool", "unlink"]).assert().success();
    assert_eq!(fs::read_to_string(&prompt).unwrap(), "my-own-prompt");
}

/// The `.bak` files next to Claude's prompt.
fn prompt_backups(home: &Path) -> Vec<Vec<u8>> {
    fs::read_dir(home.join(".claude"))
        .unwrap()
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("CLAUDE.md.") && n.ends_with(".bak")
        })
        .map(|e| fs::read(e.path()).unwrap())
        .collect()
}

#[test]
fn link_backs_up_a_prompt_that_is_not_utf8() {
    let big5: &[u8] = b"\xa7\x41\xa6\x6e";
    let utf16: &[u8] = b"\xff\xfeh\0i\0";
    for body in [big5, utf16] {
        let home = setup();
        let h = home.path();
        fs::write(h.join(".claude/CLAUDE.md"), body).unwrap();
        agm(h).args(["tool", "link"]).assert().success();
        assert_eq!(prompt_backups(h), [body.to_vec()]);
    }
}

#[test]
fn link_backs_up_a_prompt_it_may_not_read() {
    // Windows has no `chmod`; the non-UTF-8 test covers the same branch there.
    if !cfg!(unix) {
        return;
    }
    let chmod = |mode: &str, p: &Path| {
        let ok = std::process::Command::new("chmod")
            .arg(mode)
            .arg(p)
            .status();
        assert!(ok.unwrap().success());
    };
    let home = setup();
    let h = home.path();
    let prompt = h.join(".claude/CLAUDE.md");
    write(&prompt, "secret-prompt");
    chmod("000", &prompt);
    agm(h).args(["tool", "link"]).assert().success();
    for e in fs::read_dir(h.join(".claude")).unwrap().flatten() {
        if e.file_name().to_string_lossy().ends_with(".bak") {
            chmod("600", &e.path());
        }
    }
    assert_eq!(prompt_backups(h), [b"secret-prompt".to_vec()]);
}

#[test]
fn link_replaces_a_blank_prompt_without_a_backup() {
    let home = setup();
    let h = home.path();
    write(&h.join(".local/share/agm/prompts/MASTER.md"), "central");
    let prompt = h.join(".claude/CLAUDE.md");
    write(&prompt, " \n\t\n");
    agm(h).args(["tool", "link"]).assert().success();
    assert!(prompt_backups(h).is_empty());
    assert_eq!(fs::read_to_string(&prompt).unwrap(), "central");
}

#[test]
fn link_with_missing_central_prompt_keeps_the_tools_prompt_and_fails() {
    let home = setup();
    let h = home.path();
    fs::remove_file(h.join(".local/share/agm/prompts/MASTER.md")).unwrap();
    let prompt = h.join(".claude/CLAUDE.md");
    write(&prompt, "my-own-prompt");
    write(&h.join(".claude/skills/real/SKILL.md"), "real-skill");

    agm(h).args(["tool", "link"]).assert().failure();

    assert_eq!(fs::read_to_string(&prompt).unwrap(), "my-own-prompt");
    assert!(prompt_backups(h).is_empty());
    // The other features are still linked.
    assert!(h.join(".local/share/agm/skills/real/SKILL.md").is_file());
    assert!(fs::read_dir(h.join(".claude/agents")).is_ok());
}

/// Links that point somewhere other than the configured store are not AGM's to remove.
#[test]
fn unlink_leaves_links_that_point_elsewhere() {
    let home = setup();
    let h = home.path();
    let store = h.join(".local/share/agm");
    write(&store.join("prompts/MASTER.md"), "old-central");
    write(&store.join("skills/old/SKILL.md"), "old-skill");
    agm(h).args(["tool", "link"]).assert().success();

    // Point the config at other stores: the existing links are now foreign.
    write(&h.join("other/MASTER.md"), "new-central");
    write(&h.join("other/skills/new/SKILL.md"), "new-skill");
    let config = h.join(".config/agm/config.toml");
    let text = fs::read_to_string(&config)
        .unwrap()
        .replace("~/.local/share/agm/prompts/MASTER.md", "~/other/MASTER.md")
        .replace("~/.local/share/agm/skills", "~/other/skills");
    fs::write(&config, text).unwrap();

    agm(h).args(["tool", "unlink"]).assert().success();

    assert_eq!(
        fs::read_to_string(h.join(".claude/CLAUDE.md")).unwrap(),
        "old-central"
    );
    let skills = h.join(".claude/skills");
    assert_eq!(
        fs::read_to_string(skills.join("old/SKILL.md")).unwrap(),
        "old-skill"
    );
    assert!(!skills.join("new").exists());
}

/// Names in the central `kind` directory, sorted.
fn store_items(home: &Path, kind: &str) -> Vec<String> {
    names_in(&home.join(".local/share/agm").join(kind))
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Directories that migration set aside because something was left in them.
fn set_aside(tool_dir: &Path) -> Vec<String> {
    let mut names = names_in(tool_dir);
    names.retain(|n| n.contains(".agm-"));
    names
}

#[test]
fn unlink_then_link_does_not_import_the_copies_again() {
    let home = setup();
    let h = home.path();
    fs::create_dir_all(h.join(".codex")).unwrap();
    write(&h.join(".claude/skills/foo/SKILL.md"), "foo-skill");
    write(&h.join(".claude/skills/foo/scripts/run.sh"), "run");
    write(&h.join(".claude/agents/reviewer.md"), "agent-body");
    write(&h.join(".claude/commands/deploy.md"), "cmd-body");
    agm(h).args(["tool", "link"]).assert().success();

    for _ in 0..3 {
        agm(h).args(["tool", "unlink"]).assert().success();
        agm(h).args(["tool", "link"]).assert().success();
    }

    assert_eq!(store_items(h, "skills"), ["foo"]);
    assert_eq!(store_items(h, "agents"), ["reviewer.md"]);
    assert_eq!(store_items(h, "commands"), ["deploy.md"]);
    assert_eq!(set_aside(&h.join(".claude")), [""; 0]);
    assert_eq!(set_aside(&h.join(".codex")), [""; 0]);
}

#[test]
fn link_still_imports_a_copy_edited_after_unlink() {
    let home = setup();
    let h = home.path();
    write(&h.join(".claude/skills/foo/SKILL.md"), "foo-skill");
    write(&h.join(".claude/agents/reviewer.md"), "agent-body");
    agm(h).args(["tool", "link"]).assert().success();
    agm(h).args(["tool", "unlink"]).assert().success();
    write(&h.join(".claude/skills/foo/extra.md"), "added-file");
    write(&h.join(".claude/agents/reviewer.md"), "agent-edited");
    agm(h).args(["tool", "link"]).assert().success();

    assert_eq!(store_items(h, "skills"), ["claude_foo", "foo"]);
    assert_eq!(
        store_items(h, "agents"),
        ["claude_reviewer.md", "reviewer.md"]
    );
    let store = h.join(".local/share/agm");
    assert_eq!(
        fs::read_to_string(store.join("skills/claude_foo/extra.md")).unwrap(),
        "added-file"
    );
    assert_eq!(
        fs::read_to_string(store.join("agents/claude_reviewer.md")).unwrap(),
        "agent-edited"
    );
}

#[test]
fn link_keeps_symlinked_items_working() {
    // Creating symlinks needs a privilege on Windows; the link logic itself is shared.
    if !cfg!(unix) {
        return;
    }
    let home = setup();
    let h = home.path();
    let claude = h.join(".claude");
    write(&h.join(".agents/skills/foo/SKILL.md"), "foo-skill");
    write(&h.join(".agents/reviewer.md"), "agent-body");
    write(&h.join("team/bar/SKILL.md"), "bar-skill");
    write(&claude.join("skills/real/SKILL.md"), "real-skill");
    write(&claude.join("agents/a.md"), "a-body");
    for (target, link) in [
        ("../../.agents/skills/foo", "skills/foo"),
        ("../../team", "skills/team"),
        ("real", "skills/alias"),
        ("../../.agents/reviewer.md", "agents/reviewer.md"),
        ("a.md", "agents/b.md"),
    ] {
        symlink(target, &claude.join(link));
    }

    agm(h).args(["tool", "link"]).assert().success();
    agm(h).args(["tool", "link"]).assert().success();

    for (file, content) in [
        ("skills/foo/SKILL.md", "foo-skill"),
        ("skills/bar/SKILL.md", "bar-skill"),
        ("skills/real/SKILL.md", "real-skill"),
        ("skills/alias/SKILL.md", "real-skill"),
        ("agents/reviewer.md", "agent-body"),
        ("agents/a.md", "a-body"),
        ("agents/b.md", "a-body"),
        // Content outside the tool's directory is never moved.
        ("../.agents/skills/foo/SKILL.md", "foo-skill"),
        ("../.agents/reviewer.md", "agent-body"),
        ("../team/bar/SKILL.md", "bar-skill"),
    ] {
        let got = fs::read_to_string(claude.join(file));
        assert_eq!(got.ok().as_deref(), Some(content), "{file}");
    }

    // An edit at the original location shows up through the store.
    write(&h.join(".agents/skills/foo/SKILL.md"), "foo-edited");
    assert_eq!(
        fs::read_to_string(claude.join("skills/foo/SKILL.md")).unwrap(),
        "foo-edited"
    );
}

/// A skill may link to files outside its own directory; moving it must not break them.
#[test]
fn link_keeps_links_inside_a_migrated_skill_working() {
    // Creating symlinks needs a privilege on Windows; the logic itself is shared.
    if !cfg!(unix) {
        return;
    }
    let home = setup();
    let h = home.path();
    let skills = h.join(".claude/skills");
    write(&skills.join("foo/SKILL.md"), "foo");
    write(&skills.join("foo/own.md"), "own");
    write(&skills.join("a-sibling/SKILL.md"), "sibling");
    write(&skills.join("_shared/ref.md"), "shared");
    write(&h.join("notes/note.md"), "note 1");
    symlink("own.md", &skills.join("foo/inner.md"));
    symlink("../_shared", &skills.join("foo/shared"));
    symlink("../a-sibling/SKILL.md", &skills.join("foo/sibling.md"));
    symlink("../../../notes/note.md", &skills.join("foo/note.md"));
    symlink("..", &skills.join("foo/up"));
    fs::create_dir(skills.join("_looped")).unwrap();
    symlink(".", &skills.join("_looped/self"));
    symlink("../_looped", &skills.join("foo/looped"));

    let run = agm(h).args(["tool", "link"]).assert().success();

    let read = |p: &str| {
        fs::read_to_string(skills.join("foo").join(p)).unwrap_or_else(|e| panic!("{p}: {e}"))
    };
    assert_eq!(read("inner.md"), "own");
    assert_eq!(read("shared/ref.md"), "shared");
    assert_eq!(read("sibling.md"), "sibling");
    assert_eq!(read("note.md"), "note 1");
    // Outside the tool's directory: still a link, not a copy that goes stale.
    write(&h.join("notes/note.md"), "note 2");
    assert_eq!(read("note.md"), "note 2");
    // A link to a directory above the skill can't be copied into it: left alone and reported.
    let out = String::from_utf8_lossy(&run.get_output().stdout).into_owned();
    assert!(out.contains("foo/up"), "{out}");
    // Can't be copied either: it contains a loop.
    assert!(out.contains("foo/looped will not work"), "{out}");
    assert!(!skills.join("foo/looped.agm-tmp").exists());
}

fn stderr(a: &assert_cmd::assert::Assert) -> String {
    String::from_utf8_lossy(&a.get_output().stderr).into_owned()
}

/// `ln -s`, run as a command so the tests need no platform-specific code.
fn symlink(target: &str, link: &Path) {
    let status = std::process::Command::new("ln")
        .args(["-s", target])
        .arg(link)
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn a_failed_local_add_leaves_nothing_behind() {
    // Creating symlinks needs a privilege on Windows; the copy logic itself is shared.
    if !cfg!(unix) {
        return;
    }
    for (target, bad, expected) in [
        ("missing-target", "proj/broken", "broken"),
        ("..", "proj/sk/loop", "loop"),
    ] {
        let home = setup();
        let h = home.path();
        write(&h.join("proj/sk/SKILL.md"), "body");
        symlink(target, &h.join(bad));
        let proj = h.join("proj");
        let add = |ok: bool| {
            let mut c = agm(h);
            let a = c.args(["source", "add", "--all"]).arg(&proj).assert();
            if ok {
                a.success();
            } else {
                let err = stderr(&a.failure());
                assert!(err.contains(expected), "{err}");
            }
        };

        add(false);
        assert_eq!(
            names_in(&h.join(".local/share/agm/source/local")),
            [""; 0],
            "{bad}"
        );

        fs::remove_file(h.join(bad)).unwrap();
        add(true);
        assert_eq!(store_items(h, "skills"), ["sk"]);
    }
}

#[test]
fn adding_a_directory_that_contains_the_store_is_refused() {
    let home = setup();
    let h = home.path();
    write(&h.join("sk/SKILL.md"), "body");
    let a = agm(h).args(["source", "add", "--all"]).arg(h).assert();
    let err = stderr(&a.failure());
    assert!(err.contains("contains AGM's source directory"), "{err}");
    assert!(!h.join(".local/share/agm/source/local").exists());
}

#[test]
fn deleting_migrated_content_needs_yes() {
    let home = setup();
    let h = home.path();
    write(&h.join(".claude/skills/foo/SKILL.md"), "only-copy");
    write(&h.join("proj/sk/SKILL.md"), "body");
    agm(h).args(["tool", "link"]).assert().success();
    let add = ["source", "add", "--all"];
    agm(h).args(add).arg(h.join("proj")).assert().success();

    let del = ["source", "del", "agm_tools/claude"];
    let err = stderr(&agm(h).args(del).assert().failure());
    assert!(err.contains("--yes"), "{err}");
    assert_eq!(store_items(h, "skills"), ["foo", "sk"]);
    assert!(find_content(h, "only-copy"));

    agm(h).args(del).arg("--yes").assert().success();
    assert_eq!(store_items(h, "skills"), ["sk"]);

    // Other sources can be added again, so they need no confirmation.
    let del = ["source", "del", "proj"];
    agm(h).args(del).assert().success();
    assert_eq!(store_items(h, "skills"), [""; 0]);
}

fn git(dir: &Path, args: &[&str]) {
    let done = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {done:?}");
}

/// An upstream repo with one skill, and a clone of it added as source `repo` with `--all`.
fn setup_repo() -> (TempDir, std::path::PathBuf) {
    let home = setup();
    let up = home.path().join("upstream/repo");
    write(&up.join("one/SKILL.md"), "body");
    git(&up, &["init", "-q"]);
    push(&up);
    let url = format!("file://{}", up.to_string_lossy().replace('\\', "/"));
    let source = home.path().join(".local/share/agm/source");
    git(&source, &["clone", "-q", &url, "repo"]);
    agm(home.path())
        .args(["source", "update", "--all"])
        .assert()
        .success();
    (home, up)
}

/// Commit everything in the upstream repo.
fn push(up: &Path) {
    git(up, &["add", "-A"]);
    git(up, &["commit", "-qm", "c"]);
}

#[test]
fn source_update_lists_new_items_and_installs_them_only_on_request() {
    let (home, up) = setup_repo();
    let h = home.path();
    assert_eq!(store_items(h, "skills"), ["one"]);
    write(&up.join("two/SKILL.md"), "body");
    write(&up.join("agents/helper.md"), "body");
    write(&up.join("commands/ship.md"), "body");
    push(&up);

    for _ in 0..2 {
        let run = agm(h).args(["source", "update"]).assert().success();
        let out = String::from_utf8_lossy(&run.get_output().stdout).into_owned();
        assert!(out.contains("3 new item(s), not installed"), "{out}");
        for name in ["two", "helper", "ship"] {
            assert!(out.contains(name), "{out}");
        }
        assert_eq!(store_items(h, "skills"), ["one"]);
        assert_eq!(store_items(h, "agents"), [""; 0]);
        assert_eq!(store_items(h, "commands"), [""; 0]);
    }

    let update_all = ["source", "update", "--all"];
    agm(h).args(update_all).assert().success();
    assert_eq!(store_items(h, "skills"), ["one", "two"]);
    assert_eq!(store_items(h, "agents"), ["helper.md"]);
    assert_eq!(store_items(h, "commands"), ["ship.md"]);
}

/// On Windows an installed agent is a hardlink, which a pull breaks.
#[test]
fn installed_agents_follow_the_source_after_a_pull() {
    let (home, up) = setup_repo();
    let h = home.path();
    let helper = up.join("agents/helper.md");
    write(&helper, "version 1");
    push(&up);
    let update_all = ["source", "update", "--all"];
    agm(h).args(update_all).assert().success();
    let installed = h.join(".local/share/agm/agents/helper.md");
    let read = || fs::read_to_string(&installed).unwrap();
    assert_eq!(read(), "version 1");

    write(&helper, "version 2");
    push(&up);
    agm(h).args(["source", "update"]).assert().success();
    assert_eq!(read(), "version 2");

    fs::remove_file(&helper).unwrap();
    push(&up);
    agm(h).args(["source", "update"]).assert().success();
    assert_eq!(store_items(h, "agents"), [""; 0]);
}

/// Running `git` once per repo made every scan slow; only showing the URL needs it.
#[test]
fn scanning_runs_no_git() {
    // The stand-in for `git` is a shell script.
    if !cfg!(unix) {
        return;
    }
    let (home, _up) = setup_repo();
    let h = home.path();
    let bin = h.join("bin");
    write(&bin.join("git"), "#!/bin/sh\necho x >> \"$HOME/calls\"\n");
    let chmod = std::process::Command::new("chmod")
        .arg("+x")
        .arg(bin.join("git"))
        .status()
        .unwrap();
    assert!(chmod.success());
    let git_calls = |args: &[&str]| {
        agm(h).args(args).env("PATH", &bin).assert().success();
        fs::read_to_string(h.join("calls")).map_or(0, |s| s.lines().count())
    };
    assert_eq!(git_calls(&["tool", "status"]), 0);
    assert_eq!(git_calls(&["source", "list"]), 1);

    let run = agm(h).args(["source", "list"]).assert().success();
    let out = String::from_utf8_lossy(&run.get_output().stdout).into_owned();
    assert!(out.contains("repo: file://"), "{out}");
}

#[test]
fn source_add_installs_agents_only_when_chosen() {
    let home = setup();
    let h = home.path();
    write(&h.join("proj/sk/SKILL.md"), "body");
    write(&h.join("proj/agents/helper.md"), "body");
    let proj = h.join("proj");
    // No terminal to choose in: nothing may be installed.
    let run = agm(h).args(["source", "add"]).arg(&proj).assert().failure();
    assert!(stderr(&run).contains("--all"), "{}", stderr(&run));
    assert_eq!(store_items(h, "skills"), [""; 0]);
    assert_eq!(store_items(h, "agents"), [""; 0]);
}

#[test]
fn source_update_fails_when_a_pull_fails_but_tries_every_repo() {
    let home = setup();
    let h = home.path();
    let up = h.join("upstream");
    write(&up.join("one/SKILL.md"), "body");
    git(&up, &["init", "-q"]);
    git(&up, &["add", "-A"]);
    git(&up, &["commit", "-qm", "1"]);
    let source = h.join(".local/share/agm/source");
    let url = up.to_string_lossy().into_owned();
    git(&source, &["clone", "-q", &url, "good"]);
    agm(h).args(["source", "update"]).assert().success();

    for name in ["a-broken", "z-broken"] {
        fs::create_dir(source.join(name)).unwrap();
        git(&source.join(name), &["init", "-q"]);
    }
    let run = agm(h).args(["source", "update"]).assert().failure();
    let out = String::from_utf8_lossy(&run.get_output().stdout).into_owned();
    assert!(out.contains("Updated 1/3"), "{out}");
    assert!(stderr(&run).contains("2 of 3"), "{}", stderr(&run));
}

#[test]
fn reserved_names_are_refused_and_a_rename_keeps_items_installed() {
    let (home, _up) = setup_repo();
    let h = home.path();
    let source = h.join(".local/share/agm/source");
    for name in ["local", "AGM_Tools"] {
        let run = agm(h).args(["source", "rename", "repo", name]).assert();
        let err = stderr(&run.failure());
        assert!(err.contains("reserved"), "{err}");
        assert!(source.join("repo/.git").exists());
    }

    let rename = ["source", "rename", "repo", "other"];
    agm(h).args(rename).assert().success();
    assert!(source.join("other/.git").exists());
    let installed = h.join(".local/share/agm/skills/one/SKILL.md");
    assert_eq!(fs::read_to_string(&installed).unwrap(), "body");
    let run = agm(h).args(["source", "list"]).assert().success();
    let out = String::from_utf8_lossy(&run.get_output().stdout).into_owned();
    assert!(
        out.contains("1 source(s), 1 skill(s) (1 installed)"),
        "{out}"
    );

    agm(h).args(["source", "del", "other"]).assert().success();
    assert_eq!(names_in(&source), [""; 0]);
    assert_eq!(store_items(h, "skills"), [""; 0]);
}

#[test]
fn a_source_is_found_by_its_typed_url_when_git_rewrites_it() {
    let home = setup();
    let h = home.path();
    let up = h.join("upstream/repo");
    write(&up.join("one/SKILL.md"), "body");
    git(&up, &["init", "-q"]);
    push(&up);
    let base = h.join("upstream").to_string_lossy().replace('\\', "/");
    let rule = format!("url.file://{base}/.insteadOf");
    git(
        h,
        &["config", "--file", "rules", &rule, "https://example.com/u/"],
    );
    let source = |args: &[&str]| {
        let mut c = agm(h);
        c.env("GIT_CONFIG_GLOBAL", h.join("rules"));
        let run = c.arg("source").args(args).assert().success();
        String::from_utf8_lossy(&run.get_output().stdout).into_owned()
    };
    let url = "https://example.com/u/repo";

    source(&["add", url, "--all"]);
    source(&["add", url, "--all"]);
    let out = source(&["list"]);
    assert!(out.contains(&format!("repo: {url})")), "{out}");
    source(&["del", url]);
    assert_eq!(store_items(h, "skills"), [""; 0]);
}
