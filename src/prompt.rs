use crate::config::Config;
use reedline::{Prompt, PromptEditMode, PromptHistorySearch, PromptHistorySearchStatus};
use std::borrow::Cow;
use std::env;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct KissPrompt {
    left: String,
    right: String,
}

impl KissPrompt {
    pub fn new(cfg: &Config, last_status: i32, last_duration_ms: u128) -> Self {
        if cfg.prompt.mode == "starship" {
            if let Some(p) = Self::from_starship(last_status, last_duration_ms) {
                return p;
            }
        }
        Self::native(cfg, last_status, last_duration_ms)
    }

    fn from_starship(last_status: i32, last_duration_ms: u128) -> Option<Self> {
        let mut left_cmd = Command::new("starship");
        left_cmd.arg("prompt")
            .arg("--status").arg(last_status.to_string())
            .arg("--cmd-duration").arg(last_duration_ms.to_string());
        // jobs count best-effort 0
        left_cmd.arg("--jobs").arg("0");
        let left = left_cmd.output().ok()?;
        if !left.status.success() { return None; }
        let left_s = String::from_utf8_lossy(&left.stdout).to_string();

        let mut right_cmd = Command::new("starship");
        right_cmd.arg("prompt").arg("--right")
            .arg("--status").arg(last_status.to_string())
            .arg("--cmd-duration").arg(last_duration_ms.to_string())
            .arg("--jobs").arg("0");
        let right = right_cmd.output().ok();
        let right_s = right
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .unwrap_or_default();
        Some(Self { left: left_s, right: right_s })
    }

    fn native(cfg: &Config, last_status: i32, last_duration_ms: u128) -> Self {
        let dim = "\x1b[38;2;128;128;128m";
        let bright = "\x1b[1;38;2;240;240;240m";
        let mid = "\x1b[38;2;192;192;192m";
        let accent = "\x1b[1;38;2;255;255;255m";
        let reset = "\x1b[0m";

        let mut parts: Vec<String> = Vec::new();

        // user
        if cfg.prompt.show_user {
            let user = env::var("USER").unwrap_or_else(|_| "user".into());
            let is_root = user == "root";
            let style = if is_root { accent } else { bright };
            let icon = "󰣇";
            parts.push(format!("{dim}{reset}{style} {icon} {user}{reset}{dim}▸{reset}"));
        }

        // hostname on ssh
        if cfg.prompt.show_host_ssh_only && (env::var("SSH_CONNECTION").is_ok() || env::var("SSH_TTY").is_ok()) {
            let host = hostname();
            parts.push(format!("{dim}{reset}{mid} @ {host}{reset}{dim}▸{reset}"));
        }

        // directory
        let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("?"));
        let shown = shorten_path(&cwd);
        parts.push(format!("{dim}{reset}{bright} 󰉋 {shown}{reset}{dim}▸{reset}"));

        // git
        if cfg.prompt.show_git {
            if let Some(gi) = git_info() {
                parts.push(format!("{dim}{reset}{mid} 󰁹 {}{reset}{dim}▸{reset}", gi.branch));
                if !gi.status.is_empty() {
                    parts.push(format!("{dim}{reset}{accent} {}{reset}{dim}▸{reset}", gi.status));
                }
            }
        }

        // target/RHOST/IP (cybersec)
        if cfg.prompt.show_target {
            let target = env::var("TARGET")
                .or_else(|_| env::var("RHOST"))
                .or_else(|_| env::var("IP"))
                .unwrap_or_default();
            if !target.is_empty() {
                parts.push(format!("{dim}{reset}{accent} 󰓾 {target}{reset}{dim}▸{reset}"));
            }
        }

        // vpn ip (tun0/wg0)
        if cfg.prompt.show_vpn_ip {
            if let Some(ip) = vpn_ip() {
                parts.push(format!("{dim}{reset}{mid} 󰖂 {ip}{reset}{dim}▸{reset}"));
            }
        }

        // duration
        if cfg.prompt.show_duration && last_duration_ms >= cfg.prompt.duration_threshold_ms {
            parts.push(format!("{dim}{reset}{dim} ⏱ {}ms{reset}{dim}▸{reset}", human_ms(last_duration_ms)));
        }

        // status
        if cfg.prompt.show_status && last_status != 0 {
            parts.push(format!("{dim}{reset}{accent} ✗ {last_status}{reset}{dim}▸{reset}"));
        }

        let heart = if cfg.prompt.kiss_heart { "♡" } else { "✦" };
        let line1 = format!("{dim}╭{reset}{accent}{heart}{reset}{dim}─{reset} {}", parts.join(" "));

        let char_symbol = if last_status == 0 {
            format!("{bright}0x❯{reset}")
        } else {
            format!("{accent}0x✗{reset}")
        };
        let line2 = format!("{dim}╰{reset}{accent}✧{reset}{dim}─{reset} {char_symbol} ");

        let left = if cfg.prompt.two_line {
            format!("{line1}\n{line2}")
        } else {
            format!("{bright}kiss{reset} {mid}{shown}{reset} {char_symbol} ")
        };

        let right = if cfg.prompt.show_time {
            let t = now_hm();
            format!("{dim}󱎫 {t}{reset}")
        } else {
            String::new()
        };

        Self { left, right }
    }
}

impl Prompt for KissPrompt {
    fn render_prompt_left(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.left)
    }

    fn render_prompt_right(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.right)
    }

    fn render_prompt_indicator(&self, _edit_mode: PromptEditMode) -> Cow<'_, str> {
        Cow::Borrowed("")
    }

    fn render_prompt_multiline_indicator(&self) -> Cow<'_, str> {
        Cow::Borrowed("... ")
    }

    fn render_prompt_history_search_indicator(
        &self,
        history_search: PromptHistorySearch,
    ) -> Cow<'_, str> {
        let prefix = match history_search.status {
            PromptHistorySearchStatus::Passing => "",
            PromptHistorySearchStatus::Failing => "failing ",
        };
        Cow::Owned(format!("({}search: {}) ", prefix, history_search.term))
    }
}

fn shorten_path(path: &PathBuf) -> String {
    let home = dirs::home_dir();
    let p = if let Some(h) = home {
        if let Ok(stripped) = path.strip_prefix(&h) {
            PathBuf::from("~").join(stripped)
        } else {
            path.clone()
        }
    } else {
        path.clone()
    };
    let comps: Vec<String> = p
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .collect();
    if comps.len() <= 4 {
        return p.to_string_lossy().to_string();
    }
    let tail: Vec<String> = comps.iter().rev().take(3).cloned().collect::<Vec<_>>().into_iter().rev().collect();
    format!("…/{}", tail.join("/"))
}

struct GitInfo { branch: String, status: String }

fn git_info() -> Option<GitInfo> {
    let inside = Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .ok()?;
    if !inside.status.success() { return None; }
    let branch = Command::new("git")
        .args(["symbolic-ref", "--short", "HEAD"])
        .output()
        .ok()
        .and_then(|o| if o.status.success() { Some(String::from_utf8_lossy(&o.stdout).trim().to_string()) } else { None })
        .unwrap_or_else(|| "detached".into());

    let out = Command::new("git")
        .args(["status", "--porcelain", "--untracked-files=normal"])
        .output()
        .ok();
    let mut status = String::new();
    if let Some(o) = out {
        let s = String::from_utf8_lossy(&o.stdout);
        let mut staged=false; let mut modified=false; let mut untracked=false; let mut deleted=false; let mut renamed=false;
        for line in s.lines() {
            let b = line.as_bytes();
            if b.len() < 2 { continue; }
            let x = b[0] as char; let y = b[1] as char;
            if x == '?' { untracked=true; continue; }
            if x == 'A' || x == 'M' || x == 'R' || x == 'D' { staged=true; }
            if y == 'M' { modified=true; }
            if y == 'D' { deleted=true; }
            if x == 'R' { renamed=true; }
        }
        if staged { status.push('+'); }
        if modified { status.push('✎'); }
        if deleted { status.push('−'); }
        if renamed { status.push('→'); }
        if untracked { status.push('?'); }
    }
    Some(GitInfo { branch, status })
}

fn hostname() -> String {
    std::fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "host".into())
}

fn vpn_ip() -> Option<String> {
    // check common tun/wg interfaces
    for iface in ["tun0", "tun1", "wg0", "wg1", "tap0"] {
        let out = Command::new("ip")
            .args(["-o", "-4", "addr", "show", "dev", iface])
            .output()
            .ok()?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout);
            // ... inet 10.10.14.5/23 ...
            for part in s.split_whitespace() {
                if part.contains('.') && part.contains('/') {
                    return Some(part.split('/').next().unwrap_or(part).to_string());
                }
            }
        }
    }
    None
}

fn now_hm() -> String {
    // simple local time via `date` to avoid extra chrono dep
    let out = Command::new("date").arg("+%H:%M").output();
    if let Ok(o) = out {
        if o.status.success() {
            return String::from_utf8_lossy(&o.stdout).trim().to_string();
        }
    }
    "".into()
}

fn human_ms(ms: u128) -> String {
    if ms < 1000 { format!("{}ms", ms) }
    else if ms < 60_000 { format!("{:.1}s", ms as f64 / 1000.0) }
    else { format!("{}m{}s", ms/60000, (ms%60000)/1000) }
}
