// Writes programs/quantpad/tests/fixtures/flow.json: a whole launchpad lifetime built by this SDK —
// config, register, launch, trades, vault payouts, pause, completion, Raydium migration, fee withdrawal and a
// key rotation — with every master-key signature made by @noble/post-quantum. The program-test suite replays
// it transaction by transaction (tests/launchpad.rs), so the SDK and the program can't drift apart.
import { writeFileSync } from 'node:fs';
import { Keypair, PublicKey } from '@solana/web3.js';
import * as qp from '../dist/index.js';

const cluster = 'mainnet'; // the test build is the mainnet build
const kp = (n) => Keypair.fromSeed(new Uint8Array(32).fill(n));
const programId = kp(1).publicKey;
const authority = kp(2);
const payer = kp(3);
const trader = kp(4);
const pool = kp(5);
const ammConfig = kp(6).publicKey;

// a mint that ends with the test suffix, found deterministically
const SUFFIX = 'Qd';
let mint;
for (let i = 0; ; i++) {
  mint = Keypair.fromSeed(qp.sha256(qp.utf8(`quantpad mint ${i}`)));
  if (mint.publicKey.toBase58().endsWith(SUFFIX)) break;
}

const keys = qp.Keys.fromPhrase(`${'abandon '.repeat(23)}art`, cluster);
const master = keys.master();
const tree0 = keys.pqx(0);
const identity = qp.pda.identity(programId, master.publicKey);
const vault = qp.pda.vault(programId, identity);

const params = { ...qp.defaultParams(ammConfig), suffix: SUFFIX };
const r16 = (n) => qp.sha256(qp.utf8(`r ${n}`)).slice(0, 16);
const signer = (tree, leaf) => ({ cluster, tree, leaf, r: r16(`${tree.root[0]}:${leaf}`) });

const enc = (ix) => ({
  program_id: ix.programId.toBase58(),
  accounts: ix.keys.map((k) => ({ pubkey: k.pubkey.toBase58(), is_signer: k.isSigner, is_writable: k.isWritable })),
  data: Buffer.from(ix.data).toString('hex'),
});
const steps = [];
const extraSecrets = {};
const step = (label, signers, ixs, expect = 'ok') => steps.push({ label, signers, ixs: ixs.map(enc), expect });
const plan = (p, extra = []) => p.steps.forEach((s) => step(s.label, ['payer', ...s.signers.map((x) => (x === 'mint' ? 'mint' : 'pool')), ...extra], s.instructions));

step('init config', ['authority'], [qp.initConfig(programId, authority.publicKey, identity, params)]);
plan(qp.registerPlan(cluster, programId, payer.publicKey, master, tree0));

const launch = {
  name: 'Q-Day',
  symbol: 'QDAY',
  uri: 'https://quantpad.xyz/c/qday.json',
  devBuy: qp.LAMPORTS,
  openTs: 0n,
  quantumSeed: qp.sha256(qp.utf8('ibm_torino · job d4h2q8x0 · 4096 shots')),
};
plan(qp.launchPlan(cluster, programId, payer.publicKey, master, mint.publicKey, launch, 0n));

// a tampered signature never verifies; its stage can be closed and the rent returned
{
  const key = qp.sha256(qp.utf8('tampered')).slice(0, 32);
  const msg = qp.sha256(qp.utf8('anything'));
  const sig = qp.slhSign(master, msg);
  sig[5000] ^= 1;
  const st = qp.stagePlan(programId, payer.publicKey, key, master.publicKey, msg, sig);
  st.forEach((s, i) => step(`tampered ${s.label}`, ['payer'], s.instructions, i === st.length - 1 ? 0x5100 : 'ok'));
  step('tampered stage: close', ['payer'], [qp.stageClose(programId, payer.publicKey, qp.pda.stage(programId, payer.publicKey, key))]);
}
// a verified launch whose mint lacks the suffix is refused
{
  let plain;
  for (let i = 0; ; i++) {
    plain = Keypair.fromSeed(qp.sha256(qp.utf8(`plain mint ${i}`)));
    if (!plain.publicKey.toBase58().endsWith(SUFFIX)) break;
  }
  const bad = qp.launchPlan(cluster, programId, payer.publicKey, master, plain.publicKey, launch, 0n);
  bad.steps.forEach((s, i) => step(`no-suffix ${s.label}`, ['payer', ...(s.signers.length ? ['plain'] : [])], s.instructions, i === bad.steps.length - 1 ? 0x510c : 'ok'));
  extraSecrets.plain = plain;
}

// the curve, as the program will see it
let r = { virtualSol: params.virtualSol, virtualToken: params.virtualToken, realSol: 0n, realToken: params.realToken };
const dev = qp.quoteBuy(r, launch.devBuy);
r = dev.after;
const buy1 = qp.quoteBuy(r, 2n * qp.LAMPORTS);
r = buy1.after;
const sellTokens = buy1.tokens / 2n;
const sold = qp.quoteSell(r, sellTokens);
r = sold.after;

step('trader: buy 2 SOL', ['trader'], [qp.createAta(trader.publicKey, trader.publicKey, mint.publicKey), qp.buy(programId, trader.publicKey, mint.publicKey, identity, 2n * qp.LAMPORTS, buy1.tokens)]);
step('trader: sell half', ['trader'], [qp.sell(programId, trader.publicKey, mint.publicKey, identity, sellTokens, 0n)]);
step('trader: sell with too high a floor', ['trader'], [qp.sell(programId, trader.publicKey, mint.publicKey, identity, 1_000_000n, qp.LAMPORTS)], 0x5110);

const sendSol = qp.sendSol(programId, identity, signer(tree0, 0), trader.publicKey, 4_000_000n);
step('vault: send 0.004 SOL (leaf 0)', ['payer'], [sendSol]);
step('vault: the same leaf again', ['payer'], [sendSol], 0x5101);
step('vault: send 1,000 tokens (leaf 1)', ['payer'], [qp.sendToken(programId, identity, signer(tree0, 1), mint.publicKey, qp.ata(trader.publicKey, mint.publicKey), 1000n * qp.TOKEN)]);

step('admin: pause (leaf 2)', ['payer'], [qp.setConfig(programId, identity, signer(tree0, 2), identity, { ...params, paused: true })]);
step('trader: buy while paused', ['trader'], [qp.buy(programId, trader.publicKey, mint.publicKey, identity, qp.LAMPORTS, 0n)], 0x510d);
step('trader: sell while paused', ['trader'], [qp.sell(programId, trader.publicKey, mint.publicKey, identity, 1_000_000n, 0n)]);
r = qp.quoteSell(r, 1_000_000n).after;
step('admin: unpause (leaf 3)', ['payer'], [qp.setConfig(programId, identity, signer(tree0, 3), identity, params)]);

const last = qp.quoteBuy(r, 200n * qp.LAMPORTS);
step('trader: buy the rest', ['trader'], [qp.buy(programId, trader.publicKey, mint.publicKey, identity, 200n * qp.LAMPORTS, last.tokens)]);
r = last.after;
step('trader: buy after completion', ['trader'], [qp.buy(programId, trader.publicKey, mint.publicKey, identity, qp.LAMPORTS, 0n)], 0x510f);

step('migrate to Raydium CPMM', ['trader', 'pool'], [qp.migrate(cluster, programId, trader.publicKey, mint.publicKey, pool.publicKey, ammConfig)].map((ix) => ix));
step('admin: withdraw 1 SOL of fees (leaf 4)', ['payer'], [qp.withdrawFees(programId, identity, signer(tree0, 4), authority.publicKey, qp.LAMPORTS)]);

const tree1 = keys.pqx(1);
plan(qp.rotatePlan(cluster, programId, payer.publicKey, master, 1, tree1));
step('vault: old tree after rotation', ['payer'], [qp.sendSol(programId, identity, signer(tree0, 5), trader.publicKey, 1_000_000n)], 0x5100);
step('vault: new tree, leaf 0', ['payer'], [qp.sendSol(programId, identity, signer(tree1, 0), trader.publicKey, 1_000_000n)]);

const migratedSol = r.realSol - params.migrateFee - params.migrateBounty - (150_000_000n + 60_000_000n);
const out = {
  note: 'Generated by sdk/scripts/fixtures.mjs. Replayed by programs/quantpad/tests/launchpad.rs.',
  program_id: programId.toBase58(),
  amm_config: ammConfig.toBase58(),
  create_pool_fee: '150000000',
  secrets: Object.fromEntries(Object.entries({ authority, payer, trader, mint, pool, ...extraSecrets }).map(([k, v]) => [k, Buffer.from(v.secretKey).toString('hex')])),
  identity: identity.toBase58(),
  vault: vault.toBase58(),
  mint: mint.publicKey.toBase58(),
  curve: qp.pda.curve(programId, mint.publicKey).toBase58(),
  slh_pk: qp.hex(master.publicKey),
  expect: {
    dev_tokens: dev.tokens.toString(),
    trader_tokens_after_sell: (buy1.tokens - sellTokens).toString(),
    real_sol_complete: r.realSol.toString(),
    pool_sol: migratedSol.toString(),
    pool_tokens: qp.poolTokens(r, migratedSol).toString(),
  },
  steps,
};
writeFileSync(new URL('../../programs/quantpad/tests/fixtures/flow.json', import.meta.url), JSON.stringify(out, null, 1));
console.log(`${steps.length} transactions, mint ${mint.publicKey.toBase58()}`);
