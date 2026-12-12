# kiss ♡

> yo ♡, lets ball shall we

**kiss** is a cozy, blazingly fast Linux shell with a warm heart, a sharp brain, and just enough Ultron humor to keep things interesting.

It’s built in Rust, feels lightweight, and plays nice with your `zsh`/`bash` world.

## ✨ Vibes
- **Cozy personality:** warm messages, playful humor, actually helpful
- **Blazingly fast:** Rust + minimal overhead
- **Starship-ready:** inherits your full Starship prompt (`prompt_mode = "starship"`)
- **Zsh/Bash friendly:** smart native execution + fallback to `zsh`/`bash` for compatibility
- **Cyber-sec comfy:** `$TARGET/$RHOST/$IP` prompt context, VPN/tun IP indicator, quick helpers

## 🚀 One-line install
```bash
curl -fsSL https://raw.githubusercontent.com/0xClumzzy/kiss/main/install.sh | bash
```

## 🛠 Manual install
```bash
git clone https://github.com/0xClumzzy/kiss.git
cd kiss
cargo build --release
install -Dm755 ./target/release/kiss ~/.local/bin/kiss
```

Make sure `~/.local/bin` is in your `PATH`.

## 🐚 Set as default shell (optional)
```bash
echo "$HOME/.local/bin/kiss" | sudo tee -a /etc/shells
chsh -s "$HOME/.local/bin/kiss"
```

Safety tip: keep a `zsh`/`bash` terminal open until you’re sure everything feels right.

## ⚙️ Config
`~/.config/kiss/config.toml` (auto-created on first run)

```toml
fallback_shell = "zsh"   # or "bash"
compat_mode = "smart"    # "smart" or "full" (max zsh/bash compatibility)
startup_greeting = true
greeting = "yo ♡, lets ball shall we"
warm_exit = true

[prompt]
mode = "starship"        # "starship" inherits your full Starship prompt
show_target = true
show_vpn_ip = true
kiss_heart = true
```

## 🔥 Features
- Native: pipes, redirects, `&& || ;`, background jobs (`&`), `jobs`
- Expansion: `$VAR`, `$?`, `~`, `${VAR:-default}`, `$(...)`, basic glob `* ?`
- Builtins: `cd`, `export`, `alias`, `type`, `history`, `source`, `settarget`, `mkcd`, `up`, `gcom`, `lazyg`, `clone`, `htbdir`, `whatsmyip`, ...
- Auto-loads aliases from `~/.config/bash/aliases.sh`
- Syntax highlighting inspired by your eza/LS_COLORS + Starship palette

## 🧠 Zsh features?
- **smart mode:** common shell syntax works natively; complex syntax falls back to `zsh`
- **full mode:** commands delegate to `zsh` for max compatibility (best for daily use right now)

Not fully native yet: deep zsh job control (`fg/bg/Ctrl-Z`), full POSIX shell grammar, and persistent zsh-only session semantics. Roadmap: [`ROADMAP.md`](./ROADMAP.md)

## 💬 Personality (cozy Ultron humor)
- Not found: `kiss: '<cmd>' not found. Drugs are cheap these days huh?`
- Parse oops: `kiss: english please. (<details>)`

## License
MIT
