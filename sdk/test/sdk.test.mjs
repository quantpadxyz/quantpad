import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { Keypair, PublicKey, Transaction } from '@solana/web3.js';
import * as qp from '../dist/index.js';

const fixture = (n) => JSON.parse(readFileSync(new URL(`../../programs/quantpad/tests/fixtures/${n}`, import.meta.url)));
const seed = (b) => new Uint8Array(48).fill(b);

test('SLH-DSA: the SDK verifier walks the program steps and agrees with noble', () => {
  const key = qp.slhKeygen(seed(7));
  const msg = qp.sha256(qp.utf8('quantpad'));
  const sig = qp.slhSign(key, msg);
  assert.equal(sig.length, 7856);
  assert.ok(qp.slhVerify(key.publicKey, msg, sig));
  assert.ok(qp.slhVerifyNoble(key.publicKey, msg, sig));
  const bad = sig.slice();
  bad[4000] ^= 1;
  assert.equal(qp.slhVerify(key.publicKey, msg, bad), false);
  assert.equal(qp.slhVerifyNoble(key.publicKey, msg, bad), false);
  assert.equal([...qp.slhSteps(key.publicKey, msg, sig)].length, 8);
});

test('SLH-DSA: noble vectors verify step by step', () => {
  const f = fixture('slh_vectors.json');
  const pk = qp.unhex(f.pk);
  for (const c of f.cases) assert.ok(qp.slhVerify(pk, qp.unhex(c.msg), qp.unhex(c.sig)));
});

test('PQX: same trees and signatures as the earlier implementation', () => {
  const f = fixture('pqx_vectors.json');
  const tree = qp.pqxKeygen(qp.unhex(f.sk_seed), qp.unhex(f.pk_seed));
  assert.equal(qp.hex(tree.root), f.root);
  for (const c of f.cases) {
    const m = qp.unhex(c.digest); // the v1 domain; WOTS+ and XMSS are unchanged
    assert.notEqual(qp.hex(qp.pqxDigest('mainnet', qp.unhex(f.program_id), tree.pkSeed, tree.root, c.leaf, qp.unhex(c.r), c.action, [qp.unhex(c.payload)])), c.digest);
    assert.equal(qp.hex(qp.pqxSign(tree, c.leaf, m)), c.sig);
    assert.ok(qp.pqxVerify(tree.pkSeed, tree.root, c.leaf, qp.unhex(c.sig), m));
  }
});

test('keys: one phrase, one master key and one tree per generation and cluster', () => {
  const phrase = 'abandon '.repeat(23) + 'art';
  const a = qp.Keys.fromPhrase(phrase, 'devnet');
  const b = qp.Keys.fromPhrase(phrase, 'mainnet');
  assert.notEqual(qp.hex(a.master().publicKey), qp.hex(b.master().publicKey));
  assert.equal(qp.hex(a.master().publicKey), qp.hex(qp.Keys.fromPhrase(phrase, 'devnet').master().publicKey));
  assert.ok(qp.isPhrase(qp.newPhrase()));
  assert.throws(() => qp.Keys.fromPhrase('not a phrase', 'devnet'));
});

test('curve: completes near 85 SOL and prices the pool where it stopped', () => {
  const p = qp.defaultParams(PublicKey.default);
  const r0 = { virtualSol: p.virtualSol, virtualToken: p.virtualToken, realSol: 0n, realToken: p.realToken };
  const q = qp.quoteBuy(r0, 1000n * qp.LAMPORTS);
  assert.equal(q.tokens, p.realToken);
  assert.ok(q.sol > 85_000_000_000n && q.sol < 85_010_000_000n);
  const t = qp.poolTokens(q.after, q.after.realSol);
  assert.ok(t <= p.supply - p.realToken);
  const small = qp.quoteBuy(r0, qp.LAMPORTS);
  const back = qp.quoteSell(small.after, small.tokens);
  assert.ok(back.sol <= qp.LAMPORTS);
});

test('params: encode/decode round trip, base58 suffix only', () => {
  const p = qp.defaultParams(Keypair.generate().publicKey);
  const d = qp.decodeParams(qp.encodeParams(p));
  assert.deepEqual({ ...d, ammConfig: d.ammConfig.toBase58() }, { ...p, ammConfig: p.ammConfig.toBase58() });
  assert.throws(() => qp.encodeParams({ ...p, suffix: 'Q0' }));
});

test('plans: every transaction of a launch fits in 1,232 bytes', () => {
  const programId = Keypair.generate().publicKey;
  const payer = Keypair.generate();
  const master = qp.slhKeygen(seed(3));
  const launch = { name: 'A coin with a thirty-two byte nm', symbol: 'QDAYQDAYQD', uri: 'https://'.padEnd(200, 'x'), devBuy: qp.LAMPORTS, openTs: 0n, quantumSeed: new Uint8Array(32) };
  const plan = qp.launchPlan('devnet', programId, payer.publicKey, master, Keypair.generate().publicKey, launch, 0n);
  assert.equal(plan.steps.length, 1 + 8 + 3 + 1);
  for (const s of plan.steps) {
    const tx = new Transaction({ feePayer: payer.publicKey, recentBlockhash: PublicKey.default.toBase58() }).add(...s.instructions);
    const size = tx.serialize({ requireAllSignatures: false, verifySignatures: false }).length + 64 * s.signers.length;
    assert.ok(size <= 1232, `${s.label}: ${size} bytes`);
  }
});

test('verifyCoin: a coin launched in program-test checks out from its accounts alone', async () => {
  const snap = fixture('snapshot.json');
  const conn = {
    getAccountInfo: async (k) => {
      const a = snap.accounts[k.toBase58()];
      return a ? { data: Buffer.from(a.data, 'hex'), owner: new PublicKey(a.owner), lamports: 1, executable: false } : null;
    },
  };
  const steps = [];
  const report = await qp.verifyCoin(conn, 'mainnet', new PublicKey(snap.program_id), new PublicKey(snap.mint), (p) => steps.push(p.layer));
  for (const c of report.checks) assert.ok(c.ok, c.name);
  assert.deepEqual(steps, [0, 1, 2, 3, 4, 5, 6, 7]);

  const m = qp.decodeMint(Buffer.from(snap.accounts[snap.mint].data, 'hex'));
  assert.equal(m.metadata.name, 'Q-Day');
  assert.equal(m.metadata.fields.pq_scheme, 'SLH-DSA-SHA2-128s');

  // one flipped byte in the seal and the verdict turns
  const sealKey = Object.keys(snap.accounts).find((k) => snap.accounts[k].data.startsWith(Buffer.from('qp:stage').toString('hex')));
  const d = Buffer.from(snap.accounts[sealKey].data, 'hex');
  d[176 + 6000] ^= 1;
  snap.accounts[sealKey].data = d.toString('hex');
  const bad = await qp.verifyCoin(conn, 'mainnet', new PublicKey(snap.program_id), new PublicKey(snap.mint));
  assert.equal(bad.ok, false);
  assert.equal(bad.checks.find((c) => c.name.startsWith('SLH-DSA')).ok, false);
});
