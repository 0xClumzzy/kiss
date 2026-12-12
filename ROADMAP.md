# kiss roadmap (toward full POSIX/bash/zsh)

## Goal
A cozy, fast shell with full practical bash/zsh compatibility, and progressively deeper native POSIX semantics.

## Current (v0.2)
- [x] Interactive REPL (reedline), history, hints, tab completion
- [x] Cozy prompt (starship-like, monochrome/noctalia) + target/VPN context
- [x] Syntax highlighting (eza/starship-inspired palette)
- [x] Native execution: pipelines, redirects, `&& || ;`, background (`&`) basic
- [x] Word expansion: `$VAR`, `$?`, `~`, `${VAR:-default}`, basic glob `*` `?`
- [x] Builtins: cd/export/alias/unalias/type/history/source/help/exit/jobs + CTF helpers
- [x] Alias auto-load from `~/.config/bash/aliases.sh`
- [x] zsh/bash fallback for complex syntax
- [x] `compat_mode = "full"` for max zsh/bash compatibility (delegates execution)

## Next (v0.3) - POSIX core
- [ ] Proper lexer (quotes/heredocs/subshell tokens) + AST
- [ ] Command substitution `$(...)` and backticks natively
- [ ] Full parameter expansion (`${VAR#}`, `${VAR%}`, `${VAR:=}`, etc.)
- [ ] Globbing: `**`, brace expansion `{a,b}`
- [ ] Tests for parser/expansion

## Next (v0.4) - Job control
- [ ] Real job table (running/stopped/done), `jobs/fg/bg/wait/disown`
- [ ] Ctrl-Z (SIGTSTP), terminal process group control
- [ ] Exit status propagation for pipelines (`pipefail` option)

## Next (v0.5) - Shell language
- [ ] `if/elif/else/fi`, `for/while/until`, `case/esac`
- [ ] Functions, `return`, local vars
- [ ] Subshells `( ... )` and grouping `{ ...; }`
- [ ] `[[ ... ]]` / `test` / arithmetic

## Compatibility strategy
- Native path: fast and cozy for common interactive use.
- Fallback path: `zsh`/`bash` for full compatibility.
- Goal: shrink fallback surface over time with tests.
