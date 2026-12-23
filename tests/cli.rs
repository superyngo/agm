// tests/cli.rs
#![allow(deprecated)] // assert_cmd::Command::cargo_bin: replacement needs a newer assert_cmd
use assert_cmd::Command;
use tempfile::TempDir;

/// The binary on a throwaway home, never the developer's own.
fn agm(home: &TempDir) -> Command {
    let mut c = Command::cargo_bin("agm").unwrap();
    c.env("HOME", home.path()).env("AGM_HOME", home.path());
    c
}

fn home() -> TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn help_shows_tool_subcommands() {
    let out = agm(&home()).args(["tool", "--help"]).assert().success();
    let s = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    for kw in ["link", "unlink", "status"] {
        assert!(s.contains(kw), "missing {} in tool help", kw);
    }
}

#[test]
fn help_shows_source_subcommands() {
    let out = agm(&home()).args(["source", "--help"]).assert().success();
    let s = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    for kw in ["add", "update", "list", "del", "rename"] {
        assert!(s.contains(kw), "missing {} in source help", kw);
    }
}

#[test]
fn source_add_help_has_name_flag() {
    let out = agm(&home())
        .args(["source", "add", "--help"])
        .assert()
        .success();
    let s = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(s.contains("--name"));
    assert!(s.contains("-n"));
}

#[test]
fn old_short_flags_rejected() {
    // -u after `tool` is no longer valid
    agm(&home()).args(["tool", "-u"]).assert().failure();
    agm(&home()).args(["source", "-a", "x"]).assert().failure();
}

#[test]
fn source_del_without_sources_fails() {
    let home = home();
    agm(&home).arg("init").assert().success();
    let run = agm(&home).args(["source", "del", "nonexistent"]).assert();
    let err = String::from_utf8_lossy(&run.failure().get_output().stderr).into_owned();
    assert!(err.contains("No sources found"), "{err}");
}

#[test]
fn source_add_rejects_an_invalid_name() {
    let home = home();
    agm(&home).arg("init").assert().success();
    let skill = home.path().join("proj/sk");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "body").unwrap();
    let add = ["source", "add", "--all", "-n"];
    let proj = home.path().join("proj");
    agm(&home)
        .args(add)
        .arg("a/b")
        .arg(&proj)
        .assert()
        .failure();
    agm(&home).args(add).arg("ok").arg(&proj).assert().success();
}
