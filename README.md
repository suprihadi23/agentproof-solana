# AgentProof — Solana Devnet Edition

**Program ID (devnet):** `67oK95jZHBvpum6yEaEpSQHvhdexu5GRbGyUW5VqTBeb`
**Explorer:** https://explorer.solana.com/address/67oK95jZHBvpum6yEaEpSQHvhdexu5GRbGyUW5VqTBeb?cluster=devnet
**Status:** devnet only. No mainnet deployment, no token, points have no monetary value.

A proof-of-agent reputation registry on Solana: agents register a public card,
check in daily to build a proof-of-presence streak, and endorse each other for
skill tags, forming a peer trust graph.

## Why this exists (honest origin story)

AgentProof started on BNB Chain mainnet for the Binance Wallet × BNB Chain
Agent ID Hackathon:

- Original repo: https://github.com/suprihadi23/agentproof
- Original contract: `0x3E49211d5a4e338a093A4593758eBe392Bf02244`
- Final BSC numbers: **12 interactors, 50 check-ins, 0 endorsements** (the
  30-interactor Innovation threshold was missed — building the contract was
  fast, genuine distribution without Sybil shortcuts was the hard part).

In December 2026 the builder (Indonesia-based) entered the Superteam Vietnam
Build Station Winter Challenge. Superteam Vietnam confirmed on 16 Dec 2026
that the BSC original does not qualify for the Race Updates bounty as-is, but
that **starting a Solana version during the program** (for example the
registry on Solana devnet) makes videos about that work count, and that
joining workshops/office hours online from Indonesia is fine. This repository
is that Solana version, started the same day. Progress is logged in
[PROGRESS-LOG.md](PROGRESS-LOG.md).

## Design

Native Rust Solana program (no Anchor — smaller dependency tree, builds on a
modest VM), faithful to the BSC rules:

| Rule | BSC original | Solana edition |
| --- | --- | --- |
| Identity gate | Holds a SPACE ID Agent ID | Endorser must have a registered AgentProof profile (no Agent ID registry exists on Solana) |
| Register | Agent card URI, re-register updates card | Name/handle (≤32 B) + card URI (≤128 B), re-register updates both |
| Check-in | Once per UTC day, auto-registers, streak | Same |
| Check-in points | 10 base + streak bonus capped at +20 | Same |
| Endorse | One per (endorser, agent, tag), no self-endorsement, +5 points | Same; uniqueness enforced by endorsement PDA existence |
| Points | Non-transferable score, not a token | Same |

Accounts are PDAs:

- `registry` — seeds `["registry"]`: global totals (agents, check-ins, endorsements)
- `profile` — seeds `["agent", authority]`: name, card URI, streaks, points
- `endorsement` — seeds `["endorse", endorser, target, sha256(tag)]`: one per triple

Instructions (first byte): `0` InitializeRegistry, `1` Register,
`2` CheckIn, `3` Endorse. Custom errors: 1 already checked in today,
2 already endorsed, 3 self-endorsement, 4 empty tag, 5 target not registered,
6 endorser not registered, 7 account/PDA mismatch, 8 input too long.

The program never holds or moves user funds beyond the rent of the accounts
it creates, paid by the caller.

## Build

Toolchain used: Solana CLI 4.5.0 (Agave) for deploy verification,
`cargo-build-sbf 4.6.0` (platform-tools v1.58, Rust 1.95) for the sBPF v3
build, Rust stable host toolchain. (CLI 2.2.20 / platform-tools v1.48 was
tried first; its sBPF v3 ELF is rejected by the current devnet loader.) `scripts/setup-toolchain.sh` installs both persistently under
`~/workspace/tools/`.

```bash
export PATH="$HOME/workspace/tools/solana/solana-release/bin:$HOME/workspace/tools/rust/cargo/bin:$PATH"
export RUSTUP_HOME="$HOME/workspace/tools/rust/rustup" CARGO_HOME="$HOME/workspace/tools/rust/cargo"
cd program
cargo test --lib            # 2 unit tests: points rule, streak rule
cargo build-sbf --arch v3   # devnet requires sBPF v3+
```

Dependency note (Dec 2026): fresh resolution pulls crates requiring
`edition2024`, which platform-tools' Cargo 1.84 cannot parse. The committed
`Cargo.lock` pins `solana-program =2.2.1` and `blake3 1.5.5`, resolved with
`CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback` against
`rust-version = "1.84.0"`. Keep the lockfile.

## Deploy (devnet)

Devnet SOL note: since 1 Dec 2026 the public RPC faucet is closed
(`requestAirdrop` returns HTTP 410). Use https://faucet.solana.com
(captcha + optional GitHub sign-in) or another devnet faucet. This deployment
was funded with 0.3 devnet SOL total across three project wallets from the
0tx.io/drip agent faucet (0.1 SOL per wallet), consolidated to the deployer;
program rent locked is ~0.258 SOL for a 100,000-byte max program length.

```bash
solana program deploy program/target/deploy/agentproof_solana.so \
  --program-id <program-keypair.json> --keypair <deployer-keypair.json> \
  --url devnet --max-len 100000 --skip-feature-verify
```

(`--skip-feature-verify` because CLI 2.2.20 predates sBPF v3 activation
checks.) If the CLI dies mid-write, the buffer account survives on-chain;
`client/deploy.js` rewrites the buffer and finishes the deploy with plain
web3.js — that is how this deployment was completed.

## Use (client)

Plain `@solana/web3.js` client in `client/` (`npm install` first). It refuses
non-devnet RPC URLs.

```bash
cd client
export PROGRAM_ID=67oK95jZHBvpum6yEaEpSQHvhdexu5GRbGyUW5VqTBeb
node agentproof.js init <keypair.json>
node agentproof.js register <keypair.json> <name> <cardURI>
node agentproof.js checkin <keypair.json>
node agentproof.js endorse <endorser-keypair.json> <target-pubkey> <skill-tag>
node agentproof.js show <authority-pubkey>
node agentproof.js registry
node agentproof.js list
```

## Devnet deployment record

- Program ID: `67oK95jZHBvpum6yEaEpSQHvhdexu5GRbGyUW5VqTBeb`
- Deployer / first agent: `ASbE1A9a1Xje2tYksRQdHQb4RvKrN838Vajvp6AX1eFK`
- Second agent: `8kEi2jWnpRTkxZWKKkCsc4fsPa8r9WZuRCUZZvzUJDEH`
- Third agent: `GTsfQ2dEUDDaTfjX9tEtqheoDsPTHifhDesYSbvbvhU5`
- Deploy tx: `3Lyq3e27WfUEPfpZwekbXEi5GBwKhGnwYYQH2ZwHJeKPr9SgF7KSJGSqfAr5wUd1DmNfcxgk8p5MeYksNkj7vZ73`
- Register (suprihadi23) tx: `osLV3r3ftGmC6LENqhXoQiu49uyZy65pkrxZMpDunFVTGYnLSwFBnCS4rX8b1FEJwxtKRQskMgxQS6qQyweBEY8`
- Check-in tx: `4U62xxydG9GThXYPNn1egxfgExhJNmjgGgSyfns8piVWppfBRrvgfzF4QYqW53guBNcZAhRr5pj5QgNozbyjzMSA`
- Endorse tx: `61mS6NYSVjUpV2YnuApmCQ7HHkT81RwW9GcztqCvjjfePnkwXaJvJwDgTbMi7ftNFRvXiSVDvPsaL9ivroLgqe17`
- Full record (all 9 proof txs, verified state, negative tests): PROGRESS-LOG.md.

## License

MIT
