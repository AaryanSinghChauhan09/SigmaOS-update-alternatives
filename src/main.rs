// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! update-alternatives CLI — dpkg-compatible interface.

use sigmaos_update_alternatives as ua;
use std::io::BufRead;
use std::path::PathBuf;
use std::process::ExitCode;

const PROG: &str = "update-alternatives";
const HINT: &str = "Use ‘update-alternatives --help’ for program usage information.";

/// getopt-style usage error: "prog: msg" + blank + hint, no "error:".
fn usage_error(msg: &str) -> i32 {
    eprintln!("{PROG}: {msg}");
    eprintln!();
    eprintln!("{HINT}");
    2
}

/// Semantic argument error: "prog: error: msg", no hint.
fn arg_error(msg: &str) -> i32 {
    eprintln!("{PROG}: error: {msg}");
    2
}

fn usage() -> &'static str {
    "Usage: update-alternatives [<option>…] <command>\n\nCommands:\n  --install <link> <name> <path> <priority>\n    [--slave <link> <name> <path>] ...\n                           add a group of alternatives to the system.\n  --remove <name> <path>   remove <path> from the <name> group alternative.\n  --remove-all <name>      remove <name> group from the alternatives system.\n  --auto <name>            switch the master link <name> to automatic mode.\n  --display <name>         display information about the <name> group.\n  --query <name>           machine parseable version of --display <name>.\n  --list <name>            display all targets of the <name> group.\n  --get-selections         list master alternative names and their status.\n  --set-selections         read alternative status from standard input.\n  --config <name>          show alternatives for the <name> group and ask the\n                           user to select which one to use.\n  --set <name> <path>      set <path> as alternative for <name>.\n  --all                    call --config on all alternatives.\n\n<link> is the symlink pointing to /etc/alternatives/<name>.\n  (e.g. /usr/bin/pager)\n<name> is the master name for this link group.\n  (e.g. pager)\n<path> is the location of one of the alternative target files.\n  (e.g. /usr/bin/less)\n<priority> is an integer; options with higher numbers have higher priority in\n  automatic mode.\n\nOptions:\n  --altdir <directory>     change the alternatives directory\n                             (default is /etc/alternatives).\n  --admindir <directory>   change the administrative directory\n                             (default is /var/lib/dpkg/alternatives).\n  --instdir <directory>    change the installation directory.\n  --root <directory>       change the filesystem root directory.\n  --log <file>             change the log file.\n  --force                  allow replacing files with alternative links.\n  --skip-auto              skip prompt for alternatives correctly configured\n                           in automatic mode (relevant for --config only)\n  --quiet                  quiet operation, minimal output.\n  --verbose                verbose operation, more output.\n  --debug                  debug output, way more output.\n  --help                   show this help message.\n  --version                show the version.\n"
}

struct Parsed {
    opts: ua::Options,
    cmd: Cmd,
}

enum Cmd {
    Install {
        link: String,
        name: String,
        path: String,
        priority: i64,
        slaves: Vec<(String, String, String)>,
    },
    Remove {
        name: String,
        path: String,
    },
    RemoveAll(String),
    Auto(String),
    Display(String),
    Query(String),
    List(String),
    GetSelections,
    SetSelections,
    Config(String),
    All,
    Set {
        name: String,
        path: String,
    },
}

/// Option value: missing → "<opt> needs a <directory|file> argument".
fn opt_value(args: &[String], i: &mut usize, opt: &str, kind: &str) -> Result<String, i32> {
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| usage_error(&format!("{opt} needs a <{kind}> argument")))
}

/// Command argument presence check → "<cmd> needs <spec>".
fn need_args(args: &[String], i: usize, n: usize, spec: &str, cmd: &str) -> Result<(), i32> {
    if i + n > args.len() {
        return Err(usage_error(&format!("{cmd} needs {spec}")));
    }
    Ok(())
}

/// Trailing arguments after a command → "error: unknown argument 'X'".
fn check_trailing(args: &[String], i: usize) -> Result<(), i32> {
    if let Some(a) = args.get(i) {
        return Err(arg_error(&format!("unknown argument '{a}'")));
    }
    Ok(())
}

fn parse_args() -> Result<Parsed, i32> {
    let mut opts = ua::Options::new();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].clone();
        match a.as_str() {
            "--help" | "-?" | "--usage" => {
                print!("{}", usage());
                return Err(0);
            }
            "--version" => {
                println!("update-alternatives (SigmaOS) 1.22.0");
                return Err(0);
            }
            "--altdir" => {
                opts.altdir = PathBuf::from(opt_value(&args, &mut i, "--altdir", "directory")?)
            }
            "--admindir" => {
                opts.admindir = PathBuf::from(opt_value(&args, &mut i, "--admindir", "directory")?)
            }
            "--instdir" => {
                opts.instdir = Some(PathBuf::from(opt_value(
                    &args,
                    &mut i,
                    "--instdir",
                    "directory",
                )?))
            }
            "--root" => {
                let r = PathBuf::from(opt_value(&args, &mut i, "--root", "directory")?);
                opts.altdir = r.join("etc/alternatives");
                opts.admindir = r.join("var/lib/dpkg/alternatives");
                opts.instdir = Some(r.clone());
                opts.root = Some(r);
            }
            "--log" => opts.log = Some(PathBuf::from(opt_value(&args, &mut i, "--log", "file")?)),
            "--force" => opts.force = true,
            "--quiet" => opts.quiet = true,
            "--verbose" => opts.verbose = true,
            "--debug" => opts.debug = true,
            "--skip-auto" => {}
            s if s.starts_with("--altdir=") => opts.altdir = PathBuf::from(&s["--altdir=".len()..]),
            s if s.starts_with("--admindir=") => {
                opts.admindir = PathBuf::from(&s["--admindir=".len()..])
            }
            s if s.starts_with("--instdir=") => {
                opts.instdir = Some(PathBuf::from(&s["--instdir=".len()..]))
            }
            s if s.starts_with("--root=") => {
                let r = PathBuf::from(&s["--root=".len()..]);
                opts.altdir = r.join("etc/alternatives");
                opts.admindir = r.join("var/lib/dpkg/alternatives");
                opts.instdir = Some(r.clone());
                opts.root = Some(r);
            }
            s if s.starts_with("--log=") => opts.log = Some(PathBuf::from(&s["--log=".len()..])),
            "--install" => {
                i += 1;
                need_args(&args, i, 4, "<link> <name> <path> <priority>", "--install")?;
                let link = args[i].clone();
                let name = args[i + 1].clone();
                let path = args[i + 2].clone();
                let prio_s = &args[i + 3];
                let priority: i64 = prio_s
                    .parse()
                    .map_err(|_| usage_error(&format!("priority '{prio_s}' must be an integer")))?;
                i += 4;
                let mut slaves: Vec<(String, String, String)> = Vec::new();
                while i < args.len() && args[i] == "--slave" {
                    need_args(&args, i + 1, 3, "<link> <name> <path>", "--slave")?;
                    let slink = args[i + 1].clone();
                    let sname = args[i + 2].clone();
                    let spath = args[i + 3].clone();
                    // Validation order verified against the real tool:
                    // primary clashes before duplicate detection.
                    if slink == link {
                        return Err(usage_error(&format!(
                            "<link> '{slink}' is both primary and slave"
                        )));
                    }
                    if sname == name {
                        return Err(usage_error(&format!(
                            "<name> '{sname}' is both primary and slave"
                        )));
                    }
                    if slaves.iter().any(|(l, _, _)| *l == slink) {
                        return Err(usage_error(&format!("duplicate slave <link> '{slink}'")));
                    }
                    if slaves.iter().any(|(_, n, _)| *n == sname) {
                        return Err(usage_error(&format!("duplicate slave <name> '{sname}'")));
                    }
                    slaves.push((slink, sname, spath));
                    i += 4;
                }
                check_trailing(&args, i)?;
                return Ok(Parsed {
                    opts,
                    cmd: Cmd::Install {
                        link,
                        name,
                        path,
                        priority,
                        slaves,
                    },
                });
            }
            "--remove" => {
                i += 1;
                need_args(&args, i, 2, "<name> <path>", "--remove")?;
                check_trailing(&args, i + 2)?;
                return Ok(Parsed {
                    opts,
                    cmd: Cmd::Remove {
                        name: args[i].clone(),
                        path: args[i + 1].clone(),
                    },
                });
            }
            "--remove-all" => {
                i += 1;
                need_args(&args, i, 1, "<name>", "--remove-all")?;
                check_trailing(&args, i + 1)?;
                return Ok(Parsed {
                    opts,
                    cmd: Cmd::RemoveAll(args[i].clone()),
                });
            }
            "--auto" => {
                i += 1;
                need_args(&args, i, 1, "<name>", "--auto")?;
                check_trailing(&args, i + 1)?;
                return Ok(Parsed {
                    opts,
                    cmd: Cmd::Auto(args[i].clone()),
                });
            }
            "--display" => {
                i += 1;
                need_args(&args, i, 1, "<name>", "--display")?;
                check_trailing(&args, i + 1)?;
                return Ok(Parsed {
                    opts,
                    cmd: Cmd::Display(args[i].clone()),
                });
            }
            "--query" => {
                i += 1;
                need_args(&args, i, 1, "<name>", "--query")?;
                check_trailing(&args, i + 1)?;
                return Ok(Parsed {
                    opts,
                    cmd: Cmd::Query(args[i].clone()),
                });
            }
            "--list" => {
                i += 1;
                need_args(&args, i, 1, "<name>", "--list")?;
                check_trailing(&args, i + 1)?;
                return Ok(Parsed {
                    opts,
                    cmd: Cmd::List(args[i].clone()),
                });
            }
            "--get-selections" => {
                check_trailing(&args, i + 1)?;
                return Ok(Parsed {
                    opts,
                    cmd: Cmd::GetSelections,
                });
            }
            "--set-selections" => {
                check_trailing(&args, i + 1)?;
                return Ok(Parsed {
                    opts,
                    cmd: Cmd::SetSelections,
                });
            }
            "--config" => {
                i += 1;
                need_args(&args, i, 1, "<name>", "--config")?;
                check_trailing(&args, i + 1)?;
                return Ok(Parsed {
                    opts,
                    cmd: Cmd::Config(args[i].clone()),
                });
            }
            "--all" => {
                check_trailing(&args, i + 1)?;
                return Ok(Parsed {
                    opts,
                    cmd: Cmd::All,
                });
            }
            "--set" => {
                i += 1;
                need_args(&args, i, 2, "<name> <path>", "--set")?;
                check_trailing(&args, i + 2)?;
                return Ok(Parsed {
                    opts,
                    cmd: Cmd::Set {
                        name: args[i].clone(),
                        path: args[i + 1].clone(),
                    },
                });
            }
            s if s.starts_with('-') => {
                return Err(usage_error(&format!("unknown option '{s}'")));
            }
            _ => {
                return Err(arg_error(&format!("unknown argument '{a}'")));
            }
        }
        i += 1;
    }
    Err(usage_error(
        "need --display, --query, --list, --get-selections, --config, --set, --set-selections, --install, --remove, --all, --remove-all or --auto",
    ))
}

fn report_failure(f: &ua::Failure) -> ExitCode {
    if f.hint {
        eprintln!("{PROG}: error: {}", f.message);
        eprintln!();
        eprintln!("{HINT}");
    } else {
        eprintln!("{PROG}: error: {}", f.message);
    }
    ExitCode::from(2)
}

fn print_outcome(opts: &ua::Options, out: &ua::Outcome) {
    for w in &out.warnings {
        if !opts.quiet {
            eprintln!("{PROG}: {w}");
        }
    }
    for m in &out.messages {
        println!("{m}");
    }
}

fn run_config(opts: &ua::Options, name: &str) -> Result<ua::Outcome, ua::Failure> {
    let g = ua::load_group(&opts.admindir, name)?
        .ok_or_else(|| ua::Failure::err(format!("no alternatives for {name}")))?;
    let mut out = ua::Outcome::default();
    let value = g.value(&opts.altdir, name);
    let cur = std::fs::read_link(opts.altdir.join(name))
        .ok()
        .and_then(|t| t.to_str().map(|s| s.to_string()));
    let best_path = g
        .best(cur.as_deref())
        .map(|b| b.path.clone())
        .unwrap_or_default();
    println!(
        "There is {} choice{} for the alternative {} (providing {}).",
        g.alts.len(),
        if g.alts.len() == 1 { "" } else { "s" },
        name,
        g.link
    );
    println!();
    println!("  Selection    Path            Priority   Status");
    println!("------------------------------------------------------------");
    for (i, a) in g.alts.iter().enumerate() {
        let marker = if a.path == value { "*" } else { " " };
        // Real tool marks only the auto-selected alternative as
        // "auto mode"; everything else shows "manual mode".
        let status = if g.mode == ua::Mode::Auto && a.path == best_path {
            "auto mode"
        } else {
            "manual mode"
        };
        println!(
            "{marker} {i:<13} {:<15} {:<10} {}",
            a.path, a.priority, status
        );
    }
    if g.alts.len() <= 1 {
        return Ok(out);
    }
    // Read selection from stdin (non-interactive safe).
    let stdin = std::io::stdin();
    let mut line = String::new();
    let _ = stdin.lock().read_line(&mut line);
    if let Ok(idx) = line.trim().parse::<usize>() {
        if let Some(a) = g.alts.get(idx) {
            let path = a.path.clone();
            drop(g);
            let mut o2 = ua::Outcome::default();
            ua::set(opts, name, &path, &mut o2)?;
            out.messages.extend(o2.messages);
            out.warnings.extend(o2.warnings);
        }
    }
    Ok(out)
}

fn main() -> ExitCode {
    let parsed = match parse_args() {
        Ok(p) => p,
        Err(code) => return ExitCode::from(code as u8),
    };
    let opts = parsed.opts;
    let cmd = parsed.cmd;
    // The real tool logs "run with ..." only for state-changing
    // commands (verified: --display/--query/--list/--get-selections
    // produce no log lines).
    let mutating = matches!(
        cmd,
        Cmd::Install { .. }
            | Cmd::Remove { .. }
            | Cmd::RemoveAll(_)
            | Cmd::Auto(_)
            | Cmd::Set { .. }
            | Cmd::Config(_)
            | Cmd::All
            | Cmd::SetSelections
    );
    // --remove of a nonexistent group/alternative is a silent no-op
    // that the real tool does not log.
    // --remove of a nonexistent group is a silent no-op that the real
    // tool does not log (an existing group always logs, even when the
    // alternative is not registered).
    let silent_noop = matches!(&cmd, Cmd::Remove { name, .. } if {
        matches!(ua::load_group(&opts.admindir, name), Ok(None))
    });
    if mutating && !silent_noop {
        let argv: Vec<String> = std::env::args().skip(1).collect();
        ua::log(
            &opts,
            &format!("{}: run with {}", ua::log_stamp(), argv.join(" ")),
        );
    }

    let result: Result<ua::Outcome, ua::Failure> = (|| {
        let mut out = ua::Outcome::default();
        match cmd {
            Cmd::Install {
                link,
                name,
                path,
                priority,
                slaves,
            } => ua::install(&opts, &link, &name, &path, priority, &slaves, &mut out)?,
            Cmd::Remove { name, path } => ua::remove(&opts, &name, &path, &mut out)?,
            Cmd::RemoveAll(name) => ua::remove_all(&opts, &name)?,
            Cmd::Auto(name) => ua::auto(&opts, &name, &mut out)?,
            Cmd::Set { name, path } => ua::set(&opts, &name, &path, &mut out)?,
            Cmd::Display(name) => {
                for l in ua::display(&opts, &name)? {
                    println!("{l}");
                }
            }
            Cmd::Query(name) => {
                for l in ua::query(&opts, &name)? {
                    println!("{l}");
                }
            }
            Cmd::List(name) => {
                for l in ua::list(&opts, &name)? {
                    println!("{l}");
                }
            }
            Cmd::GetSelections => {
                for l in ua::get_selections(&opts) {
                    println!("{l}");
                }
            }
            Cmd::SetSelections => {
                let stdin = std::io::stdin();
                for line in stdin.lock().lines() {
                    let line = match line {
                        Ok(l) => l,
                        Err(_) => break,
                    };
                    if line.trim().is_empty() {
                        continue;
                    }
                    let Some((name, mode, path)) = ua::parse_selection_line(&line) else {
                        continue;
                    };
                    // Unknown group → "skip unknown alternative" (verified).
                    if ua::load_group(&opts.admindir, &name)
                        .ok()
                        .flatten()
                        .is_none()
                    {
                        if !opts.quiet {
                            eprintln!("{PROG}: skip unknown alternative {name}");
                        }
                        continue;
                    }
                    let mut o2 = ua::Outcome::default();
                    match ua::set_selection(&opts, &name, &mode, &path, &mut o2) {
                        Ok(()) => {
                            out.messages.extend(o2.messages);
                            out.warnings.extend(o2.warnings);
                        }
                        Err(f) => return Err(f),
                    }
                }
            }
            Cmd::Config(name) => {
                let o = run_config(&opts, &name)?;
                out.messages.extend(o.messages);
                out.warnings.extend(o.warnings);
            }
            Cmd::All => {
                for name in ua::group_names(&opts.admindir) {
                    let o = run_config(&opts, &name)?;
                    out.messages.extend(o.messages);
                    out.warnings.extend(o.warnings);
                }
            }
        }
        Ok(out)
    })();

    match result {
        Ok(out) => {
            print_outcome(&opts, &out);
            ua::flush_log(&opts);
            ExitCode::SUCCESS
        }
        Err(f) => {
            ua::discard_log();
            report_failure(&f)
        }
    }
}
