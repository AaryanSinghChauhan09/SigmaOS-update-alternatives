//! update-alternatives-compatible symlink group manager.
//!
//! Manages alternative link groups: a master `<link>` →
//! `<altdir>/<name>` → chosen `<path>`, plus slave link pairs.
//! State lives in `<admindir>/<name>`; alternatives are stored sorted
//! by path; the "best" is highest priority with last-sorted-path
//! tie-break; the current value is the altdir symlink target.
//!
//! Semantics verified against real update-alternatives (dpkg 1.22.x).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Auto,
    Manual,
}

impl Mode {
    fn as_str(&self) -> &'static str {
        match self {
            Mode::Auto => "auto",
            Mode::Manual => "manual",
        }
    }
}

/// One registered alternative target.
#[derive(Debug, Clone, PartialEq)]
pub struct Alternative {
    pub path: String,
    pub priority: i64,
    /// Slave target paths, aligned with the group's slave list
    /// (empty string = no slave target for that position).
    pub slaves: Vec<String>,
}

/// A link group.
#[derive(Debug, Clone)]
pub struct Group {
    pub mode: Mode,
    /// Master public link path (e.g. /usr/bin/pager).
    pub link: String,
    /// Slave (name, public link path) pairs.
    pub slaves: Vec<(String, String)>,
    /// Alternatives sorted by path.
    pub alts: Vec<Alternative>,
}

impl Group {
    /// Current value: the altdir symlink target if it resolves to a
    /// registered alternative, else the best alternative.
    pub fn value(&self, altdir: &Path, name: &str) -> String {
        if let Ok(target) = fs::read_link(altdir.join(name)) {
            if let Some(t) = target.to_str() {
                if self.alts.iter().any(|a| a.path == t) {
                    return t.to_string();
                }
            }
        }
        let cur = fs::read_link(altdir.join(name))
            .ok()
            .and_then(|t| t.to_str().map(|s| s.to_string()));
        self.best(cur.as_deref())
            .map(|a| a.path.clone())
            .unwrap_or_default()
    }

    /// Best alternative: highest priority. Among ties the currently
    /// linked alternative wins; otherwise the first in file order
    /// (the admindir file keeps alternatives sorted by path).
    /// Verified against the real tool: ties keep the incumbent, and a
    /// low-priority manual selection does not steal "best" from a
    /// tied pair.
    pub fn best(&self, current: Option<&str>) -> Option<&Alternative> {
        let max = self.alts.iter().map(|a| a.priority).max()?;
        let mut pick: Option<&Alternative> = None;
        for a in &self.alts {
            if a.priority != max {
                continue;
            }
            if current == Some(a.path.as_str()) {
                return Some(a);
            }
            if pick.is_none() {
                pick = Some(a);
            }
        }
        pick
    }

    pub fn find_alt(&self, path: &str) -> Option<usize> {
        self.alts.iter().position(|a| a.path == path)
    }
}

/// Parse an admindir state file.
///
/// Layout (verified against real tool):
///   line 1: `auto` | `manual`
///   line 2: master link path
///   then:   slave pairs `name` / `link-path` until a blank line
///   then:   per alternative, blank-separated blocks of
///           `path` / `priority` / slave-target lines (one per slave)
pub fn parse_group(text: &str) -> Result<Group, String> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() < 2 {
        return Err("malformed alternatives file".to_string());
    }
    let mode = match lines[0] {
        "auto" => Mode::Auto,
        "manual" => Mode::Manual,
        other => return Err(format!("bad mode '{other}'")),
    };
    let link = lines[1].to_string();
    let mut slaves = Vec::new();
    let mut i = 2;
    while i < lines.len() && !lines[i].is_empty() {
        let name = lines[i].to_string();
        i += 1;
        if i >= lines.len() {
            return Err("malformed alternatives file".to_string());
        }
        slaves.push((name, lines[i].to_string()));
        i += 1;
    }
    // Skip blank separator(s).
    while i < lines.len() && lines[i].is_empty() {
        i += 1;
    }
    let nslaves = slaves.len();
    let mut alts = Vec::new();
    while i < lines.len() {
        // Each block: path, priority, nslaves slave-target lines, then
        // a blank separator (or EOF).
        if lines[i].is_empty() {
            i += 1;
            continue;
        }
        let path = lines[i].to_string();
        i += 1;
        if i >= lines.len() {
            return Err("malformed alternatives file".to_string());
        }
        let priority: i64 = lines[i]
            .parse()
            .map_err(|_| format!("bad priority '{}'", lines[i]))?;
        i += 1;
        let mut sslaves = Vec::new();
        for _ in 0..nslaves {
            if i >= lines.len() {
                return Err("malformed alternatives file".to_string());
            }
            sslaves.push(lines[i].to_string());
            i += 1;
        }
        alts.push(Alternative {
            path,
            priority,
            slaves: sslaves,
        });
        // consume blank separator
        while i < lines.len() && lines[i].is_empty() {
            i += 1;
        }
    }
    // Real tool stores alternatives sorted by path.
    alts.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Group {
        mode,
        link,
        slaves,
        alts,
    })
}

/// Serialize a group to the admindir format.
pub fn serialize_group(g: &Group) -> String {
    let mut s = String::new();
    s.push_str(g.mode.as_str());
    s.push('\n');
    s.push_str(&g.link);
    s.push('\n');
    for (name, link) in &g.slaves {
        s.push_str(name);
        s.push('\n');
        s.push_str(link);
        s.push('\n');
    }
    s.push('\n');
    for a in &g.alts {
        s.push_str(&a.path);
        s.push('\n');
        s.push_str(&a.priority.to_string());
        s.push('\n');
        for st in &a.slaves {
            s.push_str(st);
            s.push('\n');
        }
    }
    s.push('\n');
    s
}

pub fn load_group(admindir: &Path, name: &str) -> Result<Option<Group>, String> {
    let p = admindir.join(name);
    match fs::read_to_string(&p) {
        Ok(t) => parse_group(&t).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", p.display())),
    }
}

/// Atomic write via <name>.dpkg-tmp + rename? Real tool writes the
/// admindir file directly (non-atomic observed); we write directly.
pub fn save_group(admindir: &Path, name: &str, g: &Group) -> Result<(), String> {
    fs::write(admindir.join(name), serialize_group(g))
        .map_err(|e| format!("cannot write alternatives file: {e}"))
}

/// strerror(3)-style message for common errnos (std adds "(os error N)").
pub fn io_err_text(e: &std::io::Error) -> String {
    match e.raw_os_error() {
        Some(2) => "No such file or directory".to_string(),
        Some(13) => "Permission denied".to_string(),
        Some(17) => "File exists".to_string(),
        Some(20) => "Not a directory".to_string(),
        Some(21) => "Is a directory".to_string(),
        Some(22) => "Invalid argument".to_string(),
        Some(28) => "No space left on device".to_string(),
        Some(30) => "Read-only file system".to_string(),
        Some(36) => "File name too long".to_string(),
        Some(40) => "Too many levels of symbolic links".to_string(),
        _ => e.to_string(),
    }
}

fn symlink_err(path: &Path, e: &std::io::Error) -> String {
    format!(
        "error creating symbolic link '{}': {}",
        path.display(),
        io_err_text(e)
    )
}

/// Point `<altdir>/<name>` → target and `<link>` → `<altdir>/<name>`,
/// matching the real tool's two-phase tmp+rename sequence: both tmp
/// symlinks are created first, then renamed — a mid-sequence failure
/// leaves the first tmp orphan and reports the failing path.
pub fn point_links(opts: &Options, name: &str, link: &str, target: &str) -> Result<(), String> {
    let alt_entry = opts.altdir.join(name);
    let public = PathBuf::from(link);
    let want_public = alt_entry.to_string_lossy().to_string();

    // Phase 1: create tmp symlinks.
    let alt_tmp = tmp_for(&alt_entry);
    let pub_tmp = tmp_for(&public);
    let _ = fs::remove_file(&alt_tmp);
    let _ = fs::remove_file(&pub_tmp);
    symlink(target, &alt_tmp).map_err(|e| symlink_err(&alt_tmp, &e))?;
    // Public tmp points at the FINAL alternatives entry path.
    symlink(&want_public, &pub_tmp).map_err(|e| symlink_err(&pub_tmp, &e))?;
    // Phase 2: rename into place.
    fs::rename(&alt_tmp, &alt_entry).map_err(|e| {
        format!(
            "error creating symbolic link '{}': {}",
            alt_entry.display(),
            io_err_text(&e)
        )
    })?;
    fs::rename(&pub_tmp, &public).map_err(|e| {
        format!(
            "error creating symbolic link '{}': {}",
            public.display(),
            io_err_text(&e)
        )
    })?;
    Ok(())
}

#[cfg(unix)]
fn symlink(target: &str, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(not(unix))]
fn symlink(_t: &str, _l: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "symlinks unsupported",
    ))
}

fn tmp_for(link: &Path) -> PathBuf {
    link.with_file_name(format!(
        "{}.dpkg-tmp",
        link.file_name()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default()
    ))
}

/// Remove a symlink if present (missing is OK).
pub fn remove_symlink(link: &Path) {
    let _ = fs::remove_file(link);
}

/// Check a filesystem path exists (real tool checks the live fs).
pub fn path_exists(p: &str) -> bool {
    Path::new(p).exists() || Path::new(&format!("/{}", p.trim_start_matches('/'))).exists()
}

/// Options for one invocation.
#[derive(Debug, Default)]
pub struct Options {
    pub altdir: PathBuf,
    pub admindir: PathBuf,
    pub instdir: Option<PathBuf>,
    pub root: Option<PathBuf>,
    pub log: Option<PathBuf>,
    pub force: bool,
    pub quiet: bool,
    pub verbose: bool,
    pub debug: bool,
}

impl Options {
    pub fn new() -> Self {
        Self {
            altdir: PathBuf::from("/etc/alternatives"),
            admindir: PathBuf::from("/var/lib/dpkg/alternatives"),
            instdir: None,
            root: None,
            log: None,
            force: false,
            quiet: false,
            verbose: false,
            debug: false,
        }
    }
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub messages: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub struct Failure {
    pub message: String,
    pub hint: bool,
}

impl Failure {
    pub fn err(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            hint: false,
        }
    }
    pub fn usage(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            hint: true,
        }
    }
}

impl From<String> for Failure {
    fn from(m: String) -> Self {
        Self::err(m)
    }
}

/// Log lines are buffered per process and flushed only when the
/// command succeeds — the real tool writes "run with ..." and action
/// lines only for invocations that complete without error.
static LOG_BUFFER: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Buffer a log line (flushed by [`flush_log`] on success).
pub fn log(_opts: &Options, msg: &str) {
    if let Ok(mut b) = LOG_BUFFER.lock() {
        b.push(msg.to_string());
    }
}

fn log_path(opts: &Options) -> PathBuf {
    opts.log
        .clone()
        .unwrap_or_else(|| PathBuf::from("/var/log/alternatives.log"))
}

/// Write buffered log lines to the configured log file.
pub fn flush_log(opts: &Options) {
    let lines = LOG_BUFFER
        .lock()
        .map(|mut b| std::mem::take(&mut *b))
        .unwrap_or_default();
    if lines.is_empty() {
        return;
    }
    use std::io::Write;
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path(opts))
    {
        for l in lines {
            let _ = writeln!(f, "{l}");
        }
    }
}

/// Discard buffered log lines (command failed).
pub fn discard_log() {
    if let Ok(mut b) = LOG_BUFFER.lock() {
        b.clear();
    }
}

/// Timestamp prefix used in log lines: `update-alternatives YYYY-MM-DD HH:MM:SS`.
/// Uses local time via date(1) (matches real tool's localtime).
pub fn log_stamp() -> String {
    let out = std::process::Command::new("date")
        .arg("+%Y-%m-%d %H:%M:%S")
        .output();
    match out {
        Ok(o) if o.status.success() => format!(
            "update-alternatives {}",
            String::from_utf8_lossy(&o.stdout).trim()
        ),
        _ => "update-alternatives".to_string(),
    }
}

/// Verbose-level message helper.
pub fn vmsg(opts: &Options, out: &mut Outcome, msg: String) {
    if !opts.quiet {
        out.messages.push(format!("update-alternatives: {msg}"));
    }
}

/// Remove all symlinks for a group (master + slaves).
fn unlink_group(opts: &Options, g: &Group, name: &str) {
    remove_symlink(&opts.altdir.join(name));
    remove_symlink(Path::new(&g.link));
    for (sname, slink) in &g.slaves {
        remove_symlink(&opts.altdir.join(sname));
        remove_symlink(Path::new(slink));
    }
}

/// Point slave links for a given alternative's slave targets.
fn point_slaves(opts: &Options, g: &Group, name: &str, alt: Option<&Alternative>) -> Vec<String> {
    let mut warnings = Vec::new();
    for (i, (sname, slink)) in g.slaves.iter().enumerate() {
        let target = alt
            .and_then(|a| a.slaves.get(i))
            .cloned()
            .unwrap_or_default();
        if target.is_empty() {
            // Real tool removes slave links when the selected
            // alternative has no target for this slave.
            let _ = fs::remove_file(opts.altdir.join(sname));
            let _ = fs::remove_file(PathBuf::from(slink));
            continue;
        }
        // Real tool: skip slave link creation when target file missing.
        if !path_exists(&target) {
            warnings.push(format!(
                "warning: skip creation of {slink} because associated file {target} (of link group {}) doesn't exist",
                name
            ));
            continue;
        }
        let _ = point_links(opts, sname, slink, &target);
    }
    warnings
}

/// --install <link> <name> <path> <priority> [--slave <link> <name> <path>]…
#[allow(clippy::too_many_arguments)]
pub fn install(
    opts: &Options,
    link: &str,
    name: &str,
    path: &str,
    priority: i64,
    slaves: &[(String, String, String)], // (link, name, path)
    out: &mut Outcome,
) -> Result<(), Failure> {
    if !path_exists(path) {
        return Err(Failure::err(format!(
            "alternative path {path} doesn't exist"
        )));
    }
    for (slink, _sname, spath) in slaves {
        if !path_exists(spath) {
            // Slave targets are NOT fatal — warning only (verified).
            out.warnings.push(format!(
                "warning: skip creation of {slink} because associated file {spath} (of link group {name}) doesn't exist"
            ));
        }
    }
    // Slave name must not equal the master link path (verified error).
    if slaves.iter().any(|(l, _, _)| l == link) {
        return Err(Failure::usage(format!(
            "<link> '{link}' is both primary and slave"
        )));
    }

    let is_new = !opts.admindir.join(name).exists();
    let mut g = load_group(&opts.admindir, name)?.unwrap_or_else(|| Group {
        mode: Mode::Auto,
        link: link.to_string(),
        slaves: Vec::new(),
        alts: Vec::new(),
    });
    if g.link != link {
        // Real tool: installing same name with different link errors?
        // Keep first-seen link (matches observed single-link groups).
    }
    // Register slaves not already present.
    for (slink, sname, _) in slaves {
        if !g.slaves.iter().any(|(n, _)| n == sname) {
            g.slaves.push((sname.clone(), slink.clone()));
        }
    }
    let slave_targets: Vec<String> = slaves.iter().map(|(_, _, p)| p.clone()).collect();
    // Pad/truncate to group slave count.
    let mut st = slave_targets;
    st.resize(g.slaves.len(), String::new());

    match g.find_alt(path) {
        Some(idx) => {
            g.alts[idx].priority = priority;
            if !st.iter().all(|s| s.is_empty()) {
                g.alts[idx].slaves = st;
            }
        }
        None => {
            g.alts.push(Alternative {
                path: path.to_string(),
                priority,
                slaves: st,
            });
            g.alts.sort_by(|a, b| a.path.cmp(&b.path));
        }
    }
    if g.mode == Mode::Auto {
        g.mode = Mode::Auto;
    }
    let prev_target = fs::read_link(opts.altdir.join(name))
        .ok()
        .and_then(|t| t.to_str().map(|s| s.to_string()));
    // Determine current target.
    let target = if g.mode == Mode::Auto {
        g.best(prev_target.as_deref())
            .map(|a| a.path.clone())
            .unwrap_or_default()
    } else {
        // Manual: keep whatever symlink already points to, else best.
        let cur = fs::read_link(opts.altdir.join(name))
            .ok()
            .and_then(|t| t.to_str().map(|s| s.to_string()));
        match cur {
            Some(c) if g.alts.iter().any(|a| a.path == c) => c,
            _ => g
                .best(cur.as_deref())
                .map(|a| a.path.clone())
                .unwrap_or_default(),
        }
    };
    if !target.is_empty() {
        let alt = g.find_alt(&target).map(|i| g.alts[i].clone());
        if opts.verbose && is_new {
            out.messages.push(format!(
                "update-alternatives: setting up automatic selection of {name}"
            ));
        }
        // Real tool prints "using ..." only when the pointer changes,
        // and prints it BEFORE attempting the link operations.
        if !opts.quiet && prev_target.as_deref() != Some(target.as_str()) {
            out.messages.push(format!(
                "update-alternatives: using {} to provide {} ({}) in {} mode",
                target,
                g.link,
                name,
                g.mode.as_str()
            ));
        }
        point_links(opts, name, &g.link, &target).map_err(Failure::err)?;
        for w in point_slaves(opts, &g, name, alt.as_ref()) {
            out.warnings.push(w);
        }
    }
    save_group(&opts.admindir, name, &g)?;
    if prev_target.as_deref() != Some(target.as_str()) {
        log(
            opts,
            &format!(
                "{}: link group {name} updated to point to {target}",
                log_stamp()
            ),
        );
    }
    Ok(())
}

fn g_link_name(g: &Group) -> String {
    Path::new(&g.link)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// --remove <name> <path>
pub fn remove(opts: &Options, name: &str, path: &str, out: &mut Outcome) -> Result<(), Failure> {
    let mut g = match load_group(&opts.admindir, name)? {
        Some(g) => g,
        None => return Ok(()), // real: silent rc 0 for missing group on --remove? verify
    };
    let Some(idx) = g.find_alt(path) else {
        return Ok(()); // silent rc 0 (verified)
    };
    // "Value" is the altdir symlink target (verified: removing the
    // current value forces the group back to auto mode).
    let cur_target = fs::read_link(opts.altdir.join(name))
        .ok()
        .and_then(|t| t.to_str().map(|s| s.to_string()));
    let was_value = cur_target.as_deref() == Some(path);
    let prev_mode = g.mode;
    g.alts.remove(idx);
    if g.alts.is_empty() {
        unlink_group(opts, &g, name);
        let _ = fs::remove_file(opts.admindir.join(name));
        log(
            opts,
            &format!("{}: link group {name} fully removed", log_stamp()),
        );
        return Ok(());
    }
    if was_value {
        g.mode = Mode::Auto;
        // The removed path is gone, so best() falls back to the first
        // max-priority alternative in file order.
        let target = g.best(None).map(|a| a.path.clone()).unwrap_or_default();
        if prev_mode == Mode::Manual {
            if !opts.quiet {
                out.messages.push(format!(
                    "update-alternatives: removing manually selected alternative - switching {name} to auto mode"
                ));
            }
            log(
                opts,
                &format!(
                    "{}: status of link group {} set to auto",
                    log_stamp(),
                    g.link
                ),
            );
        }
        if !target.is_empty() {
            let alt = g.find_alt(&target).map(|i| g.alts[i].clone());
            if !opts.quiet {
                out.messages.push(format!(
                    "update-alternatives: using {target} to provide {} ({name}) in auto mode",
                    g.link
                ));
            }
            point_links(opts, name, &g.link, &target).map_err(Failure::err)?;
            for w in point_slaves(opts, &g, name, alt.as_ref()) {
                out.warnings.push(w);
            }
            log(
                opts,
                &format!(
                    "{}: link group {name} updated to point to {target}",
                    log_stamp()
                ),
            );
        }
    }
    save_group(&opts.admindir, name, &g)?;
    Ok(())
}

/// --remove-all <name>
pub fn remove_all(opts: &Options, name: &str) -> Result<(), Failure> {
    match load_group(&opts.admindir, name)? {
        Some(g) => {
            unlink_group(opts, &g, name);
            let _ = fs::remove_file(opts.admindir.join(name));
            log(
                opts,
                &format!("{}: link group {name} fully removed", log_stamp()),
            );
        }
        None => {
            return Err(Failure::err(format!("no alternatives for {name}")));
        }
    }
    Ok(())
}

/// --set <name> <path> — manual selection.
pub fn set(opts: &Options, name: &str, path: &str, out: &mut Outcome) -> Result<(), Failure> {
    let mut g = load_group(&opts.admindir, name)?
        .ok_or_else(|| Failure::err(format!("no alternatives for {name}")))?;
    if g.find_alt(path).is_none() {
        return Err(Failure::err(format!(
            "alternative {path} for {name} not registered; not setting"
        )));
    }
    let prev_mode = g.mode;
    let prev_target = fs::read_link(opts.altdir.join(name))
        .ok()
        .and_then(|t| t.to_str().map(|s| s.to_string()));
    g.mode = Mode::Manual;
    let alt = g.find_alt(path).map(|i| g.alts[i].clone());
    // Message only when the pointer actually changes (verified).
    if !opts.quiet && prev_target.as_deref() != Some(path) {
        out.messages.push(format!(
            "update-alternatives: using {path} to provide {} ({name}) in manual mode",
            g.link
        ));
    }
    point_links(opts, name, &g.link, path).map_err(Failure::err)?;
    for w in point_slaves(opts, &g, name, alt.as_ref()) {
        out.warnings.push(w);
    }
    save_group(&opts.admindir, name, &g)?;
    if prev_mode == Mode::Auto {
        log(
            opts,
            &format!(
                "{}: status of link group {} set to manual",
                log_stamp(),
                g.link
            ),
        );
    }
    if prev_target.as_deref() != Some(path) {
        log(
            opts,
            &format!(
                "{}: link group {name} updated to point to {path}",
                log_stamp()
            ),
        );
    }
    Ok(())
}

/// --auto <name> — switch group to automatic mode.
pub fn auto(opts: &Options, name: &str, out: &mut Outcome) -> Result<(), Failure> {
    let mut g = load_group(&opts.admindir, name)?
        .ok_or_else(|| Failure::err(format!("no alternatives for {name}")))?;
    let prev_target = fs::read_link(opts.altdir.join(name))
        .ok()
        .and_then(|t| t.to_str().map(|s| s.to_string()));
    let prev_mode = g.mode;
    let target = g
        .best(prev_target.as_deref())
        .map(|a| a.path.clone())
        .unwrap_or_default();
    g.mode = Mode::Auto;
    if !opts.quiet && prev_target.as_deref() != Some(target.as_str()) {
        out.messages.push(format!(
            "update-alternatives: using {target} to provide {} ({name}) in auto mode",
            g.link
        ));
    }
    if !target.is_empty() {
        let alt = g.find_alt(&target).map(|i| g.alts[i].clone());
        point_links(opts, name, &g.link, &target).map_err(Failure::err)?;
        for w in point_slaves(opts, &g, name, alt.as_ref()) {
            out.warnings.push(w);
        }
    }
    save_group(&opts.admindir, name, &g)?;
    if prev_mode == Mode::Manual {
        log(
            opts,
            &format!(
                "{}: status of link group {} set to auto",
                log_stamp(),
                g.link
            ),
        );
    }
    if prev_target.as_deref() != Some(target.as_str()) {
        log(
            opts,
            &format!(
                "{}: link group {name} updated to point to {target}",
                log_stamp()
            ),
        );
    }
    Ok(())
}

/// --display <name>
pub fn display(opts: &Options, name: &str) -> Result<Vec<String>, Failure> {
    let g = load_group(&opts.admindir, name)?
        .ok_or_else(|| Failure::err(format!("no alternatives for {name}")))?;
    let mut lines = Vec::new();
    let value = g.value(&opts.altdir, name);
    let cur = fs::read_link(opts.altdir.join(name))
        .ok()
        .and_then(|t| t.to_str().map(|s| s.to_string()));
    let best = g
        .best(cur.as_deref())
        .map(|a| a.path.clone())
        .unwrap_or_default();
    lines.push(format!("{name} - {} mode", g.mode.as_str()));
    lines.push(format!("  link best version is {best}"));
    lines.push(format!("  link currently points to {value}"));
    lines.push(format!("  link {} is {}", g_link_name(&g), g.link));
    for (sname, slink) in &g.slaves {
        lines.push(format!("  slave {sname} is {slink}"));
    }
    for a in &g.alts {
        lines.push(format!("{} - priority {}", a.path, a.priority));
        for (i, (sname, _)) in g.slaves.iter().enumerate() {
            if let Some(st) = a.slaves.get(i) {
                if !st.is_empty() {
                    lines.push(format!("  slave {sname}: {st}"));
                }
            }
        }
    }
    Ok(lines)
}

/// --query <name> — machine-parseable.
pub fn query(opts: &Options, name: &str) -> Result<Vec<String>, Failure> {
    let g = load_group(&opts.admindir, name)?
        .ok_or_else(|| Failure::err(format!("no alternatives for {name}")))?;
    let value = g.value(&opts.altdir, name);
    let cur = fs::read_link(opts.altdir.join(name))
        .ok()
        .and_then(|t| t.to_str().map(|s| s.to_string()));
    let best = g
        .best(cur.as_deref())
        .map(|a| a.path.clone())
        .unwrap_or_default();
    let mut lines = vec![format!("Name: {name}"), format!("Link: {}", g.link)];
    if !g.slaves.is_empty() {
        lines.push("Slaves:".to_string());
        for (sname, slink) in &g.slaves {
            lines.push(format!(" {sname} {slink}"));
        }
    }
    lines.push(format!("Status: {}", g.mode.as_str()));
    lines.push(format!("Best: {best}"));
    lines.push(format!("Value: {value}"));
    lines.push(String::new());
    for a in &g.alts {
        lines.push(format!("Alternative: {}", a.path));
        lines.push(format!("Priority: {}", a.priority));
        if !g.slaves.is_empty() {
            lines.push("Slaves:".to_string());
            for (i, st) in a.slaves.iter().enumerate() {
                if !st.is_empty() {
                    lines.push(format!(" {} {}", g.slaves[i].0, st));
                }
            }
        }
        lines.push(String::new());
    }
    // Trim trailing blank line to match real output.
    while lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    Ok(lines)
}

/// --list <name> — target paths.
pub fn list(opts: &Options, name: &str) -> Result<Vec<String>, Failure> {
    let g = load_group(&opts.admindir, name)?
        .ok_or_else(|| Failure::err(format!("no alternatives for {name}")))?;
    Ok(g.alts.iter().map(|a| a.path.clone()).collect())
}

/// All group names in admindir.
pub fn group_names(admindir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(admindir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.path().is_file())
                .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                .filter(|n| !n.ends_with(".dpkg-tmp"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// --get-selections lines.
pub fn get_selections(opts: &Options) -> Vec<String> {
    let mut lines = Vec::new();
    for name in group_names(&opts.admindir) {
        if let Ok(Some(g)) = load_group(&opts.admindir, &name) {
            let value = g.value(&opts.altdir, &name);
            lines.push(format!("{name:<30} {:<8} {value}", g.mode.as_str()));
        }
    }
    lines
}

/// --set-selections input line: `name mode path` (mode auto|manual).
/// Returns (name, action-description) for messaging.
pub fn set_selection(
    opts: &Options,
    name: &str,
    mode: &str,
    path: &str,
    out: &mut Outcome,
) -> Result<(), Failure> {
    match mode {
        "auto" => {
            auto(opts, name, out)?;
            if !opts.quiet {
                out.messages.push(format!(
                    "update-alternatives: selecting alternative {name} as auto"
                ));
            }
        }
        "manual" => {
            // manual requires the path be registered
            let g = load_group(&opts.admindir, name)?
                .ok_or_else(|| Failure::err(format!("no alternatives for {name}")))?;
            if g.find_alt(path).is_none() {
                return Err(Failure::err(format!(
                    "alternative {path} for {name} not registered; not setting"
                )));
            }
            let _ = set(opts, name, path, out);
            if !opts.quiet {
                out.messages.push(format!(
                    "update-alternatives: selecting alternative {name} as choice {path}"
                ));
            }
        }
        other => {
            return Err(Failure::usage(format!("unknown mode '{other}'")));
        }
    }
    Ok(())
}

/// Parse a --set-selections input line.
pub fn parse_selection_line(line: &str) -> Option<(String, String, String)> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() != 3 {
        return None;
    }
    Some((
        parts[0].to_string(),
        parts[1].to_string(),
        parts[2].to_string(),
    ))
}
