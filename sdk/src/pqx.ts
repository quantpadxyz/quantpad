/**
 * PQX: 1,024 one-time WOTS+ keys under one XMSS root (height 10), exactly one layer of SLH-DSA's hypertree.
 * A 720-byte signature authorizes one vault payout or admin action in a single transaction.
 */
import { concat, equal, u32, sha256 } from './bytes.js';
import { Adrs, F, N, TREE, seedBlock, wotsPkGen, wotsSign, xmssPkFromSig } from './fips205.js';
import { type Cluster, domains } from './constants.js';

export const HEIGHT = 10;
export const LEAVES = 1 << HEIGHT;
export const SIG_BYTES = (35 + HEIGHT) * N;

export interface PqxTree {
  skSeed: Uint8Array;
  pkSeed: Uint8Array;
  root: Uint8Array;
  /** levels[z][i]: node i at height z */
  levels: Uint8Array[][];
}

/** Build the whole tree (≈ 560k SHA-256 calls; about a second in Node). */
export function pqxKeygen(skSeed: Uint8Array, pkSeed: Uint8Array): PqxTree {
  const block = seedBlock(pkSeed);
  const leaves: Uint8Array[] = [];
  for (let i = 0; i < LEAVES; i++) leaves.push(wotsPkGen(block, skSeed, new Adrs().keyPair(i)));
  const levels = [leaves];
  for (let z = 1; z <= HEIGHT; z++) {
    const prev = levels[z - 1];
    const next: Uint8Array[] = [];
    for (let i = 0; i < prev.length / 2; i++) next.push(F(block, new Adrs().type(TREE).treeHeight(z).treeIndex(i), prev[2 * i], prev[2 * i + 1]));
    levels.push(next);
  }
  return { skSeed, pkSeed, root: levels[HEIGHT][0], levels };
}

export function pqxSign(tree: PqxTree, leaf: number, m: Uint8Array): Uint8Array {
  if (leaf < 0 || leaf >= LEAVES) throw new Error(`leaf ${leaf} out of range`);
  const block = seedBlock(tree.pkSeed);
  const wots = wotsSign(block, tree.skSeed, new Adrs().keyPair(leaf), m);
  const auth: Uint8Array[] = [];
  for (let z = 0; z < HEIGHT; z++) auth.push(tree.levels[z][(leaf >>> z) ^ 1]);
  return concat(wots, ...auth);
}

export function pqxRootFromSig(pkSeed: Uint8Array, leaf: number, sig: Uint8Array, m: Uint8Array): Uint8Array {
  return xmssPkFromSig(seedBlock(pkSeed), leaf, sig, HEIGHT, m, new Adrs());
}

export const pqxVerify = (pkSeed: Uint8Array, root: Uint8Array, leaf: number, sig: Uint8Array, m: Uint8Array): boolean => equal(pqxRootFromSig(pkSeed, leaf, sig, m), root);

/** What a leaf signs for one action (the action is the instruction's tag). */
export function pqxDigest(cluster: Cluster, programId: Uint8Array, pkSeed: Uint8Array, root: Uint8Array, leaf: number, r: Uint8Array, action: number, payload: Uint8Array[]): Uint8Array {
  return sha256(domains(cluster).pqx, programId, pkSeed, root, u32(leaf), r, Uint8Array.of(action), ...payload).slice(0, N);
}
