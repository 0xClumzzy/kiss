mod builtins;
mod compat;
mod config;
mod exec;
mod highlight;
mod parser;
mod prompt;

use config::Config;
use std::io;

fn main() -> io::Result<()> {
    let mut cfg = Config::load();
    cfg.apply_env_defaults();
    cfg.load_user_aliases();

    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        match args[1].as_str() {
            "-h" | "--help" => {
                println!("kiss {} — a cozy, blazingly fast shell", env!("CARGO_PKG_VERSION"));
                println!();
                println!("usage: kiss [-c command] [script]");
                println!("  -c <cmd>   run a command string");
                println!("  -h         show help");
                println!("  -v         show version");
                return Ok(());
            }
            "-v" | "--version" => {
                println!("kiss {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "-c" => {
                let cmd = args.get(2).cloned().unwrap_or_default();
                let mut last = 0;
                let result = exec::execute_line(&cmd, &mut cfg, last);
                match result {
                    exec::ExecResult::Exit(code) | exec::ExecResult::Continue(code) => std::process::exit(code),
                }
            }
            _ => {
                // run script file
                let path = &args[1];
                let content = std::fs::read_to_string(path)?;
                let mut last = 0;
                for line in content.lines() {
                    let line = line.trim();
                    if line.is_empty() || line.starts_with('#') { continue; }
                    match exec::execute_line(line, &mut cfg, last) {
                        exec::ExecResult::Exit(code) => std::process::exit(code),
                        exec::ExecResult::Continue(code) => last = code,
                    }
                }
                std::process::exit(last);
            }
        }
    }

    let is_tty = std::io::IsTerminal::is_terminal(&std::io::stdin());
    if cfg.startup_greeting && is_tty {
        eprintln!("\x1b[2m{}\x1b[0m", cfg.greeting);
    }

    let code = repl::run(&mut cfg)?;
    std::process::exit(code);
}

mod repl {
    use crate::config::Config;
    use crate::exec::{self, ExecResult};
    use crate::highlight::KissHighlighter;
    use crate::prompt::KissPrompt;
    use reedline::{
        default_emacs_keybindings, ColumnarMenu, Completer, DefaultHinter, Emacs, FileBackedHistory,
        KeyCode, KeyModifiers, MenuBuilder, Reedline, ReedlineEvent, ReedlineMenu, Signal,
        Span, Suggestion,
    };
    use std::io;

    struct KissCompleter {
        builtins: Vec<String>,
        aliases: Vec<String>,
    }

    impl KissCompleter {
        fn new(cfg: &Config) -> Self {
            let builtins = vec![
                "cd","pwd","echo","export","alias","unalias","type","history","source","help","exit",
                "settarget","mkcd","up","gcom","lazyg","clone","htbdir","whatsmyip","true","false",
            ].into_iter().map(String::from).collect();
            let mut aliases: Vec<String> = cfg.aliases.keys().cloned().collect();
            aliases.sort();
            Self { builtins, aliases }
        }

        fn command_candidates(&self) -> Vec<String> {
            let mut out = Vec::new();
            out.extend(self.builtins.clone());
            out.extend(self.aliases.clone());
            if let Ok(path) = std::env::var("PATH") {
                for p in path.split(':') {
                    if let Ok(entries) = std::fs::read_dir(p) {
                        for e in entries.flatten() {
                            if let Ok(name) = e.file_name().into_string() {
                                out.push(name);
                            }
                        }
                    }
                }
            }
            out.sort();
            out.dedup();
            out
        }

        fn file_candidates(&self, prefix: &str) -> Vec<String> {
            let (dir, frag) = if let Some(idx) = prefix.rfind('/') {
                let d = &prefix[..=idx];
                let f = &prefix[idx+1..];
                (d.to_string(), f.to_string())
            } else {
                ("./".to_string(), prefix.to_string())
            };
            let dir_path = if dir.starts_with('~') {
                if let Some(home) = dirs::home_dir() {
                    home.join(dir.trim_start_matches("~/").trim_start_matches('~')).to_string_lossy().to_string()
                } else { dir.clone() }
            } else { dir.clone() };
            let mut out = Vec::new();
            if let Ok(entries) = std::fs::read_dir(&dir_path) {
                for e in entries.flatten() {
                    if let Ok(name) = e.file_name().into_string() {
                        if name.starts_with(&frag) {
                            let mut full = if dir == "./" && !prefix.contains('/') { name.clone() } else { format!("{}{}", dir, name) };
                            if e.path().is_dir() { full.push('/'); }
                            out.push(full);
                        }
                    }
                }
            }
            out.sort();
            out
        }
    }

    impl Completer for KissCompleter {
        fn complete(&mut self, line: &str, pos: usize) -> Vec<Suggestion> {
            let before = &line[..pos];
            let is_first = !before.trim().contains(' ');
            let word_start = before.rfind(|c: char| c.is_whitespace()).map(|i| i+1).unwrap_or(0);
            let prefix = &before[word_start..];
            let span = Span { start: word_start, end: pos };
            let candidates = if is_first {
                let mut c = self.command_candidates();
                c.retain(|x| x.starts_with(prefix));
                c
            } else {
                self.file_candidates(prefix)
            };
            candidates.into_iter().take(100).map(|value| Suggestion {
                value,
                description: None,
                style: None,
                extra: None,
                span,
                append_whitespace: true,
            }).collect()
        }
    }

    pub fn run(cfg: &mut Config) -> io::Result<i32> {
        use std::io::IsTerminal;
        if !std::io::stdin().is_terminal() {
            return run_noninteractive(cfg);
        }
        let history_path = cfg.history_path();
        if let Some(parent) = history_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let history = Box::new(
            FileBackedHistory::with_file(cfg.history_size, history_path.clone())
                .unwrap_or_else(|_| FileBackedHistory::default()),
        );

        let completion_menu = Box::new(
            ColumnarMenu::default()
                .with_name("completion_menu")
                .with_columns(2)
                .with_column_width(None)
                .with_column_padding(2),
        );

        let mut keybindings = default_emacs_keybindings();
        keybindings.add_binding(
            KeyModifiers::NONE,
            KeyCode::Tab,
            ReedlineEvent::UntilFound(vec![
                ReedlineEvent::Menu("completion_menu".to_string()),
                ReedlineEvent::MenuNext,
            ]),
        );

        let edit_mode = Box::new(Emacs::new(keybindings));
        let completer = Box::new(KissCompleter::new(cfg));
        let mut line_editor = Reedline::create()
            .with_history(history)
            .with_completer(completer)
            .with_menu(ReedlineMenu::EngineCompleter(completion_menu))
            .with_edit_mode(edit_mode)
            .with_hinter(Box::new(
                DefaultHinter::default().with_style(nu_ansi_term::Style::new().fg(nu_ansi_term::Color::DarkGray)),
            ))
            .with_highlighter(Box::new(KissHighlighter::new()));

        let mut last_status: i32 = 0;
        let mut last_duration_ms: u128 = 0;

        loop {
            let prompt = KissPrompt::new(cfg, last_status, last_duration_ms);
            let sig = line_editor.read_line(&prompt);
            match sig {
                Ok(Signal::Success(buffer)) => {
                    let line = buffer.trim().to_string();
                    if line.is_empty() {
                        continue;
                    }
                    let start = std::time::Instant::now();
                    let result = exec::execute_line(&line, cfg, last_status);
                    last_duration_ms = start.elapsed().as_millis();

                    match result {
                        ExecResult::Exit(code) => return Ok(code),
                        ExecResult::Continue(code) => {
                            last_status = code;
                        }
                    }
                }
                Ok(Signal::CtrlD) => {
                    if cfg.warm_exit {
                        eprintln!("\x1b[2mkiss: logging off. be kind to your terminal ♡\x1b[0m");
                    }
                    return Ok(last_status);
                }
                Ok(Signal::CtrlC) => {
                    continue;
                }
                Err(err) => {
                    eprintln!("kiss: input error: {err}");
                    return Ok(1);
                }
            }
        }
    }

    fn run_noninteractive(cfg: &mut Config) -> io::Result<i32> {
        use std::io::BufRead;
        let stdin = std::io::stdin();
        let mut last_status = 0;
        for line in stdin.lock().lines() {
            let line = line?;
            let line = line.trim().to_string();
            if line.is_empty() || line.starts_with('#') { continue; }
            let result = crate::exec::execute_line(&line, cfg, last_status);
            match result {
                crate::exec::ExecResult::Exit(code) => return Ok(code),
                crate::exec::ExecResult::Continue(code) => last_status = code,
            }
        }
        Ok(last_status)
    }
}
