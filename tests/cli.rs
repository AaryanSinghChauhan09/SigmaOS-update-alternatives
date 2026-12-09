//! Integration tests for the update-alternatives CLI.
//! Exercises real symlink groups under temp dirs (AAA pattern).

use std::path::{Path, PathBuf};
use std::process::Command;

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "ua-test-{}-{}-{}",
        tag,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Fixture {
    root: PathBuf,
    altdir: PathBuf,
    admindir: PathBuf,
    instdir: PathBuf,
    log: PathBuf,
    pubdir: PathBuf,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        let root = tmpdir(tag);
        let altdir = root.join("alt");
        let admindir = root.join("adm");
        let instdir = root.join("inst");
        let pubdir = root.join("pub");
        for d in [&altdir, &admindir, &instdir, &pubdir] {
            std::fs::create_dir_all(d).unwrap();
        }
        Self {
            log: root.join("log"),
            root,
            altdir,
            admindir,
            instdir,
            pubdir,
        }
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let out = Command::new(env!("CARGO_BIN_EXE_update-alternatives"))
            .arg("--altdir")
            .arg(&self.altdir)
            .arg("--admindir")
            .arg(&self.admindir)
            .arg("--instdir")
            .arg(&self.instdir)
            .arg("--log")
            .arg(&self.log)
            .args(args)
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (text, out.status.code().unwrap_or(-1))
    }

    fn link(&self, name: &str) -> PathBuf {
        self.pubdir.join(name)
    }

    fn alt_target(&self, name: &str) -> Option<String> {
        std::fs::read_link(self.altdir.join(name))
            .ok()
            .map(|t| t.to_string_lossy().to_string())
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn install_creates_chain_and_adm_file() {
    // Arrange
    let f = Fixture::new("install");
    let target = "/bin/ls";

    // Act
    let (out, rc) = f.run(&[
        "--install",
        f.link("myt").to_str().unwrap(),
        "myt",
        target,
        "10",
    ]);

    // Assert
    assert_eq!(rc, 0, "{out}");
    assert!(out.contains("using /bin/ls to provide"), "{out}");
    assert_eq!(f.alt_target("myt").as_deref(), Some(target));
    let public = std::fs::read_link(f.link("myt")).unwrap();
    assert_eq!(public, f.altdir.join("myt"));
    let adm = std::fs::read_to_string(f.admindir.join("myt")).unwrap();
    assert!(adm.starts_with("auto\n"), "{adm}");
    assert!(adm.contains("/bin/ls\n10\n"), "{adm}");
}

#[test]
fn auto_mode_picks_highest_priority_and_ties_keep_incumbent() {
    // Arrange
    let f = Fixture::new("prio");
    f.run(&[
        "--install",
        f.link("t").to_str().unwrap(),
        "t",
        "/bin/ls",
        "10",
    ]);
    f.run(&[
        "--install",
        f.link("t").to_str().unwrap(),
        "t",
        "/bin/cat",
        "10",
    ]);

    // Act + Assert: equal priority keeps the incumbent (/bin/ls)
    let (q, _) = f.run(&["--query", "t"]);
    assert!(q.contains("Best: /bin/ls"), "{q}");

    // Higher priority displaces it
    f.run(&[
        "--install",
        f.link("t").to_str().unwrap(),
        "t",
        "/usr/bin/python3",
        "20",
    ]);
    assert_eq!(f.alt_target("t").as_deref(), Some("/usr/bin/python3"));
}

#[test]
fn manual_set_and_auto_roundtrip() {
    // Arrange
    let f = Fixture::new("manual");
    f.run(&[
        "--install",
        f.link("m").to_str().unwrap(),
        "m",
        "/bin/ls",
        "10",
    ]);
    f.run(&[
        "--install",
        f.link("m").to_str().unwrap(),
        "m",
        "/bin/cat",
        "20",
    ]);

    // Act: pin to the lower-priority alternative
    let (out, rc) = f.run(&["--set", "m", "/bin/ls"]);

    // Assert
    assert_eq!(rc, 0, "{out}");
    assert_eq!(f.alt_target("m").as_deref(), Some("/bin/ls"));
    let (q, _) = f.run(&["--query", "m"]);
    assert!(q.contains("Status: manual"), "{q}");

    // --auto returns to best and logs the mode transition once
    f.run(&["--auto", "m"]);
    assert_eq!(f.alt_target("m").as_deref(), Some("/bin/cat"));
    let log = std::fs::read_to_string(&f.log).unwrap();
    assert!(log.contains("set to manual"), "{log}");
    assert!(log.contains("set to auto"), "{log}");
    // Re-running --auto on an auto group logs run-with but no
    // second status transition (verified against the real tool).
    f.run(&["--auto", "m"]);
    let after = std::fs::read_to_string(&f.log).unwrap();
    assert_eq!(after.matches("set to auto").count(), 1, "{after}");
}

#[test]
fn remove_current_value_switches_to_auto() {
    // Arrange
    let f = Fixture::new("rmval");
    f.run(&[
        "--install",
        f.link("r").to_str().unwrap(),
        "r",
        "/bin/ls",
        "10",
    ]);
    f.run(&[
        "--install",
        f.link("r").to_str().unwrap(),
        "r",
        "/bin/cat",
        "20",
    ]);
    f.run(&["--set", "r", "/bin/ls"]);

    // Act: remove the manually selected value
    let (out, rc) = f.run(&["--remove", "r", "/bin/ls"]);

    // Assert
    assert_eq!(rc, 0, "{out}");
    assert!(out.contains("switching r to auto mode"), "{out}");
    assert!(out.contains("using /bin/cat to provide"), "{out}");
    assert_eq!(f.alt_target("r").as_deref(), Some("/bin/cat"));
    let (q, _) = f.run(&["--query", "r"]);
    assert!(q.contains("Status: auto"), "{q}");
}

#[test]
fn slave_links_follow_selected_alternative() {
    // Arrange
    let f = Fixture::new("slave");
    let tsl = f.link("ts");
    f.run(&[
        "--install",
        f.link("t").to_str().unwrap(),
        "t",
        "/bin/ls",
        "10",
        "--slave",
        tsl.to_str().unwrap(),
        "ts",
        "/bin/cat",
    ]);
    assert!(Path::new("/tmp").exists());
    // Act: install a higher-priority alt with a different slave target
    f.run(&[
        "--install",
        f.link("t").to_str().unwrap(),
        "t",
        "/usr/bin/python3",
        "20",
        "--slave",
        tsl.to_str().unwrap(),
        "ts",
        "/bin/bash",
    ]);

    // Assert: altdir slave entry and public slave link follow the new alt
    assert_eq!(
        std::fs::read_link(f.altdir.join("ts"))
            .unwrap()
            .to_string_lossy(),
        "/bin/bash"
    );
    assert_eq!(
        std::fs::read_link(&tsl).unwrap().to_string_lossy(),
        f.altdir.join("ts").to_string_lossy()
    );
}

#[test]
fn slave_links_removed_when_alt_has_no_target() {
    // Arrange
    let f = Fixture::new("slaverm");
    let tsl = f.link("ts");
    f.run(&[
        "--install",
        f.link("t").to_str().unwrap(),
        "t",
        "/bin/ls",
        "10",
        "--slave",
        tsl.to_str().unwrap(),
        "ts",
        "/bin/cat",
    ]);
    assert!(f.altdir.join("ts").exists());

    // Act: higher-priority alt without slave targets
    f.run(&[
        "--install",
        f.link("t").to_str().unwrap(),
        "t",
        "/usr/bin/python3",
        "20",
    ]);

    // Assert: both slave symlinks are gone (real tool behavior)
    assert!(!f.altdir.join("ts").exists());
    assert!(!tsl.exists());
}

#[test]
fn errors_match_real_tool() {
    // Arrange
    let f = Fixture::new("errors");

    // Act + Assert: missing alternative path
    let (out, rc) = f.run(&[
        "--install",
        f.link("x").to_str().unwrap(),
        "x",
        "/nonexistent-ua-path",
        "5",
    ]);
    assert_eq!(rc, 2);
    assert!(
        out.contains("alternative path /nonexistent-ua-path doesn't exist"),
        "{out}"
    );

    // Bad priority: usage error without "error:" prefix, with hint
    let (out, rc) = f.run(&[
        "--install",
        f.link("x2").to_str().unwrap(),
        "x2",
        "/bin/ls",
        "abc",
    ]);
    assert_eq!(rc, 2);
    assert!(out.contains("priority 'abc' must be an integer"), "{out}");
    assert!(out.contains("--help"), "{out}");

    // Unknown group
    let (out, rc) = f.run(&["--display", "nosuch"]);
    assert_eq!(rc, 2);
    assert!(out.contains("no alternatives for nosuch"), "{out}");

    // Trailing argument
    let (out, rc) = f.run(&["bogus"]);
    assert_eq!(rc, 2);
    assert!(out.contains("unknown argument 'bogus'"), "{out}");
}

#[test]
fn failed_commands_write_no_log_lines() {
    // Arrange
    let f = Fixture::new("nolog");

    // Act: failing install
    f.run(&[
        "--install",
        f.link("x").to_str().unwrap(),
        "x",
        "/nonexistent-ua-path",
        "5",
    ]);

    // Assert: real tool logs nothing for failed invocations
    assert!(!f.log.exists() || std::fs::read_to_string(&f.log).unwrap().is_empty());

    // Successful install logs run-with + updated lines
    f.run(&[
        "--install",
        f.link("x").to_str().unwrap(),
        "x",
        "/bin/ls",
        "5",
    ]);
    let log = std::fs::read_to_string(&f.log).unwrap();
    assert!(log.contains("run with"), "{log}");
    assert!(log.contains("updated to point to /bin/ls"), "{log}");
}

#[test]
fn remove_all_unlinks_everything() {
    // Arrange
    let f = Fixture::new("rmall");
    let tsl = f.link("ts");
    f.run(&[
        "--install",
        f.link("ra").to_str().unwrap(),
        "ra",
        "/bin/ls",
        "10",
        "--slave",
        tsl.to_str().unwrap(),
        "ts",
        "/bin/cat",
    ]);

    // Act
    let (out, rc) = f.run(&["--remove-all", "ra"]);

    // Assert
    assert_eq!(rc, 0, "{out}");
    assert!(!f.admindir.join("ra").exists());
    assert!(!f.altdir.join("ra").exists());
    assert!(!f.link("ra").exists());
    assert!(!tsl.exists());

    // Second remove-all errors
    let (out, rc) = f.run(&["--remove-all", "ra"]);
    assert_eq!(rc, 2);
    assert!(out.contains("no alternatives for ra"), "{out}");
}
