use crate::compat;
use crate::config::{self, Config};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn is_builtin(name: &str) -> bool {
    matches!(name,
        "cd" | "exit" | "export" | "alias" | "unalias" | "pwd" | "echo" | "type" |
        "history" | "help" | "source" | "." | "true" | "false" | "settarget" | "mkcd" | "up" |
        "gcom" | "lazyg" | "clone" | "htbdir" | "whatsmyip" | "jobs"
    )
}

pub fn run(argv: &[String], cfg: &mut Config, last_status: i32) -> i32 {
    match argv[0].as_str() {
        "cd" => bi_cd(argv),
        "pwd" => { println!("{}", env::current_dir().unwrap_or_else(|_| PathBuf::from("?")).display()); 0 }
        "echo" => { println!("{}", argv[1..].join(" ")); 0 }
        "true" => 0,
        "false" => 1,
        "export" => bi_export(argv),
        "alias" => bi_alias(argv, cfg),
        "unalias" => bi_unalias(argv, cfg),
        "type" => bi_type(argv, cfg),
        "help" => bi_help(cfg),
        "history" => bi_history(),
        "source" | "." => bi_source(argv, cfg),
        "settarget" => bi_settarget(argv),
        "mkcd" => bi_mkcd(argv),
        "up" => bi_up(argv),
        "gcom" => bi_gcom(argv),
        "lazyg" => bi_lazyg(argv),
        "clone" => bi_clone(argv),
        "htbdir" => bi_htbdir(argv),
        "whatsmyip" => bi_whatsmyip(),
        "jobs" => { for j in crate::exec::list_jobs() { println!("{j}"); } 0 },
        "exit" => argv.get(1).and_then(|n| n.parse().ok()).unwrap_or(last_status),
        _ => 1,
    }
}

fn bi_cd(argv: &[String]) -> i32 {
    let target = if let Some(p) = argv.get(1) {
        if p == "-" {
            match env::var("OLDPWD") { Ok(v) => v, Err(_) => { eprintln!("kiss: no OLDPWD set yet."); return 1; } }
        } else if p == "~" {
            dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")).to_string_lossy().to_string()
        } else { p.clone() }
    } else {
        dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")).to_string_lossy().to_string()
    };
    let path = expand_tilde(&target);
    let old = env::current_dir().ok();
    if let Err(e) = env::set_current_dir(&path) {
        eprintln!("kiss: can't go to '{}': {e}", path.display());
        return 1;
    }
    if let Some(o) = old { env::set_var("OLDPWD", o); }
    env::set_var("PWD", env::current_dir().unwrap_or_default());
    0
}

fn expand_tilde(s: &str) -> PathBuf {
    if s == "~" { return dirs::home_dir().unwrap_or_else(|| PathBuf::from("~")); }
    if let Some(rest) = s.strip_prefix("~/") {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from("~")).join(rest);
    }
    PathBuf::from(s)
}

fn bi_export(argv: &[String]) -> i32 {
    if argv.len() == 1 {
        // print env
        let mut items: Vec<(String,String)> = env::vars().collect();
        items.sort();
        for (k,v) in items { println!("{}={}", k, v); }
        return 0;
    }
    for arg in &argv[1..] {
        if let Some(eq) = arg.find('=') {
            let k = &arg[..eq];
            let v = &arg[eq+1..];
            env::set_var(k, v);
        } else {
            // export NAME (no-op if already set)
            if env::var(arg).is_err() { env::set_var(arg, ""); }
        }
    }
    0
}

fn bi_alias(argv: &[String], cfg: &mut Config) -> i32 {
    if argv.len() == 1 {
        for (k,v) in &cfg.aliases { println!("alias {}='{}'", k, v.replace('\'', "'\\''")); }
        return 0;
    }
    for arg in &argv[1..] {
        if let Some(eq) = arg.find('=') {
            let k = arg[..eq].to_string();
            let mut v = arg[eq+1..].to_string();
            if (v.starts_with('"') && v.ends_with('"')) || (v.starts_with('\'') && v.ends_with('\'')) {
                v = v[1..v.len()-1].to_string();
            }
            cfg.aliases.insert(k, v);
        } else if let Some(v) = cfg.aliases.get(arg) {
            println!("alias {}='{}'", arg, v.replace('\'', "'\\''"));
        } else {
            eprintln!("kiss: no alias named '{arg}'");
            return 1;
        }
    }
    0
}

fn bi_unalias(argv: &[String], cfg: &mut Config) -> i32 {
    if argv.len() < 2 { eprintln!("kiss: unalias needs a name"); return 1; }
    for a in &argv[1..] { cfg.aliases.remove(a); }
    0
}

fn bi_type(argv: &[String], cfg: &Config) -> i32 {
    if argv.len() < 2 { eprintln!("kiss: type needs a name"); return 1; }
    let mut rc = 0;
    for name in &argv[1..] {
        if is_builtin(name) {
            println!("{name} is a kiss builtin");
        } else if let Some(v) = cfg.aliases.get(name) {
            println!("{name} is aliased to `{v}`");
        } else if let Some(p) = find_in_path(name) {
            println!("{name} is {}", p.display());
        } else {
            println!("kiss: I don't know what '{name}' is.");
            rc = 1;
        }
    }
    rc
}

fn find_in_path(cmd: &str) -> Option<PathBuf> {
    let path = env::var("PATH").ok()?;
    for p in path.split(':') {
        let c = Path::new(p).join(cmd);
        if c.is_file() { return Some(c); }
    }
    None
}

fn bi_gcom(argv: &[String]) -> i32 {
    if argv.len() < 2 { eprintln!("kiss: usage: gcom \"commit message\""); return 1; }
    let msg = argv[1..].join(" ");
    let a = Command::new("git").args(["add","-A"]).status();
    if !matches!(a, Ok(s) if s.success()) { eprintln!("kiss: git add failed."); return 1; }
    let c = Command::new("git").args(["commit","-m", &msg]).status();
    match c { Ok(s) => s.code().unwrap_or(1), Err(e) => { eprintln!("kiss: {e}"); 1 } }
}

fn bi_lazyg(argv: &[String]) -> i32 {
    if argv.len() < 2 { eprintln!("kiss: usage: lazyg \"commit message\""); return 1; }
    let msg = argv[1..].join(" ");
    let a = Command::new("git").args(["add","-A"]).status();
    if !matches!(a, Ok(s) if s.success()) { eprintln!("kiss: git add failed."); return 1; }
    let c = Command::new("git").args(["commit","-m", &msg]).status();
    if !matches!(c, Ok(s) if s.success()) { eprintln!("kiss: git commit failed."); return 1; }
    let p = Command::new("git").args(["push"]).status();
    match p { Ok(s) => s.code().unwrap_or(1), Err(e) => { eprintln!("kiss: {e}"); 1 } }
}

fn bi_clone(argv: &[String]) -> i32 {
    if argv.len() < 2 { eprintln!("kiss: usage: clone <repo>"); return 1; }
    let repo = &argv[1];
    let st = Command::new("git").args(["clone", repo]).status();
    if !matches!(st, Ok(s) if s.success()) { return 1; }
    let name = repo.rsplit('/').next().unwrap_or(repo).trim_end_matches(".git");
    let _ = env::set_current_dir(name);
    env::set_var("PWD", env::current_dir().unwrap_or_default());
    0
}

fn bi_htbdir(argv: &[String]) -> i32 {
    if argv.len() < 2 { eprintln!("kiss: usage: htbdir <name>"); return 1; }
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let p = home.join("ctfs/htb").join(&argv[1]);
    if let Err(e) = fs::create_dir_all(&p) { eprintln!("kiss: {e}"); return 1; }
    if let Err(e) = env::set_current_dir(&p) { eprintln!("kiss: {e}"); return 1; }
    env::set_var("PWD", env::current_dir().unwrap_or_default());
    println!("kiss: fresh hacking nest ready at {} ♡", p.display());
    0
}

fn bi_whatsmyip() -> i32 {
    print!("Internal IP: ");
    let out = Command::new("ip").args(["-o","-4","route","get","1.1.1.1"]).output();
    if let Ok(o) = out {
        let s = String::from_utf8_lossy(&o.stdout);
        let mut ip = "";
        let parts: Vec<&str> = s.split_whitespace().collect();
        for (i,p) in parts.iter().enumerate() { if *p == "src" { ip = parts.get(i+1).copied().unwrap_or(""); } }
        println!("{}", if ip.is_empty() { "unknown" } else { ip });
    } else { println!("unknown"); }
    print!("External IP: ");
    let out = Command::new("curl").args(["-4fsS","--max-time","5","https://ifconfig.me"]).output();
    if let Ok(o) = out { println!("{}", String::from_utf8_lossy(&o.stdout).trim()); } else { println!("unknown"); }
    0
}

fn bi_help(cfg: &Config) -> i32 {
    println!("kiss {} — a cozy, blazingly fast shell", env!("CARGO_PKG_VERSION"));
    println!();
    println!("  Cozy Ultron energy: witty, warm, and actually helpful.");
    println!();
    println!("Builtins:");
    println!("  cd  pwd  echo  export  alias  unalias  type  history  source  help  exit");
    println!("  settarget <ip>   set $TARGET (and $RHOST/$IP) for your engagement");
    println!("  mkcd <dir>       create a dir and move into it");
    println!("  up [n]           go up n directories");
    println!();
    println!("Tips:");
    println!("  - Pipes, redirects, &&, ||, ; work natively.");
    println!("  - Unknown/complex syntax falls back to {} (configurable).", cfg.fallback_shell);
    println!("  - Your aliases are preloaded (eza ls, git, docker, pacman, CTF helpers).");
    println!("  - Config: {}", config::Config::config_path().display());
    println!();
    println!("No strings attached. Except shell strings. ♡");
    0
}

fn bi_history() -> i32 {
    let path = dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("kiss").join("history");
    match fs::read_to_string(&path) {
        Ok(s) => { for (i, line) in s.lines().enumerate() { println!("{:>6}  {}", i+1, line); } 0 }
        Err(_) => { eprintln!("kiss: no history yet — we're just getting started."); 1 }
    }
}

fn bi_source(argv: &[String], cfg: &mut Config) -> i32 {
    if argv.len() < 2 { eprintln!("kiss: source needs a file"); return 1; }
    let path = expand_tilde(&argv[1]);
    let content = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => { eprintln!("kiss: couldn't read {}: {e}", path.display()); return 1; }
    };
    // Simple integration: import alias lines and export lines. For full bash/zsh scripts, fallback.
    let mut imported = 0;
    for line in content.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("alias ") {
            // alias name='value' or name="value"
            if let Some(eq) = rest.find('=') {
                let name = rest[..eq].trim().to_string();
                let mut val = rest[eq+1..].trim().to_string();
                if (val.starts_with('"') && val.ends_with('"')) || (val.starts_with('\'') && val.ends_with('\'')) {
                    val = val[1..val.len()-1].to_string();
                }
                if !name.is_empty() { cfg.aliases.insert(name, val); imported += 1; }
            }
        } else if let Some(rest) = t.strip_prefix("export ") {
            if let Some(eq) = rest.find('=') {
                let k = rest[..eq].trim();
                let mut v = rest[eq+1..].trim().to_string();
                if (v.starts_with('"') && v.ends_with('"')) || (v.starts_with('\'') && v.ends_with('\'')) {
                    v = v[1..v.len()-1].to_string();
                }
                env::set_var(k, v); imported += 1;
            }
        }
    }
    if imported == 0 {
        // probably a real script; run via fallback to honor it
        let line = format!("source {}", shell_escape(&path.to_string_lossy()));
        let code = compat::run_fallback(cfg, &line);
        return code;
    }
    println!("kiss: brought in {imported} items from {} ♡", path.display());
    0
}

fn shell_escape(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn bi_settarget(argv: &[String]) -> i32 {
    if argv.len() < 2 { eprintln!("kiss: usage: settarget <ip-or-host>"); return 1; }
    let t = &argv[1];
    env::set_var("TARGET", t);
    env::set_var("RHOST", t);
    env::set_var("IP", t);
    println!("kiss: target locked to {t}. dramatic music optional. ♡");
    0
}

fn bi_mkcd(argv: &[String]) -> i32 {
    if argv.len() < 2 { eprintln!("kiss: mkcd needs a directory name"); return 1; }
    let p = expand_tilde(&argv[1]);
    if let Err(e) = fs::create_dir_all(&p) { eprintln!("kiss: couldn't create {}: {e}", p.display()); return 1; }
    if let Err(e) = env::set_current_dir(&p) { eprintln!("kiss: created it, but couldn't enter: {e}"); return 1; }
    env::set_var("PWD", env::current_dir().unwrap_or_default());
    0
}

fn bi_up(argv: &[String]) -> i32 {
    let n: usize = argv.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut p = PathBuf::new();
    for _ in 0..n { p.push(".."); }
    if let Err(e) = env::set_current_dir(&p) { eprintln!("kiss: can't go up: {e}"); return 1; }
    env::set_var("PWD", env::current_dir().unwrap_or_default());
    0
}
