#!/usr/bin/env bash
# Reproducible toolchain setup (persistent under ~/workspace/tools)
set -euo pipefail
SOLANA_VERSION="v4.5.0"
export RUSTUP_HOME="$HOME/workspace/tools/rust/rustup"
export CARGO_HOME="$HOME/workspace/tools/rust/cargo"
export TMPDIR="${TMPDIR:-$HOME/workspace/superteam-vietnam/agentproof-solana/.hidden/tmp}"
mkdir -p "$TMPDIR"
if [ ! -x "$CARGO_HOME/bin/cargo" ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
fi
if [ ! -x "$HOME/workspace/tools/solana-v4/solana-release/bin/solana" ]; then
  mkdir -p "$HOME/workspace/tools/solana-v4"
  curl -sSfL -o "$TMPDIR/solana-release.tar.bz2" "https://github.com/anza-xyz/agave/releases/download/${SOLANA_VERSION}/solana-release-x86_64-unknown-linux-gnu.tar.bz2"
  tar --no-same-owner -xjf "$TMPDIR/solana-release.tar.bz2" -C "$HOME/workspace/tools/solana-v4/"
  rm -f "$TMPDIR/solana-release.tar.bz2"
fi
export PATH="$HOME/workspace/tools/solana-v4/solana-release/bin:$CARGO_HOME/bin:$PATH"
if [ ! -x "$CARGO_HOME/bin/cargo-build-sbf" ]; then
  CARGO_BUILD_JOBS=2 cargo install cargo-build-sbf --version 4.6.0
fi
rustc --version; cargo --version; solana --version; cargo-build-sbf --version
