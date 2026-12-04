/**
 * FIPS 205 (SLH-DSA) building blocks at n = 16 with SHA2 — the same algorithms the program runs on-chain
 * (programs/quantpad/src/hash.rs, slh.rs), written out so a browser can watch a verification happen step by
 * step, and so PQX can reuse them.
 *
 *   F, H, T_l, PRF = Trunc16(SHA-256(PK.seed ‖ toByte(0, 48) ‖ ADRSc ‖ M))
 */
import { be32, concat, equal, sha256 } from './bytes.js';

export const N = 16;
export const WOTS_HASH = 0;
export const WOTS_PK = 1;
export const TREE = 2;
export const FORS_TREE = 3;
export const FORS_ROOTS = 4;
export const WOTS_PRF = 5;
export const WOTS_LEN = 35;

/** ADRSc, 22 bytes: layer ‖ tree[8] ‖ type ‖ word1 ‖ word2 ‖ word3 */
export class Adrs {
  b = new Uint8Array(22);
  copy(): Adrs {
    const a = new Adrs();
    a.b.set(this.b);
    return a;
  }
  layer(l: number): this {
    this.b[0] = l;
    return this;
  }
  tree(t: bigint): this {
    new DataView(this.b.buffer).setBigUint64(1, t, false);
    return this;
  }
  /** setTypeAndClear */
  type(t: number): this {
    this.b[9] = t;
    this.b.fill(0, 10);
    return this;
  }
  private put(at: number, v: number): this {
    this.b.set(be32(v), at);
    return this;
  }
  keyPair(v: number): this {
    return this.put(10, v);
  }
  getKeyPair(): number {
    return new DataView(this.b.buffer).getUint32(10, false);
  }
  chain(v: number): this {
    return this.put(14, v);
  }
  hash(v: number): this {
    return this.put(18, v);
  }
  treeHeight(v: number): this {
    return this.put(14, v);
  }
  treeIndex(v: number): this {
    return this.put(18, v);
  }
  getTreeIndex(): number {
    return new DataView(this.b.buffer).getUint32(18, false);
  }
}

export const seedBlock = (pkSeed: Uint8Array): Uint8Array => {
  const b = new Uint8Array(64);
  b.set(pkSeed);
  return b;
};

/** F / PRF / T_l */
export const F = (block: Uint8Array, a: Adrs, ...m: Uint8Array[]): Uint8Array => sha256(block, a.b, ...m).slice(0, N);

export function wotsDigits(m: Uint8Array): number[] {
  const d: number[] = [];
  let csum = 0;
  for (let i = 0; i < 32; i++) {
    const v = i % 2 === 0 ? m[i >> 1] >> 4 : m[i >> 1] & 15;
    d.push(v);
    csum += 15 - v;
  }
  csum <<= 4;
  d.push((csum >> 12) & 15, (csum >> 8) & 15, (csum >> 4) & 15);
  return d;
}

function chain(block: Uint8Array, x: Uint8Array, from: number, steps: number, a: Adrs): Uint8Array {
  let t = x;
  for (let j = from; j < from + steps; j++) t = F(block, a.hash(j), t);
  return t;
}

/** wots_pkFromSig (Alg. 8); `a` carries layer, tree and key pair */
export function wotsPkFromSig(block: Uint8Array, a: Adrs, sig: Uint8Array, m: Uint8Array): Uint8Array {
  const d = wotsDigits(m);
  const kp = a.getKeyPair();
  a.type(WOTS_HASH).keyPair(kp);
  const ends: Uint8Array[] = [];
  for (let i = 0; i < WOTS_LEN; i++) {
    a.chain(i);
    ends.push(chain(block, sig.subarray(i * N, (i + 1) * N), d[i], 15 - d[i], a));
  }
  return F(block, a.copy().type(WOTS_PK).keyPair(kp), ...ends);
}

/** xmss_pkFromSig (Alg. 11) */
export function xmssPkFromSig(block: Uint8Array, idx: number, sig: Uint8Array, height: number, m: Uint8Array, a: Adrs): Uint8Array {
  a.type(WOTS_HASH).keyPair(idx);
  let node = wotsPkFromSig(block, a, sig.subarray(0, WOTS_LEN * N), m);
  a.type(TREE).treeIndex(idx);
  for (let k = 0; k < height; k++) {
    const auth = sig.subarray((WOTS_LEN + k) * N, (WOTS_LEN + k + 1) * N);
    a.treeHeight(k + 1).treeIndex(a.getTreeIndex() >>> 1);
    node = ((idx >>> k) & 1) === 0 ? F(block, a, node, auth) : F(block, a, auth, node);
  }
  return node;
}

/** One WOTS+ key pair's secret chains and public key (wots_pkGen, Alg. 6), for signers. */
export function wotsSecret(block: Uint8Array, skSeed: Uint8Array, a: Adrs, i: number): Uint8Array {
  return F(block, a.copy().type(WOTS_PRF).keyPair(a.getKeyPair()).chain(i), skSeed);
}

export function wotsPkGen(block: Uint8Array, skSeed: Uint8Array, a: Adrs): Uint8Array {
  const kp = a.getKeyPair();
  const ends: Uint8Array[] = [];
  const h = a.copy().type(WOTS_HASH).keyPair(kp);
  for (let i = 0; i < WOTS_LEN; i++) ends.push(chain(block, wotsSecret(block, skSeed, h, i), 0, 15, h.chain(i)));
  return F(block, a.copy().type(WOTS_PK).keyPair(kp), ...ends);
}

export function wotsSign(block: Uint8Array, skSeed: Uint8Array, a: Adrs, m: Uint8Array): Uint8Array {
  const d = wotsDigits(m);
  const h = a.copy().type(WOTS_HASH).keyPair(a.getKeyPair());
  const out: Uint8Array[] = [];
  for (let i = 0; i < WOTS_LEN; i++) out.push(chain(block, wotsSecret(block, skSeed, h, i), 0, d[i], h.chain(i)));
  return concat(...out);
}

// ---- SLH-DSA-SHA2-128s verification, in the program's steps ----------------------------------------------

export const SLH = { sigBytes: 7856, d: 7, hp: 9, a: 12, k: 14, m: 30 } as const;
const FORS_BYTES = SLH.k * (1 + SLH.a) * N;
const XMSS_BYTES = (WOTS_LEN + SLH.hp) * N;

export interface Progress {
  node: Uint8Array;
  idxTree: bigint;
  idxLeaf: number;
  /** hypertree layers done, 0..7 */
  layer: number;
}

function hMsg(r: Uint8Array, pk: Uint8Array, msg: Uint8Array): Uint8Array {
  const inner = sha256(r, pk.subarray(0, N), pk.subarray(N), Uint8Array.of(0, 0), msg);
  return sha256(r, pk.subarray(0, N), inner, new Uint8Array(4)).slice(0, SLH.m);
}

const be = (b: Uint8Array): bigint => b.reduce((acc, x) => (acc << 8n) | BigInt(x), 0n);

function forsIndices(md: Uint8Array): number[] {
  const out: number[] = [];
  let [inp, bits, total] = [0, 0, 0];
  for (let i = 0; i < SLH.k; i++) {
    while (bits < SLH.a) {
      total = ((total << 8) | md[inp++]) >>> 0;
      bits += 8;
    }
    bits -= SLH.a;
    out.push((total >>> bits) & ((1 << SLH.a) - 1));
    total &= (1 << bits) - 1;
  }
  return out;
}

/** Step 1: digest, indices, the 14 FORS trees → the FORS public key. */
export function slhBegin(pk: Uint8Array, msg: Uint8Array, sig: Uint8Array): Progress {
  const block = seedBlock(pk.subarray(0, N));
  const digest = hMsg(sig.subarray(0, N), pk, msg);
  const idxTree = be(digest.subarray(21, 28)) & ((1n << 54n) - 1n);
  const idxLeaf = Number(be(digest.subarray(28, 30)) & 511n);
  const fors = sig.subarray(N, N + FORS_BYTES);
  const indices = forsIndices(digest.subarray(0, 21));
  const a = new Adrs().tree(idxTree).type(FORS_TREE).keyPair(idxLeaf);
  const roots: Uint8Array[] = [];
  for (let i = 0; i < SLH.k; i++) {
    const at = i * (1 + SLH.a) * N;
    a.treeHeight(0).treeIndex(i * (1 << SLH.a) + indices[i]);
    let node = F(block, a, fors.subarray(at, at + N));
    for (let j = 0; j < SLH.a; j++) {
      const auth = fors.subarray(at + N + j * N, at + N + (j + 1) * N);
      a.treeHeight(j + 1).treeIndex(a.getTreeIndex() >>> 1);
      node = ((indices[i] >>> j) & 1) === 0 ? F(block, a, node, auth) : F(block, a, auth, node);
    }
    roots.push(node);
  }
  return { node: F(block, a.copy().type(FORS_ROOTS).keyPair(idxLeaf), ...roots), idxTree, idxLeaf, layer: 0 };
}

/** Steps 2–8: one hypertree layer each. */
export function slhLayer(pk: Uint8Array, sig: Uint8Array, p: Progress): Progress {
  const block = seedBlock(pk.subarray(0, N));
  const at = N + FORS_BYTES + p.layer * XMSS_BYTES;
  const a = new Adrs().layer(p.layer).tree(p.idxTree);
  const node = xmssPkFromSig(block, p.idxLeaf, sig.subarray(at, at + XMSS_BYTES), SLH.hp, p.node, a);
  return { node, idxLeaf: Number(p.idxTree & 511n), idxTree: p.idxTree >> 9n, layer: p.layer + 1 };
}

export const slhDone = (pk: Uint8Array, p: Progress): boolean => p.layer === SLH.d && equal(p.node, pk.subarray(N));

/** Every intermediate node, in order: what the "verify ritual" animates. */
export function* slhSteps(pk: Uint8Array, msg: Uint8Array, sig: Uint8Array): Generator<Progress> {
  let p = slhBegin(pk, msg, sig);
  yield p;
  for (let i = 0; i < SLH.d; i++) {
    p = slhLayer(pk, sig, p);
    yield p;
  }
}
