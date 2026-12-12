use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub fallback_shell: String, // "zsh" or "bash"
    pub compat_mode: String,    // "smart" (native+fallback) or "full" (always fallback, max compat)
    pub startup_greeting: bool,
    pub greeting: String,
    pub warm_exit: bool,
    pub personality: String, // "warm" | "minimal"
    pub prompt: PromptConfig,
    pub history_size: usize,
    pub history_ignore_space: bool,
    pub aliases: BTreeMap<String, String>,
    pub env: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PromptConfig {
    pub mode: String, // "native" or "starship"
    pub two_line: bool,
    pub show_time: bool,
    pub show_user: bool,
    pub show_host_ssh_only: bool,
    pub show_git: bool,
    pub show_duration: bool,
    pub duration_threshold_ms: u128,
    pub show_status: bool,
    pub show_target: bool,   // $TARGET/$RHOST/$IP
    pub show_vpn_ip: bool,   // tun0/wg0/ip
    pub kiss_heart: bool,    // subtle ♡ accent
}

impl Default for PromptConfig {
    fn default() -> Self {
        Self {
            mode: if which("starship") { "starship".into() } else { "native".into() },
            two_line: true,
            show_time: true,
            show_user: true,
            show_host_ssh_only: true,
            show_git: true,
            show_duration: true,
            duration_threshold_ms: 2000,
            show_status: true,
            show_target: true,
            show_vpn_ip: true,
            kiss_heart: true,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        let mut aliases = BTreeMap::new();
        // navigation
        for (k, v) in [
            ("..", "cd .."),
            ("...", "cd ../.."),
            ("....", "cd ../../.."),
            ("~", "cd ~"),
            ("c", "clear"),
            ("x", "exit"),
        ] { aliases.insert(k.into(), v.into()); }

        // eza/ls (mirror user's setup)
        let has_eza = which("eza");
        if has_eza {
            aliases.insert("ls".into(), "eza --icons --group-directories-first".into());
            aliases.insert("la".into(), "eza -la --icons --group-directories-first".into());
            aliases.insert("ll".into(), "eza -l --icons --group-directories-first".into());
            aliases.insert("lt".into(), "eza --tree --level=2 --icons".into());
            aliases.insert("lta".into(), "eza -la --tree --level=2 --icons".into());
            aliases.insert("l".into(), "eza -l --icons --group-directories-first".into());
        } else {
            aliases.insert("ls".into(), "ls --color=auto -F".into());
            aliases.insert("la".into(), "ls -Alh".into());
            aliases.insert("ll".into(), "ls -lFh".into());
            aliases.insert("l".into(), "ls -lFh".into());
        }
        for (k, v) in [
            ("lx", "ls -lXBh"),
            ("lk", "ls -lSrh"),
            ("lc", "ls -ltcrh"),
            ("lu", "ls -lturh"),
            ("lr", "ls -lRh"),
            ("lm", "ls -alh | more"),
            ("lw", "ls -xAh"),
            ("labc", "ls -lap"),
            ("lf", "ls -l | grep -Ev '^d'"),
            ("ldir", "ls -l | grep -E '^d'"),
        ] { aliases.insert(k.into(), v.into()); }

        // safety
        for (k, v) in [
            ("cp", "cp -i"),
            ("mv", "mv -i"),
            ("mkdir", "mkdir -p"),
            ("rm", "rm -i"),
        ] { aliases.insert(k.into(), v.into()); }

        // search/system
        for (k, v) in [
            ("grep", "grep --color=auto"),
            ("egrep", "egrep --color=auto"),
            ("fgrep", "fgrep --color=auto"),
            ("df", "df -h"),
            ("du", "du -h"),
            ("ps", "ps auxf"),
            ("ping", "ping -c 5"),
            ("h", "history | grep "),
            ("hgrep", "history | grep "),
            ("f", "find . -type f | grep "),
            ("fd", "find . -type d | grep "),
        ] { aliases.insert(k.into(), v.into()); }

        // git
        for (k, v) in [
            ("g", "git"),
            ("gs", "git status"),
            ("ga", "git add"),
            ("gaa", "git add -A"),
            ("gc", "git commit -m"),
            ("gca", "git commit -am"),
            ("gp", "git push"),
            ("gpl", "git pull"),
            ("gl", "git log --oneline -20"),
            ("gla", "git log --oneline --all --graph -30"),
            ("gd", "git diff"),
            ("gds", "git diff --staged"),
            ("gb", "git branch"),
            ("gba", "git branch -a"),
            ("gco", "git checkout"),
            ("gcb", "git checkout -b"),
            ("gst", "git stash"),
            ("gstp", "git stash pop"),
            ("gf", "git fetch"),
            ("grh", "git reset --hard"),
            ("grs", "git reset --soft"),
            ("gm", "git merge"),
            ("grb", "git rebase"),
            ("gclean", "git clean -fd"),
        ] { aliases.insert(k.into(), v.into()); }

        // docker
        for (k, v) in [
            ("dps", "docker ps --format \"table {{.Names}}\\t{{.Status}}\\t{{.Ports}}\""),
            ("dpsa", "docker ps -a --format \"table {{.Names}}\\t{{.Status}}\\t{{.Ports}}\""),
            ("dlogs", "docker logs -f"),
            ("dexec", "docker exec -it"),
        ] { aliases.insert(k.into(), v.into()); }

        // arch/pacman
        for (k, v) in [
            ("need", "sudo pacman -Sy --noconfirm"),
            ("get", "sudo pacman -Sy --noconfirm"),
            ("update", "sudo pacman -Syu --noconfirm"),
            ("lookfor", "pacman -Ss"),
            ("fuckup", "sudo pacman -Rns --noconfirm"),
            ("pacman-clean", "sudo pacman -Sc --noconfirm"),
        ] { aliases.insert(k.into(), v.into()); }

        // network/sec lifestyle
        for (k, v) in [
            ("myip", "curl -s https://ifconfig.me && echo"),
            ("localip", "ip -o -4 route get 1.1.1.1 2>/dev/null | awk '{for(i=1;i<=NF;i++) if($i==\"src\") print $(i+1)}'"),
            ("openports", "ss -tulpen"),
            ("listening", "ss -tuln"),
            ("vpn", "bash $HOME/scripts/BASH/vpnc.sh"),
            ("rs", "bash $HOME/scripts/BASH/rustscan.sh"),
            ("gs", "bash $HOME/scripts/BASH/gobuster.sh"),
            ("ms", "bash $HOME/scripts/BASH/combo.sh"),
            ("ass", "bash $HOME/scripts/BASH/asm2.sh"),
            ("hmv", "bash $HOME/scripts/BASH/hmv.sh"),
            ("hmvc", "bash $HOME/scripts/BASH/hmvc.sh"),
        ] { aliases.insert(k.into(), v.into()); }

        // misc
        for (k, v) in [
            ("please", "sudo"),
            ("fucking", "sudo"),
            ("cls", "clear"),
            ("reload", "source ~/.zshrc && echo \"Reloaded ~/.zshrc\""),
            ("src", "source ~/.zshrc"),
            ("v", "nvim"),
            ("vim", "nvim"),
            ("vi", "nvim"),
        ] { aliases.insert(k.into(), v.into()); }

        let mut env = BTreeMap::new();
        // mirror user's pastel LS/EZA colors
        env.insert("LS_COLORS".into(), "no=00:rs=0:fi=38;5;252:di=1;38;5;146:ln=38;5;116:pi=38;5;110:so=38;5;110:do=38;5;216:bd=38;5;216:cd=38;5;216:or=38;5;174:ex=1;38;5;121:*.tar=38;5;216:*.tgz=38;5;216:*.zip=38;5;216:*.gz=38;5;216:*.bz2=38;5;216:*.xz=38;5;216:*.zst=38;5;216:*.7z=38;5;216:*.rar=38;5;216:*.deb=38;5;216:*.rpm=38;5;216:*.jar=38;5;216:*.jpg=38;5;218:*.jpeg=38;5;218:*.png=38;5;218:*.gif=38;5;218:*.bmp=38;5;218:*.svg=38;5;218:*.webp=38;5;218:*.tif=38;5;218:*.tiff=38;5;218:*.xpm=38;5;218:*.mp4=38;5;182:*.mkv=38;5;182:*.mov=38;5;182:*.avi=38;5;182:*.webm=38;5;182:*.mpg=38;5;182:*.mpeg=38;5;182:*.mp3=38;5;141:*.ogg=38;5;141:*.wav=38;5;141:*.flac=38;5;141:*.m4a=38;5;141:*.pdf=38;5;223:*.doc=38;5;223:*.docx=38;5;223:*.odt=38;5;223".into());
        env.insert("EZA_COLORS".into(), "di=1;38;5;146:ex=1;38;5;121:fi=38;5;252:ln=38;5;116:or=38;5;174:pi=38;5;110:so=38;5;110:bd=38;5;216:cd=38;5;216".into());

        Self {
            fallback_shell: "zsh".into(),
            compat_mode: "smart".into(),
            startup_greeting: true,
            greeting: "yo ♡, lets ball shall we".into(),
            warm_exit: true,
            personality: "warm".into(),
            prompt: PromptConfig::default(),
            history_size: 50000,
            history_ignore_space: true,
            aliases,
            env,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(contents) = std::fs::read_to_string(&path) {
            match toml::from_str::<Config>(&contents) {
                Ok(cfg) => return cfg,
                Err(e) => {
                    eprintln!("kiss: couldn't read config ({}): {e}", path.display());
                    eprintln!("kiss: using cozy defaults for now ♡");
                }
            }
        } else {
            // auto-create a starter config
            if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
            let starter = r#"# kiss config
fallback_shell = "zsh"
startup_greeting = true
greeting = "yo ♡, lets ball shall we"
warm_exit = true
personality = "warm"
history_size = 50000
history_ignore_space = true

[prompt]
two_line = true
show_time = true
show_user = true
show_host_ssh_only = true
show_git = true
show_duration = true
duration_threshold_ms = 2000
show_status = true
show_target = true
show_vpn_ip = true
kiss_heart = true

[aliases]
# myalias = "echo hello"
"#;
            let _ = std::fs::write(&path, starter);
        }
        Self::default()
    }

    pub fn config_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("kiss")
            .join("config.toml")
    }

    pub fn history_path(&self) -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("kiss")
            .join("history")
    }

    pub fn apply_env_defaults(&self) {
        for (k, v) in &self.env {
            if std::env::var(k).is_err() {
                std::env::set_var(k, v);
            }
        }
        // ensure EDITOR/VISUAL sane defaults like user's setup
        if std::env::var("EDITOR").is_err() {
            let editor = if which("nvim") { "nvim" } else { "vi" };
            std::env::set_var("EDITOR", editor);
            std::env::set_var("VISUAL", editor);
        }
        // load user's exports (simple KEY=VALUE lines) from common locations
        let home = dirs::home_dir().unwrap_or_default();
        for p in [
            home.join(".config/bash/exports.sh"),
            home.join(".profile"),
        ] {
            if let Ok(content) = std::fs::read_to_string(&p) {
                for line in content.lines() {
                    let t = line.trim();
                    if let Some(rest) = t.strip_prefix("export ") {
                        if let Some(eq) = rest.find('=') {
                            let k = rest[..eq].trim();
                            let mut v = rest[eq+1..].trim().to_string();
                            if (v.starts_with('"') && v.ends_with('"')) || (v.starts_with('\'') && v.ends_with('\'')) {
                                v = v[1..v.len()-1].to_string();
                            }
                            // don't override existing
                            if std::env::var(k).is_err() {
                                std::env::set_var(k, v);
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn load_user_aliases(&mut self) {
        let home = dirs::home_dir().unwrap_or_default();
        for p in [
            home.join(".config/bash/aliases.sh"),
            home.join(".bash_aliases"),
            home.join(".zsh_aliases"),
        ] {
            if let Ok(content) = std::fs::read_to_string(&p) {
                for line in content.lines() {
                    let t = line.trim();
                    if let Some(rest) = t.strip_prefix("alias ") {
                        if let Some(eq) = rest.find('=') {
                            let name = rest[..eq].trim().to_string();
                            let mut val = rest[eq+1..].trim().to_string();
                            if (val.starts_with('"') && val.ends_with('"')) || (val.starts_with('\'') && val.ends_with('\'')) {
                                val = val[1..val.len()-1].to_string();
                            }
                            if !name.is_empty() {
                                // keep user's real alias
                                self.aliases.insert(name, val);
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn should_ignore_history(&self, line: &str) -> bool {
        self.history_ignore_space && line.starts_with(' ')
    }
}

pub fn which(cmd: &str) -> bool {
    if let Ok(path) = std::env::var("PATH") {
        for p in path.split(':') {
            let candidate = std::path::Path::new(p).join(cmd);
            if candidate.is_file() {
                return true;
            }
        }
    }
    false
}
