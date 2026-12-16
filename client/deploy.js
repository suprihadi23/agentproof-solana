#!/usr/bin/env node
// Resume/finish a devnet deploy from an existing BPF upgradeable-loader buffer
// account, using plain @solana/web3.js. Useful when `solana program deploy`
// dies mid-write (e.g. TPU/pubsub issues): the buffer survives on-chain and
// only needs its bytes (re)written + the DeployWithMaxDataLen instruction.
// Usage: node deploy.js <payer-keypair.json> <program-keypair.json> <buffer-address> <program.so> [maxLen]
const fs = require("fs");
const {
  Connection, Keypair, PublicKey, SystemProgram, SYSVAR_RENT_PUBKEY,
  SYSVAR_CLOCK_PUBKEY, Transaction, TransactionInstruction,
  sendAndConfirmTransaction,
} = require("@solana/web3.js");

const LOADER = new PublicKey("BPFLoaderUpgradeab1e11111111111111111111111");
const RPC = process.env.RPC_URL || "https://api.devnet.solana.com";
if (!RPC.includes("devnet")) { console.error("devnet only"); process.exit(1); }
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

const load = (p) => Keypair.fromSecretKey(Uint8Array.from(JSON.parse(fs.readFileSync(p, "utf8"))));

async function main() {
  const [payerPath, programPath, bufferAddr, soPath, maxLenArg] = process.argv.slice(2);
  const payer = load(payerPath);
  const program = load(programPath);
  const buffer = new PublicKey(bufferAddr);
  const bytes = fs.readFileSync(soPath);
  const maxLen = Number(maxLenArg || bytes.length);
  console.log("program:", program.publicKey.toBase58(), "bytes:", bytes.length, "maxLen:", maxLen);
  console.log("payer balance:", (await conn.getBalance(payer.publicKey)) / 1e9, "SOL");

  const CHUNK = 900;
  for (let offset = 0; offset < bytes.length; offset += CHUNK) {
    const chunk = bytes.subarray(offset, offset + CHUNK);
    const data = Buffer.alloc(16 + chunk.length);
    data.writeUInt32LE(1, 0); // Write
    data.writeUInt32LE(offset, 4);
    data.writeBigUInt64LE(BigInt(chunk.length), 8); // borsh vec length
    chunk.copy(data, 16);
    const ix = new TransactionInstruction({
      programId: LOADER, data,
      keys: [
        { pubkey: buffer, isSigner: false, isWritable: true },
        { pubkey: payer.publicKey, isSigner: true, isWritable: false },
      ],
    });
    await sendAndConfirm(conn, new Transaction().add(ix), [payer]);
    if (offset % (CHUNK * 20) === 0) console.log("written", offset, "/", bytes.length);
  }
  console.log("buffer fully written");

  const [programData] = PublicKey.findProgramAddressSync([program.publicKey.toBuffer()], LOADER);
  const data = Buffer.alloc(12);
  data.writeUInt32LE(2, 0); // DeployWithMaxDataLen
  data.writeBigUInt64LE(BigInt(maxLen), 4);
  const ix = new TransactionInstruction({
    programId: LOADER, data,
    keys: [
      { pubkey: payer.publicKey, isSigner: true, isWritable: true },
      { pubkey: programData, isSigner: false, isWritable: true },
      { pubkey: program.publicKey, isSigner: true, isWritable: true },
      { pubkey: buffer, isSigner: false, isWritable: true },
      { pubkey: SYSVAR_RENT_PUBKEY, isSigner: false, isWritable: false },
      { pubkey: SYSVAR_CLOCK_PUBKEY, isSigner: false, isWritable: false },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
      { pubkey: payer.publicKey, isSigner: true, isWritable: false },
    ],
  });
  const rent = await conn.getMinimumBalanceForRentExemption(36);
  const createIx = SystemProgram.createAccount({
    fromPubkey: payer.publicKey, newAccountPubkey: program.publicKey,
    lamports: rent, space: 36, programId: LOADER,
  });
  const sig = await sendAndConfirm(conn, new Transaction().add(createIx, ix), [payer, program]);
  console.log("deploy signature:", sig);
  console.log("explorer: https://explorer.solana.com/tx/" + sig + "?cluster=devnet");
  console.log("programData:", programData.toBase58());
  console.log("payer balance after:", (await conn.getBalance(payer.publicKey)) / 1e9, "SOL");
}
main().catch((e) => { console.error(e.message || e); if (e.logs) console.error(e.logs.join("\n")); process.exit(1); });
