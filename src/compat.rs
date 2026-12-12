use crate::config::Config;
use std::process::Command;

pub fn run_fallback(cfg: &Config, line: &str) -> i32 {
    let shell = &cfg.fallback_shell;
    let status = Command::new(shell)
        .arg("-c")
        .arg(line)
        .status();
    match status {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            eprintln!("kiss: couldn't reach fallback shell '{shell}': {e}");
            127
        }
    }
}
