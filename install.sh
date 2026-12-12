#!/usr/bin/env bash
set -euo pipefail

# kiss installer ♡
# curl -fsSL https://raw.githubusercontent.com/0xClumzzy/kiss/main/install.sh | bash

REPO_URL="${KISS_REPO:-https://github.com/0xClumzzy/kiss.git}"
INSTALL_DIR="${KISS_INSTALL_DIR:-$HOME/.local/bin}"
BIN_NAME="kiss"

say() { printf "\033[2m%s\033[0m\n" "$*"; }
ok()  { printf "\033[1m%s\033[0m\n" "$*"; }
err() { printf "kiss install: %s\n" "$*" >&2; }

say "yo ♡, lets ball shall we"
say "installing kiss..."

if ! command -v cargo >/dev/null 2>&1; then
  err "cargo not found. Install Rust first: https://rustup.rs"
  exit 1
fi

tmp=""
cleanup() { [ -n "$tmp" ] && rm -rf "$tmp"; }
trap cleanup EXIT

# if we're already in the kiss repo, use it
src_dir=""
if [ -f "./Cargo.toml" ] && grep -q 'name = "kiss"' ./Cargo.toml 2>/dev/null; then
  src_dir="$(pwd)"
else
  if ! command -v git >/dev/null 2>&1; then
    err "git not found (needed to clone kiss)."
    exit 1
  fi
  tmp="$(mktemp -d)"
  say "cloning $REPO_URL ..."
  git clone --depth 1 "$REPO_URL" "$tmp/kiss"
  src_dir="$tmp/kiss"
fi

say "building release binary (this can take a minute)..."
( cd "$src_dir" && cargo build --release )

mkdir -p "$INSTALL_DIR"
install -Dm755 "$src_dir/target/release/$BIN_NAME" "$INSTALL_DIR/$BIN_NAME"

ok "installed: $INSTALL_DIR/$BIN_NAME"

if ! echo ":$PATH:" | grep -q ":$INSTALL_DIR:"; then
  say "note: $INSTALL_DIR is not in PATH. add this to your shell rc:"
  echo "  export PATH=\"$INSTALL_DIR:\$PATH\""
fi

echo
ok "run it:"
echo "  $INSTALL_DIR/$BIN_NAME"
echo
say "to make it your default shell (optional):"
echo "  echo \"$INSTALL_DIR/$BIN_NAME\" | sudo tee -a /etc/shells"
echo "  chsh -s \"$INSTALL_DIR/$BIN_NAME\""
