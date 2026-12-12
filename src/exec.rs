use crate::builtins;
use crate::compat;
use crate::config::Config;
use crate::parser::{self, Redirect, SequenceItem};
use std::fs::{File, OpenOptions};
use std::io;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
struct Job {
    id: usize,
    pid: u32,
    cmd: String,
    status: String,
}

fn jobs() -> &'static Mutex<Vec<Job>> {
    static JOBS: OnceLock<Mutex<Vec<Job>>> = OnceLock::new();
    JOBS.get_or_init(|| Mutex::new(Vec::new()))
}

fn next_job_id() -> usize {
    let j = jobs().lock().unwrap();
    j.iter().map(|x| x.id).max().unwrap_or(0) + 1
}

pub fn list_jobs() -> Vec<String> {
    let mut j = jobs().lock().unwrap();
    // refresh status
    for job in j.iter_mut() {
        let alive = std::path::Path::new(&format!("/proc/{}", job.pid)).exists();
        if !alive && job.status == "running" { job.status = "done".into(); }
    }
    j.iter().map(|x| format!("[{}] {} {}  {}", x.id, x.pid, x.status, x.cmd)).collect()
}

#[derive(Debug)]
pub enum ExecResult {
    Continue(i32),
    Exit(i32),
}

pub fn execute_line(line: &str, cfg: &mut Config, last_status: i32) -> ExecResult {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return ExecResult::Continue(last_status);
    }

    // quick builtins that should bypass parser/fallback in simple form
    if trimmed == "exit" || trimmed.starts_with("exit ") {
        let code = trimmed
            .split_whitespace()
            .nth(1)
            .and_then(|n| n.parse::<i32>().ok())
            .unwrap_or(last_status);
        return ExecResult::Exit(code);
    }

    // complex syntax -> fallback to zsh/bash
    if parser::needs_fallback(trimmed) {
        let code = compat::run_fallback(cfg, trimmed);
        return ExecResult::Continue(code);
    }
    // full compat mode: delegate execution to fallback shell, but keep stateful builtins local
    if cfg.compat_mode == "full" {
        let first = trimmed.split_whitespace().next().unwrap_or("");
        let stateful = ["cd","export","alias","unalias","source",".","settarget","mkcd","up","exit"];
        if !stateful.contains(&first) {
            let code = compat::run_fallback(cfg, trimmed);
            return ExecResult::Continue(code);
        }
    }

    let expanded = expand_aliases(trimmed, cfg);
    let items = match parser::parse_line(&expanded) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("kiss: english please. ({e})");
            return ExecResult::Continue(2);
        }
    };

    let mut status = last_status;
    let mut i = 0;
    while i < items.len() {
        match &items[i] {
            SequenceItem::Pipeline(p) => {
                // look ahead for connector
                let connector = items.get(i + 1);
                let run_in_bg = matches!(connector, Some(SequenceItem::Background));
                if run_in_bg {
                    status = execute_pipeline_bg(p, cfg, status);
                } else {
                    status = execute_pipeline(p, cfg, status);
                }

                // handle connector
                match connector {
                    Some(SequenceItem::And) => {
                        i += 2;
                        if status != 0 {
                            // skip next pipeline
                            if i < items.len() { i += 1; }
                            // also consume its connector if present
                        }
                    }
                    Some(SequenceItem::Or) => {
                        i += 2;
                        if status == 0 {
                            if i < items.len() { i += 1; }
                        }
                    }
                    Some(SequenceItem::Semi) | Some(SequenceItem::Background) => {
                        i += 2;
                    }
                    _ => { i += 1; }
                }
            }
            _ => { i += 1; }
        }
    }

    ExecResult::Continue(status)
}

fn expand_aliases(line: &str, cfg: &Config) -> String {
    // expand only the first word, once (simple)
    let mut parts = line.splitn(2, char::is_whitespace);
    let first = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("");
    if let Some(repl) = cfg.aliases.get(first) {
        if rest.is_empty() { repl.clone() } else { format!("{repl} {rest}") }
    } else {
        line.to_string()
    }
}


fn expand_word(w: &str, last_status: i32, fallback_shell: &str) -> String {
    let mut out = String::new();
    let mut chars = w.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '$' {
            if chars.peek() == Some(&'?') { chars.next(); out.push_str(&last_status.to_string()); continue; }
            if chars.peek() == Some(&'(') {
                chars.next(); // (
                // capture until matching )
                let mut cmd = String::new();
                let mut depth = 1;
                while let Some(ch) = chars.next() {
                    if ch == '(' { depth += 1; cmd.push(ch); }
                    else if ch == ')' { depth -= 1; if depth == 0 { break; } cmd.push(ch); }
                    else { cmd.push(ch); }
                }
                if let Ok(o) = std::process::Command::new(fallback_shell).arg("-c").arg(&cmd).output() {
                    let mut val = String::from_utf8_lossy(&o.stdout).to_string();
                    // trim trailing newlines like shell
                    while val.ends_with('\n') || val.ends_with('\r') { val.pop(); }
                    out.push_str(&val);
                }
                continue;
            }
            if chars.peek() == Some(&'{') {
                chars.next();
                let mut name = String::new();
                while let Some(&ch) = chars.peek() {
                    chars.next();
                    if ch == '}' { break; }
                    name.push(ch);
                }
                // support ${VAR:-default}
                if let Some(idx) = name.find(":-") {
                    let (k, def) = name.split_at(idx);
                    let def = &def[2..];
                    let v = std::env::var(k).unwrap_or_default();
                    out.push_str(&if v.is_empty() { def.to_string() } else { v });
                } else {
                    out.push_str(&std::env::var(&name).unwrap_or_default());
                }
                continue;
            }
            let mut name = String::new();
            while let Some(&ch) = chars.peek() {
                if ch.is_ascii_alphanumeric() || ch == '_' { name.push(ch); chars.next(); } else { break; }
            }
            if name.is_empty() { out.push('$'); } else { out.push_str(&std::env::var(&name).unwrap_or_default()); }
        } else if c == '`' {
            let mut cmd = String::new();
            while let Some(ch) = chars.next() { if ch == '`' { break; } cmd.push(ch); }
            if let Ok(o) = std::process::Command::new(fallback_shell).arg("-c").arg(&cmd).output() {
                let mut val = String::from_utf8_lossy(&o.stdout).to_string();
                while val.ends_with('\n') || val.ends_with('\r') { val.pop(); }
                out.push_str(&val);
            }
        } else if c == '~' && out.is_empty() {
            if chars.peek().is_none() || chars.peek() == Some(&'/') {
                out.push_str(&dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("~")).to_string_lossy());
            } else { out.push('~'); }
        } else {
            out.push(c);
        }
    }
    out
}

fn glob_expand(argv: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for a in argv {
        if a.contains('*') || a.contains('?') {
            let (dir, pat) = if let Some(idx) = a.rfind('/') {
                (&a[..idx+1], &a[idx+1..])
            } else {
                ("", a.as_str())
            };
            let search_dir = if dir.is_empty() { ".".to_string() } else if dir.starts_with('~') {
                let home = dirs::home_dir().unwrap_or_default().to_string_lossy().to_string();
                format!("{}{}", home, &dir[1..])
            } else { dir.to_string() };
            let mut matches: Vec<String> = Vec::new();
            if let Ok(entries) = std::fs::read_dir(&search_dir) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') && !pat.starts_with('.') { continue; }
                    if glob_match(pat, &name) {
                        let full = if dir.is_empty() { name } else { format!("{}{}", dir, name) };
                        matches.push(full);
                    }
                }
            }
            matches.sort();
            if matches.is_empty() { out.push(a.clone()); } else { out.extend(matches); }
        } else {
            out.push(a.clone());
        }
    }
    out
}

fn glob_match(pat: &str, text: &str) -> bool {
    let (mut pi, mut ti) = (0usize, 0usize);
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut star: Option<usize> = None;
    let mut match_t = 0usize;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) { pi+=1; ti+=1; }
        else if pi < p.len() && p[pi] == '*' { star = Some(pi); pi+=1; match_t = ti; }
        else if let Some(s) = star { pi = s+1; match_t += 1; ti = match_t; }
        else { return false; }
    }
    while pi < p.len() && p[pi] == '*' { pi+=1; }
    pi == p.len()
}
fn execute_pipeline(pipeline: &crate::parser::Pipeline, cfg: &mut Config, last_status: i32) -> i32 {
    if pipeline.commands.len() == 1 {
        return execute_single(&pipeline.commands[0], cfg, last_status, None, None, false);
    }

    // multi-stage pipeline
    let mut children: Vec<std::process::Child> = Vec::new();
    let mut prev_stdout: Option<std::process::ChildStdout> = None;
    let len = pipeline.commands.len();

    for (idx, cmd) in pipeline.commands.iter().enumerate() {
        let is_last = idx == len - 1;
        let is_first = idx == 0;

        // builtins in pipelines: run in fallback for simplicity
        if builtins::is_builtin(&cmd.argv[0]) {
            // simple case: run whole pipeline via fallback shell
            let line = pipeline_to_string(pipeline);
            return compat::run_fallback(cfg, &line);
        }

        let mut argv: Vec<String> = cmd.argv.iter().map(|a| expand_word(a, 0, &cfg.fallback_shell)).collect();
        argv = glob_expand(&argv);
        if argv.is_empty() { return 1; }
        let mut command = Command::new(&argv[0]);
        command.args(&argv[1..]);

        if !is_first {
            if let Some(stdin) = prev_stdout.take() {
                command.stdin(Stdio::from(stdin));
            }
        } else if let Some(r) = &cmd.stdin {
            match open_stdin(r) { Ok(f) => { command.stdin(Stdio::from(f)); } Err(e) => { eprintln!("kiss: {e}"); return 1; } }
        }

        if !is_last {
            command.stdout(Stdio::piped());
        } else if let Some(r) = &cmd.stdout {
            match open_stdout(r) { Ok(f) => { command.stdout(Stdio::from(f)); } Err(e) => { eprintln!("kiss: {e}"); return 1; } }
        }

        if let Some(r) = &cmd.stderr {
            match open_stdout(r) { Ok(f) => { command.stderr(Stdio::from(f)); } Err(e) => { eprintln!("kiss: {e}"); return 1; } }
        }

        match command.spawn() {
            Ok(mut child) => {
                if !is_last {
                    prev_stdout = child.stdout.take();
                }
                children.push(child);
            }
            Err(e) => {
                eprintln!("kiss: couldn't run '{}': {e}", cmd.argv[0]);
                // kill previous children
                for mut c in children { let _ = c.kill(); let _ = c.wait(); }
                return 127;
            }
        }
    }

    let mut status = 0;
    for mut c in children {
        match c.wait() {
            Ok(s) => status = s.code().unwrap_or(1),
            Err(_) => status = 1,
        }
    }
    status
}

fn execute_pipeline_bg(pipeline: &crate::parser::Pipeline, cfg: &mut Config, _last_status: i32) -> i32 {
    // simple background: single command natively, pipelines via fallback
    if pipeline.commands.len() == 1 {
        let spec = &pipeline.commands[0];
        if spec.argv.is_empty() { return 0; }
        let mut argv: Vec<String> = spec.argv.iter().map(|a| expand_word(a, 0, &cfg.fallback_shell)).collect();
        argv = glob_expand(&argv);
        if argv.is_empty() { return 0; }
        if builtins::is_builtin(&argv[0]) {
            let line = pipeline_to_string(pipeline) + " &";
            return compat::run_fallback(cfg, &line);
        }
        let mut command = Command::new(&argv[0]);
        command.args(&argv[1..]);
        if let Some(r) = &spec.stdin { if let Ok(f) = open_stdin(r) { command.stdin(Stdio::from(f)); } }
        if let Some(r) = &spec.stdout { if let Ok(f) = open_stdout(r) { command.stdout(Stdio::from(f)); } }
        if let Some(r) = &spec.stderr { if let Ok(f) = open_stdout(r) { command.stderr(Stdio::from(f)); } }
        match command.spawn() {
            Ok(child) => {
                let id = next_job_id();
                let pid = child.id();
                let cmd = cmd_to_string(spec);
                println!("[{}] {}", id, pid);
                jobs().lock().unwrap().push(Job { id, pid, cmd, status: "running".into() });
                return 0;
            }
            Err(e) => { eprintln!("kiss: couldn't start bg job: {e}"); return 1; }
        }
    }
    let line = pipeline_to_string(pipeline) + " &";
    compat::run_fallback(cfg, &line)
}

fn execute_single(
    spec: &crate::parser::CommandSpec,
    cfg: &mut Config,
    last_status: i32,
    _stdin: Option<Stdio>,
    _stdout: Option<Stdio>,
    _bg: bool,
) -> i32 {
    if spec.argv.is_empty() { return 0; }
    let mut spec = spec.clone();
    spec.argv = spec.argv.iter().map(|a| expand_word(a, last_status, &cfg.fallback_shell)).collect();
    spec.argv = glob_expand(&spec.argv);

    // env assignments like FOO=bar cmd
    let mut envs: Vec<(String, String)> = Vec::new();
    let mut idx = 0;
    while idx < spec.argv.len() {
        if let Some((k, v)) = parse_env_assignment(&spec.argv[idx]) {
            // only treat as assignment if there's a command after it OR it's the only thing
            if idx + 1 < spec.argv.len() || (idx == 0 && spec.argv.len() == 1) {
                envs.push((k, v));
                idx += 1;
                continue;
            }
        }
        break;
    }
    if idx >= spec.argv.len() {
        // pure assignment(s)
        for (k, v) in envs { std::env::set_var(k, v); }
        return 0;
    }
    let argv: Vec<String> = spec.argv[idx..].to_vec();

    // builtin?
    if builtins::is_builtin(&argv[0]) {
        // redirections on builtins: handle simple case via fallback
        if spec.stdin.is_some() || spec.stdout.is_some() || spec.stderr.is_some() {
            let line = cmd_to_string(&spec);
            return compat::run_fallback(cfg, &line);
        }
        return builtins::run(&argv, cfg, last_status);
    }

    let mut command = Command::new(&argv[0]);
    command.args(&argv[1..]);
    for (k, v) in envs { command.env(k, v); }

    if let Some(r) = &spec.stdin {
        match open_stdin(r) { Ok(f) => { command.stdin(Stdio::from(f)); } Err(e) => { eprintln!("kiss: {e}"); return 1; } }
    }
    if let Some(r) = &spec.stdout {
        match open_stdout(r) { Ok(f) => { command.stdout(Stdio::from(f)); } Err(e) => { eprintln!("kiss: {e}"); return 1; } }
    }
    if let Some(r) = &spec.stderr {
        match open_stdout(r) { Ok(f) => { command.stderr(Stdio::from(f)); } Err(e) => { eprintln!("kiss: {e}"); return 1; } }
    }

    match command.status() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            if e.kind() == io::ErrorKind::NotFound {
                eprintln!("kiss: '{}' not found. Drugs are cheap these days huh?", argv[0]);
                return 127;
            }
            eprintln!("kiss: I gave '{}' my best shot, but it tripped: {e}", argv[0]);
            126
        }
    }
}

fn parse_env_assignment(s: &str) -> Option<(String, String)> {
    if s.starts_with('=') { return None; }
    let eq = s.find('=')?;
    let key = &s[..eq];
    if key.is_empty() { return None; }
    if !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { return None; }
    let val = s[eq + 1..].to_string();
    Some((key.to_string(), val))
}

fn open_stdin(r: &Redirect) -> io::Result<File> {
    File::open(&r.path)
}
fn open_stdout(r: &Redirect) -> io::Result<File> {
    let mut opts = OpenOptions::new();
    opts.create(true).write(true);
    if r.append { opts.append(true); } else { opts.truncate(true); }
    opts.open(&r.path)
}

fn pipeline_to_string(p: &crate::parser::Pipeline) -> String {
    p.commands.iter().map(cmd_to_string).collect::<Vec<_>>().join(" | ")
}

fn cmd_to_string(c: &crate::parser::CommandSpec) -> String {
    let mut s = shell_join(&c.argv);
    if let Some(r) = &c.stdin { s.push_str(&format!(" < {}", r.path)); }
    if let Some(r) = &c.stdout { s.push_str(&format!(" {} {}", if r.append { ">>" } else { ">" }, r.path)); }
    if let Some(r) = &c.stderr { s.push_str(&format!(" {} {}", if r.append { "2>>" } else { "2>" }, r.path)); }
    s
}

fn shell_join(argv: &[String]) -> String {
    argv.iter().map(|a| {
        if a.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=+@%".contains(c)) { a.clone() }
        else { format!("'{}'", a.replace('\'', "'\\''")) }
    }).collect::<Vec<_>>().join(" ")
}
