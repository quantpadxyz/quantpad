#!/usr/bin/env node
/**
 * quantpad — command line for the post-quantum launchpad.
 *
 *   quantpad keys new --out phrase.txt          a 24-word phrase; prints the master key, identity, vault
 *   quantpad register                           identity on-chain (13 transactions)
 *   quantpad grind --suffix Qday --out mint.json
 *   quantpad launch --mint mint.json --name … --symbol … [--uri …] [--dev-buy 0.5] [--open-in 600]
 *   quantpad buy --mint M --sol 0.5   ·   quantpad sell --mint M --tokens 1000|--all
 *   quantpad verify --mint M                    re-verify a coin from chain data alone
 *   quantpad shield --mint M                    Q-Vault share of a coin's supply
 *   quantpad migrate --mint M                   move a completed curve to Raydium (anyone can)
 *   quantpad send-sol --to X --sol 0.1          from your vault, signed with a PQX leaf
 *   quantpad send-token --mint M --to OWNER --amount 100
 *   quantpad rotate                             a fresh PQX tree (master key signs)
 *   quantpad config init --amm-config X | show | set [--pause|--unpause] [--trade-fee-bps N] [--virtual-sol S] [--real-token T] [--migrate-fee S]
 *   quantpad withdraw --sol 1 --to X
 *
 * Global: --cluster devnet|mainnet (default devnet) · --rpc URL · --program ID (or QUANTPAD_PROGRAM_ID)
 *         --keypair payer.json (default ~/.config/solana/id.json) · --phrase phrase.txt (or QUANTPAD_PHRASE)
 */
import { chmodSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { parseArgs } from 'node:util';
import { ComputeBudgetProgram, Connection, Keypair, PublicKey, Transaction, TransactionInstruction, clusterApiUrl, sendAndConfirmTransaction } from '@solana/web3.js';
import { decodeConfig, decodeCurve, decodeIdentity, pda, ata } from './accounts.js';
import { hex, sha256, unhex } from './bytes.js';
import { type Cluster, defaultParams, ERRORS, type Params, TOKEN } from './constants.js';
import { fee, quoteBuy, quoteSell } from './curve.js';
import { launchPlan, registerPlan, rotatePlan, type Step } from './flows.js';
import * as ix from './instructions.js';
import { Keys, newPhrase } from './keys.js';
import { hasSuffix } from './params.js';
import { shield } from './shield.js';
import { verifyCoin } from './verify.js';

const { values: o, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    cluster: { type: 'string', default: 'devnet' },
    rpc: { type: 'string' },
    program: { type: 'string' },
    keypair: { type: 'string' },
    phrase: { type: 'string' },
    out: { type: 'string' },
    mint: { type: 'string' },
    name: { type: 'string' },
    symbol: { type: 'string' },
    uri: { type: 'string', default: '' },
    'dev-buy': { type: 'string', default: '0' },
    'open-in': { type: 'string', default: '0' },
    'quantum-seed': { type: 'string' },
    'quantum-job': { type: 'string' },
    suffix: { type: 'string' },
    sol: { type: 'string' },
    tokens: { type: 'string' },
    all: { type: 'boolean', default: false },
    slippage: { type: 'string', default: '1' },
    to: { type: 'string' },
    amount: { type: 'string' },
    'amm-config': { type: 'string' },
    pause: { type: 'boolean', default: false },
    unpause: { type: 'boolean', default: false },
    'trade-fee-bps': { type: 'string' },
    'creator-fee-bps': { type: 'string' },
    'virtual-sol': { type: 'string' },
    'real-token': { type: 'string' },
    'migrate-fee': { type: 'string' },
    help: { type: 'boolean', short: 'h', default: false },
  },
});

const cluster = o.cluster as Cluster;
if (cluster !== 'devnet' && cluster !== 'mainnet') die('--cluster is devnet or mainnet');
const conn = () => new Connection(o.rpc ?? clusterApiUrl(cluster === 'mainnet' ? 'mainnet-beta' : 'devnet'), 'confirmed');
const programId = () => new PublicKey(o.program ?? process.env.QUANTPAD_PROGRAM_ID ?? die('--program or QUANTPAD_PROGRAM_ID'));
const loadKeypair = (p: string) => Keypair.fromSecretKey(Uint8Array.from(JSON.parse(readFileSync(p, 'utf8'))));
const payer = () => loadKeypair(o.keypair ?? `${homedir()}/.config/solana/id.json`);
const keys = () => Keys.fromPhrase(readFileSync(o.phrase ?? process.env.QUANTPAD_PHRASE ?? die('--phrase or QUANTPAD_PHRASE'), 'utf8'), cluster);
const sol = (s: string) => BigInt(Math.round(Number(s) * 1e9));
const fmtSol = (l: bigint) => `${(Number(l) / 1e9).toFixed(6)} SOL`;
const fmtTok = (t: bigint) => `${(Number(t) / Number(TOKEN)).toLocaleString('en-US', { maximumFractionDigits: 6 })}`;
const r16 = () => crypto.getRandomValues(new Uint8Array(16));

function die(msg: string): never {
  console.error(`quantpad: ${msg}`);
  process.exit(1);
}

async function send(label: string, instructions: TransactionInstruction[], signers: Keypair[]) {
  const tx = new Transaction().add(...instructions);
  try {
    const sig = await sendAndConfirmTransaction(conn(), tx, signers, { commitment: 'confirmed' });
    console.log(`  ✓ ${label}  ${sig}`);
  } catch (e) {
    const m = String((e as Error).message).match(/custom program error: (0x[0-9a-f]+)/);
    die(`${label}: ${m ? ERRORS[parseInt(m[1], 16)] ?? m[1] : (e as Error).message}`);
  }
}

async function run(steps: Step[], p: Keypair, extra: Partial<Record<'mint' | 'pool', Keypair>> = {}) {
  for (const s of steps) await send(s.label, s.instructions, [p, ...s.signers.map((r) => extra[r] ?? die(`missing ${r} keypair`))]);
}

async function account<T>(k: PublicKey, decode: (d: Uint8Array) => T, what: string): Promise<T> {
  const a = await conn().getAccountInfo(k);
  if (!a) die(`${what} ${k.toBase58()} not found`);
  return decode(a.data);
}

async function me() {
  const k = keys();
  const master = k.master();
  const identity = pda.identity(programId(), master.publicKey);
  const id = await account(identity, decodeIdentity, 'identity (run `quantpad register`)');
  return { k, master, identity, id, tree: k.pqx(id.generation) };
}

const commands: Record<string, () => Promise<void>> = {
  async 'keys new'() {
    const out = o.out ?? die('--out phrase.txt');
    if (existsSync(out)) die(`${out} exists`);
    const phrase = newPhrase();
    writeFileSync(out, `${phrase}\n`, { mode: 0o600 });
    chmodSync(out, 0o600);
    console.log(`wrote ${out} (24 words, mode 600). Write it down offline; it is the only way back to your keys.`);
    o.phrase = out;
    await commands['keys show']();
  },
  async 'keys show'() {
    const k = keys();
    const master = k.master();
    console.log(`master key (SLH-DSA-SHA2-128s)  ${hex(master.publicKey)}`);
    console.log(`pq_root                         ${hex(master.publicKey.subarray(16))}`);
    if (o.program || process.env.QUANTPAD_PROGRAM_ID) {
      const identity = pda.identity(programId(), master.publicKey);
      console.log(`identity                        ${identity.toBase58()}`);
      console.log(`vault                           ${pda.vault(programId(), identity).toBase58()}`);
    }
  },
  async register() {
    const p = payer();
    const k = keys();
    console.log('signing the registration with the master key and building PQX tree 0…');
    const plan = registerPlan(cluster, programId(), p.publicKey, k.master(), k.pqx(0));
    await run(plan.steps, p);
    console.log(`identity ${pda.identity(programId(), k.master().publicKey).toBase58()}`);
  },
  async rotate() {
    const p = payer();
    const { k, master, id } = await me();
    console.log(`rotating to PQX tree ${id.generation + 1}…`);
    await run(rotatePlan(cluster, programId(), p.publicKey, master, id.generation + 1, k.pqx(id.generation + 1)).steps, p);
  },
  async grind() {
    const suffix = o.suffix ?? die('--suffix');
    const out = o.out ?? die('--out mint.json');
    console.log(`grinding for …${suffix} (for speed: solana-keygen grind --ends-with ${suffix}:1)`);
    for (let i = 1; ; i++) {
      const kp = Keypair.generate();
      if (hasSuffix(kp.publicKey, suffix)) {
        writeFileSync(out, JSON.stringify(Array.from(kp.secretKey)), { mode: 0o600 });
        console.log(`${kp.publicKey.toBase58()} after ${i.toLocaleString('en-US')} tries → ${out}`);
        return;
      }
      if (i % 100_000 === 0) process.stdout.write(`  ${i.toLocaleString('en-US')}…\r`);
    }
  },
  async launch() {
    const p = payer();
    const pid = programId();
    const mint = loadKeypair(o.mint ?? die('--mint mint.json (quantpad grind)'));
    const cfg = await account(pda.config(pid), decodeConfig, 'config');
    if (!hasSuffix(mint.publicKey, cfg.params.suffix)) die(`mint must end with "${cfg.params.suffix}"`);
    const { master, identity } = await me();
    const quantumSeed = o['quantum-seed'] ? unhex(o['quantum-seed']) : o['quantum-job'] ? sha256(readFileSync(o['quantum-job'])) : crypto.getRandomValues(new Uint8Array(32));
    const openIn = BigInt(o['open-in']);
    const launch: ix.Launch = {
      name: o.name ?? die('--name'),
      symbol: o.symbol ?? die('--symbol'),
      uri: o.uri ?? '',
      devBuy: sol(o['dev-buy']),
      openTs: openIn > 0n ? BigInt(Math.floor(Date.now() / 1000)) + openIn : 0n,
      quantumSeed,
    };
    const r0 = { virtualSol: cfg.params.virtualSol, virtualToken: cfg.params.virtualToken, realSol: 0n, realToken: cfg.params.realToken };
    const q = launch.devBuy > 0n ? quoteBuy(r0, launch.devBuy) : null;
    const minDev = q ? (q.tokens * (10_000n - BigInt(Math.round(Number(o.slippage) * 100)))) / 10_000n : 0n;
    console.log(`signing the launch statement with the master key (identity ${identity.toBase58()})…`);
    const plan = launchPlan(cluster, pid, p.publicKey, master, mint.publicKey, launch, minDev);
    await run(plan.steps, p, { mint });
    console.log(`coin ${mint.publicKey.toBase58()}  curve ${pda.curve(pid, mint.publicKey).toBase58()}`);
    if (q) console.log(`dev buy: ${fmtTok(q.tokens)} tokens into your vault`);
  },
  async buy() {
    const p = payer();
    const pid = programId();
    const mint = new PublicKey(o.mint ?? die('--mint'));
    const c = await account(pda.curve(pid, mint), decodeCurve, 'curve');
    const q = quoteBuy(c, sol(o.sol ?? die('--sol'))) ?? die('nothing to buy');
    const min = (q.tokens * (10_000n - BigInt(Math.round(Number(o.slippage) * 100)))) / 10_000n;
    await send(`buy ${fmtTok(q.tokens)} for ${fmtSol(q.sol)}`, [ix.createAta(p.publicKey, p.publicKey, mint), ix.buy(pid, p.publicKey, mint, c.identity, q.sol, min)], [p]);
  },
  async sell() {
    const p = payer();
    const pid = programId();
    const mint = new PublicKey(o.mint ?? die('--mint'));
    const c = await account(pda.curve(pid, mint), decodeCurve, 'curve');
    const cfg = await account(pda.config(pid), decodeConfig, 'config');
    const bal = await conn().getTokenAccountBalance(ata(p.publicKey, mint));
    const tokens = o.all ? BigInt(bal.value.amount) : BigInt(Math.round(Number(o.tokens ?? die('--tokens or --all')) * 1e6));
    const q = quoteSell(c, tokens) ?? die('nothing to sell');
    const net = q.sol - fee(q.sol, cfg.params.tradeFeeBps) - fee(q.sol, cfg.params.creatorFeeBps);
    const min = (net * (10_000n - BigInt(Math.round(Number(o.slippage) * 100)))) / 10_000n;
    await send(`sell ${fmtTok(tokens)} for ${fmtSol(net)}`, [ix.sell(pid, p.publicKey, mint, c.identity, tokens, min)], [p]);
  },
  async migrate() {
    const p = payer();
    const pid = programId();
    const mint = new PublicKey(o.mint ?? die('--mint'));
    const cfg = await account(pda.config(pid), decodeConfig, 'config');
    const pool = Keypair.generate();
    await send(`migrate → pool ${pool.publicKey.toBase58()}`, [ComputeBudgetProgram.setComputeUnitLimit({ units: 600_000 }), ix.migrate(cluster, pid, p.publicKey, mint, pool.publicKey, cfg.params.ammConfig)], [p, pool]);
  },
  async verify() {
    const mint = new PublicKey(o.mint ?? die('--mint'));
    const report = await verifyCoin(conn(), cluster, programId(), mint, (s) => process.stdout.write(s.layer === 0 ? '  FORS ✓' : ` · layer ${s.layer} ✓`));
    console.log('');
    for (const c of report.checks) console.log(`  ${c.ok ? '✓' : '✗'} ${c.name}`);
    console.log(report.ok ? `\n${mint.toBase58()}: verified` : `\n${mint.toBase58()}: FAILED`);
    if (!report.ok) process.exit(2);
  },
  async shield() {
    const mint = new PublicKey(o.mint ?? die('--mint'));
    const s = await shield(conn(), cluster, programId(), mint);
    console.log(`Q-Vault  ${(s.share * 100).toFixed(1)}% of circulating supply under post-quantum keys`);
    console.log(`  vaulted ${fmtTok(s.vaulted)} · open ${fmtTok(s.open)} · curve ${fmtTok(s.curve)} · pool ${fmtTok(s.pool)}`);
    for (const v of s.vaults.slice(0, 10)) console.log(`  ${v.identity.toBase58()}  ${fmtTok(v.amount)}`);
  },
  async 'send-sol'() {
    const p = payer();
    const { identity, id, tree } = await me();
    const to = new PublicKey(o.to ?? die('--to'));
    await send(`send ${o.sol} SOL (leaf ${id.nextLeaf})`, [ix.sendSol(programId(), identity, { cluster, tree, leaf: id.nextLeaf, r: r16() }, to, sol(o.sol ?? die('--sol')))], [p]);
  },
  async 'send-token'() {
    const p = payer();
    const { identity, id, tree } = await me();
    const mint = new PublicKey(o.mint ?? die('--mint'));
    const owner = new PublicKey(o.to ?? die('--to (owner wallet)'));
    const amount = BigInt(Math.round(Number(o.amount ?? die('--amount')) * 1e6));
    await send(`send ${o.amount} tokens (leaf ${id.nextLeaf})`, [
      ix.createAta(p.publicKey, owner, mint),
      ix.sendToken(programId(), identity, { cluster, tree, leaf: id.nextLeaf, r: r16() }, mint, ata(owner, mint), amount),
    ], [p]);
  },
  async 'config init'() {
    const p = payer();
    const admin = pda.identity(programId(), keys().master().publicKey);
    const params = defaultParams(new PublicKey(o['amm-config'] ?? die('--amm-config (Raydium CPMM AMM config)')));
    if (o.suffix !== undefined) params.suffix = o.suffix;
    await send(`init config (admin ${admin.toBase58()})`, [ix.initConfig(programId(), p.publicKey, admin, params)], [p]);
  },
  async 'config show'() {
    const c = await account(pda.config(programId()), decodeConfig, 'config');
    console.log(JSON.stringify(c, (_, v) => (typeof v === 'bigint' ? v.toString() : v instanceof PublicKey ? v.toBase58() : v), 2));
  },
  async 'config set'() {
    const p = payer();
    const pid = programId();
    const cfg = await account(pda.config(pid), decodeConfig, 'config');
    const { identity, id, tree } = await me();
    const next: Params = { ...cfg.params };
    if (o.pause) next.paused = true;
    if (o.unpause) next.paused = false;
    if (o['trade-fee-bps']) next.tradeFeeBps = Number(o['trade-fee-bps']);
    if (o['creator-fee-bps']) next.creatorFeeBps = Number(o['creator-fee-bps']);
    if (o['amm-config']) next.ammConfig = new PublicKey(o['amm-config']);
    if (o['virtual-sol']) next.virtualSol = sol(o['virtual-sol']);
    if (o['real-token']) next.realToken = BigInt(o['real-token']) * TOKEN;
    if (o['migrate-fee']) next.migrateFee = sol(o['migrate-fee']);
    await send(`set config (leaf ${id.nextLeaf})`, [ix.setConfig(pid, identity, { cluster, tree, leaf: id.nextLeaf, r: r16() }, cfg.admin, next)], [p]);
  },
  async withdraw() {
    const p = payer();
    const { identity, id, tree } = await me();
    const to = new PublicKey(o.to ?? die('--to'));
    await send(`withdraw ${o.sol} SOL of fees (leaf ${id.nextLeaf})`, [ix.withdrawFees(programId(), identity, { cluster, tree, leaf: id.nextLeaf, r: r16() }, to, sol(o.sol ?? die('--sol')))], [p]);
  },
};

const name = positionals.slice(0, 2).join(' ') in commands ? positionals.slice(0, 2).join(' ') : positionals[0];
if (o.help || !name || !(name in commands)) {
  const doc = readFileSync(new URL(import.meta.url), 'utf8').split('*/')[0].replace('#!/usr/bin/env node\n/**', '').replace(/^ \* ?/gm, '');
  console.log(doc.trim());
  process.exit(name && !(name in commands) ? 1 : 0);
}
commands[name]().catch((e) => die((e as Error).message));
