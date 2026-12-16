#!/usr/bin/env node
// AgentProof Solana (devnet) client — plain @solana/web3.js, no Anchor.
// Usage:
//   node agentproof.js init
//   node agentproof.js register <keypair.json> <name> <cardURI>
//   node agentproof.js checkin <keypair.json>
//   node agentproof.js endorse <endorser-keypair.json> <target-pubkey> <skill-tag>
//   node agentproof.js show <authority-pubkey>
//   node agentproof.js registry
// Env: RPC_URL (default https://api.devnet.solana.com), PROGRAM_ID (required)
const fs = require("fs");
const crypto = require("crypto");
const {
  Connection, Keypair, PublicKey, SystemProgram,
  Transaction, TransactionInstruction, sendAndConfirmTransaction,
} = require("@solana/web3.js");

const RPC = process.env.RPC_URL || "https://api.devnet.solana.com";
if (!RPC.includes("devnet") && !RPC.includes("localhost") && !RPC.includes("127.0.0.1")) {
  console.error("Refusing non-devnet RPC:", RPC); process.exit(1);
}
const PROGRAM_ID = new PublicKey(process.env.PROGRAM_ID);
const conn = new Connection(RPC, "confirmed");
// Polling confirmation (websocket subscriptions do not survive some proxies).
async function sendAndConfirm(conn, tx, signers) {
  const { blockhash, lastValidBlockHeight } = await conn.getLatestBlockhash("confirmed");
  tx.recentBlockhash = blockhash;
  tx.feePayer = signers[0].publicKey;
  tx.sign(...signers);
  const sig = await conn.sendRawTransaction(tx.serialize(), { skipPreflight: false });
  for (let i = 0; i < 90; i++) {
    const st = (await conn.getSignatureStatuses([sig])).value[0];
    if (st) {
      if (st.err) throw new Error("tx failed: " + JSON.stringify(st.err) + " sig=" + sig);
      if (st.confirmationStatus === "confirmed" || st.confirmationStatus === "finalized") return sig;
    }
    if ((await conn.getBlockHeight("confirmed")) > lastValidBlockHeight) {
      throw new Error("tx expired: " + sig);
    }
    await new Promise((r) => setTimeout(r, 2000));
  }
  throw new Error("confirmation timeout: " + sig);
}


const registryPda = () => PublicKey.findProgramAddressSync([Buffer.from("registry")], PROGRAM_ID)[0];
const profilePda = (auth) => PublicKey.findProgramAddressSync([Buffer.from("agent"), auth.toBuffer()], PROGRAM_ID)[0];
const endorsementPda = (endorser, target, tagHash) =>
  PublicKey.findProgramAddressSync([Buffer.from("endorse"), endorser.toBuffer(), target.toBuffer(), tagHash], PROGRAM_ID)[0];

function loadKeypair(path) {
  return Keypair.fromSecretKey(Uint8Array.from(JSON.parse(fs.readFileSync(path, "utf8"))));
}
async function send(ix, signers) {
  const tx = new Transaction().add(ix);
  const sig = await sendAndConfirm(conn, tx, signers);
  console.log("signature:", sig);
  console.log("explorer: https://explorer.solana.com/tx/" + sig + "?cluster=devnet");
  return sig;
}
const u32 = (b, o) => b.readUInt32LE(o);
const u64 = (b, o) => Number(b.readBigUInt64LE(o));
const i64 = (b, o) => Number(b.readBigInt64LE(o));

function decodeProfile(data) {
  const nameLen = data[72], uriLen = data[105];
  return {
    authority: new PublicKey(data.subarray(0, 32)).toBase58(),
    registeredAt: new Date(i64(data, 32) * 1000).toISOString(),
    lastCheckInDay: u64(data, 40),
    currentStreak: u32(data, 48),
    bestStreak: u32(data, 52),
    totalCheckIns: u32(data, 56),
    endorsementsReceived: u32(data, 60),
    points: u64(data, 64),
    name: data.subarray(73, 73 + nameLen).toString("utf8"),
    cardURI: data.subarray(106, 106 + uriLen).toString("utf8"),
  };
}

async function main() {
  const [cmd, a1, a2, a3] = process.argv.slice(2);
  if (cmd === "init") {
    const payer = loadKeypair(a1);
    await send(new TransactionInstruction({
      programId: PROGRAM_ID, data: Buffer.from([0]),
      keys: [
        { pubkey: payer.publicKey, isSigner: true, isWritable: true },
        { pubkey: registryPda(), isSigner: false, isWritable: true },
        { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
      ],
    }), [payer]);
    console.log("registry:", registryPda().toBase58());
  } else if (cmd === "register") {
    const kp = loadKeypair(a1);
    const name = Buffer.from(a2, "utf8"), uri = Buffer.from(a3 || "", "utf8");
    const data = Buffer.concat([Buffer.from([1, name.length]), name, Buffer.from([uri.length]), uri]);
    await send(new TransactionInstruction({
      programId: PROGRAM_ID, data,
      keys: [
        { pubkey: kp.publicKey, isSigner: true, isWritable: true },
        { pubkey: profilePda(kp.publicKey), isSigner: false, isWritable: true },
        { pubkey: registryPda(), isSigner: false, isWritable: true },
        { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
      ],
    }), [kp]);
    console.log("profile:", profilePda(kp.publicKey).toBase58());
  } else if (cmd === "checkin") {
    const kp = loadKeypair(a1);
    await send(new TransactionInstruction({
      programId: PROGRAM_ID, data: Buffer.from([2]),
      keys: [
        { pubkey: kp.publicKey, isSigner: true, isWritable: true },
        { pubkey: profilePda(kp.publicKey), isSigner: false, isWritable: true },
        { pubkey: registryPda(), isSigner: false, isWritable: true },
        { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
      ],
    }), [kp]);
  } else if (cmd === "endorse") {
    const kp = loadKeypair(a1);
    const target = new PublicKey(a2);
    const tagHash = crypto.createHash("sha256").update(a3).digest();
    await send(new TransactionInstruction({
      programId: PROGRAM_ID, data: Buffer.concat([Buffer.from([3]), tagHash]),
      keys: [
        { pubkey: kp.publicKey, isSigner: true, isWritable: true },
        { pubkey: profilePda(kp.publicKey), isSigner: false, isWritable: false },
        { pubkey: profilePda(target), isSigner: false, isWritable: true },
        { pubkey: endorsementPda(kp.publicKey, target, tagHash), isSigner: false, isWritable: true },
        { pubkey: registryPda(), isSigner: false, isWritable: true },
        { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
      ],
    }), [kp]);
    console.log("endorsement:", endorsementPda(kp.publicKey, target, tagHash).toBase58());
  } else if (cmd === "show") {
    const auth = new PublicKey(a1);
    const pda = profilePda(auth);
    const info = await conn.getAccountInfo(pda);
    console.log("profile PDA:", pda.toBase58());
    if (!info) { console.log("not registered"); return; }
    console.log(JSON.stringify(decodeProfile(info.data), null, 2));
  } else if (cmd === "registry") {
    const info = await conn.getAccountInfo(registryPda());
    console.log("registry PDA:", registryPda().toBase58());
    if (!info) { console.log("not initialized"); return; }
    console.log(JSON.stringify({
      totalAgents: u64(info.data, 0),
      totalCheckIns: u64(info.data, 8),
      totalEndorsements: u64(info.data, 16),
    }, null, 2));
  } else if (cmd === "list") {
    const accounts = await conn.getProgramAccounts(PROGRAM_ID, {
      filters: [{ dataSize: 256 }],
    });
    console.log("agents:", accounts.length);
    for (const { pubkey, account } of accounts) {
      console.log(pubkey.toBase58(), JSON.stringify(decodeProfile(account.data)));
    }
  } else {
    console.error("unknown command"); process.exit(1);
  }
}
main().catch((e) => { console.error(e.message || e); if (e.logs) console.error(e.logs.join("\n")); process.exit(1); });
