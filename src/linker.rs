use anyhow::Context;
use colored::Colorize;
use std::fs;
use std::path::{Path, PathBuf};

use crate::platform;

/// Status of a link check
#[derive(Debug, Clone, PartialEq)]
pub enum LinkStatus {
    /// Correct link pointing to expected target
    Linked,
    /// Link exists but points to wrong target
    Wrong(String),
    /// Path exists but is not a link (regular file/dir)
    Blocked,
    /// Nothing exists at the path
    Missing,
    /// Link exists but target doesn't exist
    Broken,
}

/// Check the status of a link at `link_path` that should point to `expected_target`.
/// `is_dir` selects directory-link detection (symlink/junction) vs file-link detection
/// (symlink/hardlink).
pub fn check_link(link_path: &Path, expected_target: &Path, is_dir: bool) -> LinkStatus {
    if link_path.symlink_metadata().is_err() {
        return LinkStatus::Missing;
    }

    if is_dir {
        check_dir_link(link_path, expected_target)
    } else {
        check_file_link(link_path, expected_target)
    }
}

/// Check a directory link (symlink on Unix, junction on Windows).
fn check_dir_link(link_path: &Path, expected_target: &Path) -> LinkStatus {
    match platform::read_dir_link_target(link_path) {
        Some(actual_target) => {
            let actual = resolve_link_target(link_path, actual_target);
            let expected =
                fs::canonicalize(expected_target).unwrap_or_else(|_| expected_target.to_path_buf());

            if actual == expected {
                if expected.exists() {
                    LinkStatus::Linked
                } else {
                    LinkStatus::Broken
                }
            } else {
                LinkStatus::Wrong(actual.display().to_string())
            }
        }
        None => LinkStatus::Blocked,
    }
}

/// `<path>.<YYYYMMDD_HHMMSS>.bak`, appended to the full file name (keeps `.md` etc.).
pub fn backup_path(path: &Path) -> PathBuf {
    let ts = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let mut n = path.as_os_str().to_owned();
    n.push(format!(".{}.bak", ts));
    PathBuf::from(n)
}

/// Give the tool real copies of what `source` provided (links followed), after its link
/// was removed. Returns `false` when there is nothing to copy.
pub fn detach_copy(source: &Path, link: &Path, is_dir: bool) -> anyhow::Result<bool> {
    if !source.exists() {
        return Ok(false);
    }
    if is_dir {
        crate::skills::copy_dir_resolved(source, link)?;
    } else {
        fs::copy(source, link)?;
    }
    Ok(true)
}

/// Resolve a link's raw target to an absolute, canonical path when possible.
/// Relative targets are resolved against the link's parent, so a missing target still
/// compares equal to the expected path (reported as `Broken`, not `Wrong`).
pub fn resolve_link_target(link_path: &Path, raw: PathBuf) -> PathBuf {
    let joined = if raw.is_absolute() {
        raw
    } else {
        link_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(raw)
    };
    fs::canonicalize(&joined).unwrap_or(joined)
}

/// Check a file link (symlink on Unix, hardlink on Windows).
fn check_file_link(link_path: &Path, expected_target: &Path) -> LinkStatus {
    // Try read_link first (works for Unix symlinks)
    if let Ok(actual_target) = fs::read_link(link_path) {
        let actual = resolve_link_target(link_path, actual_target);
        let expected =
            fs::canonicalize(expected_target).unwrap_or_else(|_| expected_target.to_path_buf());

        if actual == expected {
            if expected.exists() {
                LinkStatus::Linked
            } else {
                LinkStatus::Broken
            }
        } else {
            LinkStatus::Wrong(actual.display().to_string())
        }
    } else if expected_target.exists() {
        // read_link failed — could be a hardlink (Windows)
        match platform::same_file(link_path, expected_target) {
            Ok(true) => LinkStatus::Linked,
            _ => LinkStatus::Blocked,
        }
    } else {
        LinkStatus::Blocked
    }
}

/// Create a link from `link_path` to `target`. Returns Ok(true) if created, Ok(false) if skipped.
/// `is_dir` selects directory link (symlink/junction) vs file link (symlink/hardlink).
pub fn create_link(
    link_path: &Path,
    target: &Path,
    label: &str,
    is_dir: bool,
) -> anyhow::Result<bool> {
    match check_link(link_path, target, is_dir) {
        LinkStatus::Linked => {
            println!("  {} {} already linked", "skip".yellow(), label);
            Ok(false)
        }
        LinkStatus::Missing => {
            do_link(target, link_path, is_dir).with_context(|| {
                format!(
                    "Failed to create link: {} → {}",
                    link_path.display(),
                    target.display()
                )
            })?;
            println!("  {} {} → {}", " ok ".green(), label, target.display());
            Ok(true)
        }
        LinkStatus::Broken => {
            // Remove broken link and recreate
            platform::remove_link(link_path)?;
            do_link(target, link_path, is_dir)?;
            println!("  {} {} (repaired broken link)", " ok ".green(), label);
            Ok(true)
        }
        LinkStatus::Wrong(actual) => {
            println!(
                "  {} {} points to {} (expected {})",
                "warn".red(),
                label,
                actual,
                target.display()
            );
            Ok(false)
        }
        LinkStatus::Blocked => {
            println!(
                "  {} {} exists but is not a link, skipping",
                "warn".red(),
                label
            );
            Ok(false)
        }
    }
}

fn do_link(target: &Path, link_path: &Path, is_dir: bool) -> std::io::Result<()> {
    // Nested Feature dirs (e.g. `config/skills`) may have no parent yet.
    if let Some(parent) = link_path.parent() {
        fs::create_dir_all(parent)?;
    }
    if is_dir {
        platform::link_dir(target, link_path)
    } else {
        platform::link_file(target, link_path)
    }
}

/// Remove the link at `link_path` if it is AGM's, i.e. it points at `expected_target`.
/// Returns Ok(true) if removed; anything else at the path is left in place and reported.
pub fn remove_link(
    link_path: &Path,
    expected_target: &Path,
    label: &str,
    is_dir: bool,
) -> anyhow::Result<bool> {
    let missing = link_path.symlink_metadata().is_err();
    let (removed, msg) = remove_link_quiet(link_path, expected_target, label, is_dir)?;
    let tag = if removed {
        " ok ".green()
    } else if missing {
        "skip".yellow()
    } else {
        "warn".red()
    };
    println!("  {} {}", tag, msg);
    Ok(removed)
}

/// Create a link, returning a status message instead of printing.
/// Returns Ok((created, message)) where `created` is true if a new link was made.
pub fn create_link_quiet(
    link_path: &Path,
    target: &Path,
    label: &str,
    is_dir: bool,
) -> anyhow::Result<(bool, String)> {
    match check_link(link_path, target, is_dir) {
        LinkStatus::Linked => Ok((false, format!("{} already linked", label))),
        LinkStatus::Missing => {
            do_link(target, link_path, is_dir).with_context(|| {
                format!(
                    "Failed to create link: {} → {}",
                    link_path.display(),
                    target.display()
                )
            })?;
            Ok((true, format!("{} → {}", label, target.display())))
        }
        LinkStatus::Broken => {
            platform::remove_link(link_path)?;
            do_link(target, link_path, is_dir)?;
            Ok((true, format!("{} (repaired broken link)", label)))
        }
        LinkStatus::Wrong(actual) => Ok((
            false,
            format!(
                "{} points to {} (expected {})",
                label,
                actual,
                target.display()
            ),
        )),
        LinkStatus::Blocked => Ok((
            false,
            format!("{} exists but is not a link, skipping", label),
        )),
    }
}

/// Like [`remove_link`], returning a status message instead of printing.
/// Returns Ok((removed, message)).
pub fn remove_link_quiet(
    link_path: &Path,
    expected_target: &Path,
    label: &str,
    is_dir: bool,
) -> anyhow::Result<(bool, String)> {
    match check_link(link_path, expected_target, is_dir) {
        LinkStatus::Linked | LinkStatus::Broken => {
            platform::remove_link(link_path)?;
            Ok((true, format!("{} removed", label)))
        }
        LinkStatus::Missing => Ok((false, format!("{} not found", label))),
        LinkStatus::Wrong(actual) => Ok((
            false,
            format!("{} points to {}, left in place", label, actual),
        )),
        LinkStatus::Blocked => Ok((
            false,
            format!("{} is not a link to the store, left in place", label),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform;
    use tempfile::TempDir;

    #[test]
    fn test_check_link_missing() {
        let tmp = TempDir::new().unwrap();
        let link = tmp.path().join("link");
        let target = tmp.path().join("target");
        assert_eq!(check_link(&link, &target, true), LinkStatus::Missing);
        assert_eq!(check_link(&link, &target, false), LinkStatus::Missing);
    }

    #[test]
    fn test_check_dir_link_correct() {
        let tmp = TempDir::new().unwrap();
        let target = tmp.path().join("target");
        fs::create_dir(&target).unwrap();
        let link = tmp.path().join("link");
        platform::link_dir(&target, &link).unwrap();
        assert_eq!(check_link(&link, &target, true), LinkStatus::Linked);
    }

    #[test]
    fn test_check_dir_link_wrong() {
        let tmp = TempDir::new().unwrap();
        let target1 = tmp.path().join("target1");
        let target2 = tmp.path().join("target2");
        fs::create_dir(&target1).unwrap();
        fs::create_dir(&target2).unwrap();
        let link = tmp.path().join("link");
        platform::link_dir(&target1, &link).unwrap();
        assert!(matches!(
            check_link(&link, &target2, true),
            LinkStatus::Wrong(_)
        ));
    }

    #[test]
    fn test_check_file_link_correct() {
        let tmp = TempDir::new().unwrap();
        let target = tmp.path().join("target");
        fs::write(&target, "content").unwrap();
        let link = tmp.path().join("link");
        platform::link_file(&target, &link).unwrap();
        assert_eq!(check_link(&link, &target, false), LinkStatus::Linked);
    }

    #[test]
    fn test_check_link_blocked() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("file");
        fs::write(&path, "not a link").unwrap();
        let target = tmp.path().join("target");
        assert_eq!(check_link(&path, &target, true), LinkStatus::Blocked);
    }

    #[test]
    fn test_create_dir_link() {
        let tmp = TempDir::new().unwrap();
        let target = tmp.path().join("target");
        fs::create_dir(&target).unwrap();
        let link = tmp.path().join("link");
        let created = create_link(&link, &target, "test", true).unwrap();
        assert!(created);
        assert!(platform::is_dir_link(&link));
    }

    #[test]
    fn test_create_file_link() {
        let tmp = TempDir::new().unwrap();
        let target = tmp.path().join("target");
        fs::write(&target, "content").unwrap();
        let link = tmp.path().join("link");
        let created = create_link(&link, &target, "test", false).unwrap();
        assert!(created);
        assert_eq!(fs::read_to_string(&link).unwrap(), "content");
    }

    #[test]
    fn test_create_link_idempotent() {
        let tmp = TempDir::new().unwrap();
        let target = tmp.path().join("target");
        fs::create_dir(&target).unwrap();
        let link = tmp.path().join("link");
        create_link(&link, &target, "test", true).unwrap();
        let created = create_link(&link, &target, "test", true).unwrap();
        assert!(!created); // skipped
    }

    #[test]
    fn test_remove_dir_link() {
        let tmp = TempDir::new().unwrap();
        let target = tmp.path().join("target");
        fs::create_dir(&target).unwrap();
        let link = tmp.path().join("link");
        platform::link_dir(&target, &link).unwrap();
        let removed = remove_link(&link, &target, "test", true).unwrap();
        assert!(removed);
        assert!(!platform::is_dir_link(&link));
    }

    #[test]
    fn test_remove_file_link() {
        let tmp = TempDir::new().unwrap();
        let target = tmp.path().join("target");
        fs::write(&target, "content").unwrap();
        let link = tmp.path().join("link");
        platform::link_file(&target, &link).unwrap();
        let removed = remove_link(&link, &target, "test", false).unwrap();
        assert!(removed);
        assert!(!link.exists());
        assert!(target.exists());
    }
}

#[cfg(test)]
mod resolve_tests {
    use super::*;

    #[test]
    fn relative_missing_target_is_broken_not_wrong() {
        if !platform::links_can_dangle() {
            return;
        }
        let t = tempfile::tempdir().unwrap();
        let missing = t.path().join("store");
        let link = t.path().join("link");
        platform::link_dir(Path::new("store"), &link).unwrap();
        assert_eq!(check_link(&link, &missing, true), LinkStatus::Broken);
    }
}

#[cfg(test)]
mod branch_tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn broken_link_is_repaired_by_create() {
        if !platform::links_can_dangle() {
            return;
        }
        let t = tempdir().unwrap();
        let gone = t.path().join("gone");
        let target = t.path().join("target");
        std::fs::create_dir(&target).unwrap();
        let link = t.path().join("link");
        platform::link_dir(&gone, &link).unwrap();
        assert_eq!(
            check_link(&link, &target, true),
            LinkStatus::Wrong(gone.display().to_string())
        );
        // Now make the link's own target the expected one, then delete it: Broken.
        platform::remove_link(&link).unwrap();
        platform::link_dir(&target, &link).unwrap();
        std::fs::remove_dir(&target).unwrap();
        assert_eq!(check_link(&link, &target, true), LinkStatus::Broken);
        // create_link on a Broken link removes and recreates it.
        assert!(create_link(&link, &target, "x", true).unwrap());
    }

    #[test]
    fn create_refuses_wrong_and_blocked() {
        let t = tempdir().unwrap();
        let expected = t.path().join("expected");
        let other = t.path().join("other");
        std::fs::create_dir(&expected).unwrap();
        std::fs::create_dir(&other).unwrap();
        let wrong = t.path().join("wrong");
        platform::link_dir(&other, &wrong).unwrap();
        assert!(!create_link(&wrong, &expected, "x", true).unwrap());
        // the wrong link is untouched
        assert!(platform::is_dir_link(&wrong));

        let blocked = t.path().join("blocked");
        std::fs::create_dir(&blocked).unwrap();
        assert!(!create_link(&blocked, &expected, "x", true).unwrap());
        assert!(blocked.is_dir() && !platform::is_dir_link(&blocked));
    }

    #[test]
    fn remove_refuses_real_dir_and_missing() {
        let t = tempdir().unwrap();
        let store = t.path().join("store");
        let real = t.path().join("real");
        std::fs::create_dir(&real).unwrap();
        assert!(!remove_link(&real, &store, "x", true).unwrap());
        assert!(real.is_dir());
        assert!(!remove_link(&t.path().join("nope"), &store, "x", true).unwrap());
    }
    #[test]
    fn remove_refuses_links_and_files_that_are_not_ours() {
        let t = tempdir().unwrap();
        let p = |n: &str| t.path().join(n);
        for d in ["store", "other"] {
            std::fs::create_dir(p(d)).unwrap();
        }
        for f in ["central.md", "other.md", "real.md"] {
            std::fs::write(p(f), f).unwrap();
        }
        platform::link_dir(&p("other"), &p("dir-link")).unwrap();
        platform::link_file(&p("other.md"), &p("file-link.md")).unwrap();

        assert!(!remove_link(&p("dir-link"), &p("store"), "x", true).unwrap());
        assert!(platform::is_dir_link(&p("dir-link")));
        for f in ["file-link.md", "real.md"] {
            assert!(!remove_link(&p(f), &p("central.md"), "x", false).unwrap());
            assert!(p(f).is_file());
        }
    }
}
