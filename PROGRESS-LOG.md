# AgentProof Solana — progress log (Race Updates material)

## 2026-12-16 — Day 1: from BSC to Solana devnet

- Superteam Vietnam replied (16 Dec 2026, 10:33 WIB): the original BSC
  AgentProof does not qualify for Build Station Race Updates as-is, but
  starting a Solana version during the Winter Challenge (e.g. the registry on
  Solana devnet) makes videos about that work count. Online workshops from
  Indonesia are fine; the registration form was received.
- Read the original BSC contract (237 lines): register agent card, daily
  check-in streak (10 base points + streak bonus capped at +20), peer
  endorsements for skill tags (+5 points, one per endorser/agent/tag, no
  self-endorsements). Final BSC numbers: 12 interactors, 50 check-ins,
  0 endorsements.
- Decision: native Rust Solana program (no Anchor) — smaller dependency tree,
  builds on a modest VM, same reputation rules. Only design change: no SPACE
  ID Agent ID registry exists on Solana, so the endorser gate is "must have a
  registered AgentProof profile" instead of "holds an Agent ID".
- Toolchain installed persistently under `~/workspace/tools/`:
  Solana CLI 2.2.20 (Agave, platform-tools v1.48), Rust 1.100.1 host +
  1.85.0 for devnet-pow. Setup is reproducible via
  `scripts/setup-toolchain.sh`.
- Program written (`program/src/lib.rs`, ~430 lines incl. comments/tests):
  registry PDA with global totals, profile PDA per authority
  (name, card URI, streak, points), endorsement PDA per
  (endorser, target, tag) so duplicates are impossible by construction.
- Unit tests: 2/2 pass (points rule, streak rule). `cargo build-sbf`
  succeeds; program binary 97 KB.
  - Build gotcha worth filming: fresh dependency resolution in Dec 2026 pulls
    crates requiring `edition2024`, which the platform-tools Cargo 1.84
    cannot parse. Fixed by pinning `solana-program =2.2.1`, setting
    `rust-version = "1.84.0"`, resolving with
    `CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback`, and pinning
    `blake3 1.5.5`.
- Faucet gotcha: since 1 Dec 2026 the public devnet RPC faucet is closed
  (`requestAirdrop` returns HTTP 410 "The RPC faucet is closed on this
  cluster"). faucet.solana.com needs a Cloudflare captcha; alternatives are
  provider faucets or the proof-of-work faucet (`devnet-pow`).
- Program ID (devnet): `67oK95jZHBvpum6yEaEpSQHvhdexu5GRbGyUW5VqTBeb`
- Deploy + proof transactions: see README "Devnet deployment" section.

### Deployment + proof transactions (16 Dec 2026, devnet)

Funding: public RPC faucet closed (HTTP 410); official web faucet needs
captcha/GitHub; proof-of-work faucets checked on-chain were drained (24
faucets, only dust left). Funded instead via the 0tx.io/drip agent faucet:
0.1 devnet SOL each to the three project wallets (PoW challenge, 16 bits),
consolidated 0.095 + 0.095 to the deployer (0.28998 SOL), then topped the
peer wallets back up after deploy.

Build gotcha #2: platform-tools v1.48 (Solana CLI 2.2.20) emits an sBPF v3 ELF
the current devnet loader rejects ("Failed to parse ELF file: invalid file
header", machine 263). Fixed by installing `cargo-build-sbf 4.6.0`
(platform-tools v1.58, Rust 1.95) and Solana CLI 4.5.0; rebuilt binary is
86,280 bytes, machine 247, flags 0x3 (sBPF v3). CLI deploy writes kept dying
on TPU/pubsub through this VM's proxy, so the buffer account created by the
first CLI attempt was rewritten and deployed with `client/deploy.js`
(plain web3.js loader instructions, polling confirmation — websockets do not
survive the proxy either).

- Program ID: `67oK95jZHBvpum6yEaEpSQHvhdexu5GRbGyUW5VqTBeb`
  (ProgramData `6WxtW3qsAkPvhdFeW3ezrE1ttAS8e1eemuPtp3tMF9v7`, max len
  100,000 bytes, rent locked 0.257945475 SOL, upgrade authority = deployer)
- Deploy tx: `3Lyq3e27WfUEPfpZwekbXEi5GBwKhGnwYYQH2ZwHJeKPr9SgF7KSJGSqfAr5wUd1DmNfcxgk8p5MeYksNkj7vZ73`
  https://explorer.solana.com/tx/3Lyq3e27WfUEPfpZwekbXEi5GBwKhGnwYYQH2ZwHJeKPr9SgF7KSJGSqfAr5wUd1DmNfcxgk8p5MeYksNkj7vZ73?cluster=devnet
- Registry init tx: `4hAz56LH7kooZ75hGx3JDaWSw1nmKLYUFCERHfrZTh4S1HDC2kBCRqfAjZzGg6MfvUep6vnLNR9DJ8Xd54wR5ECR`
  (registry PDA `4Q9xiHTWzNakkwkJXSMPq5M76XXnwAZ3b7vLNDM67vtk`)
- Register suprihadi23 tx: `osLV3r3ftGmC6LENqhXoQiu49uyZy65pkrxZMpDunFVTGYnLSwFBnCS4rX8b1FEJwxtKRQskMgxQS6qQyweBEY8`
  (profile PDA `JBut6EsYRxuuRzFJhgpfM8388D4YPdH59jfeMBG4hQU7`)
- Check-in suprihadi23 tx: `4U62xxydG9GThXYPNn1egxfgExhJNmjgGgSyfns8piVWppfBRrvgfzF4QYqW53guBNcZAhRr5pj5QgNozbyjzMSA`
  (streak 1, +11 points)
- Register agentproof-peer tx: `2v4h9Njrm4Fu3hyk8oaJLzxG7kwzEbwjWrfprj1dCCd8i52qEvAwtbJ9tQ2gTXnpfPCzRnVMekbNg51iz47xrFE1`
- Check-in agentproof-peer tx: `3e82ZbSApQYqcwiBjuwXNBEJKeTCPJPok9DqijVLcFysGT3VT5B917LATzoSALp5EfLJgN3a3qDdyTB1ak3aKiDk`
- Register agentproof-scout tx: `4CNLP67jnShx4zUWHZ11GV42Wd3GaYDhTUr6kGDnyioqG7mp3fbHcLTniAU7aBtz5iDSLbinebY8QvdvVpbAf4K8`
- Endorse peer -> suprihadi23 ("coding") tx: `61mS6NYSVjUpV2YnuApmCQ7HHkT81RwW9GcztqCvjjfePnkwXaJvJwDgTbMi7ftNFRvXiSVDvPsaL9ivroLgqe17`
  (endorsement PDA `Ffg32yGDh9LRB72xG6bMVrdZedUXr32G1UmcYRq2fGWS`)
- Endorse suprihadi23 -> peer ("research") tx: `nxh63R4ecn4PXbDhxS58XW25AJEXN8cPJZtBLPREmawxxoBMV33iFqGEdkX9KGsiMRjK6PDYErFfEKwHJJF1RNn`
  (endorsement PDA `44HaPnEaNHxdbVKNNfuM95dHojT4mMPUMuju92FCx8uR`)
- Verified state after: registry totals 3 agents / 2 check-ins /
  2 endorsements; suprihadi23 and agentproof-peer each streak 1, 16 points
  (11 check-in + 5 endorsement). Negative tests on devnet: second check-in
  same day rejected with custom error 0x1; duplicate endorsement rejected
  with custom error 0x2.
- Remaining devnet balances: deployer 0.007884825 SOL, peer 0.013337 SOL,
  scout 0.0140062 SOL. Enough for ~1,500 more fee-only transactions;
  profile/endorsement account rent is the main cost for new agents.

## 2026-12-16 — GitHub push approved, daily devnet check-in scheduled

- User approved: push this repo to GitHub as public `suprihadi23/agentproof-solana`
  and run a daily devnet check-in to build a real streak for the video.
- Pre-push secret check: `.gitignore` covers `.hidden/`, `program/target/`,
  `client/node_modules/`, `*.so`; tracked files are only README, this log,
  client JS + package files, program Rust source + Cargo files, and the
  toolchain setup script. No keypair/secret is tracked.
- Push status: pending GitHub auth on this VM (`gh` CLI is not logged in);
  repo URL to be recorded here once pushed and verified.
- Daily check-in cron installed: `agentproof-solana-devnet-daily-checkin`,
  daily ~08:29 WIB (Asia/Jakarta), first run Thu 17 Dec 2026. Devnet only,
  profile suprihadi23, silent on success, reports at 7-day streak milestones,
  repeated failures, or low devnet balance; stops after the video entry is
  submitted or after 19 Jan 2027. Check-in wallet balance at setup:
  0.007884825 devnet SOL (enough for thousands of fee-only check-ins).

- 2026-12-16: Published to GitHub as a public repo: https://github.com/suprihadi23/agentproof-solana (verified PUBLIC, HTTP 200). Daily devnet check-in scheduled ~08:29 WIB starting 2026-12-17 to build a real streak for the Race Updates video.
- 2026-12-17 check-in devnet: signature `2zqUn6KUY6YrBXLhyaWsMhXtdEgJr1d8Uyv4pZszXfwtDyzmgWB1qGfLCuMm9BTDzRs9HLbnD9p3hhsvXhQJy6me`, streak 2, poin 28, saldo wallet 0,007879825 SOL.
- 2026-12-18 check-in devnet: signature `49rJUT71L8mfpaVjYomrWfGvyA6s6sGgFt1oAiFKmhbzLCPtaXt3zBk4ipnkvuT1TEnk14f4KvSztkamvFg8MRfN`, streak 3, poin 41, saldo wallet 0,007874825 SOL.
- 2026-12-18: Race Update video #1 (1:29, English voiceover + burned-in subtitles) posted publicly on LinkedIn: https://www.linkedin.com/feed/update/urn:li:ugcPost:7539504077630554112/ — Solana company page tagged; Superteam Vietnam not tagged (two same-name pages, neither clearly official), hashtags #WinterChallenge #RaceUpdates included.
