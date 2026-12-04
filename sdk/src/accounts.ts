/** Addresses (PDAs) and account layouts, mirroring programs/quantpad/src/state.rs. */
import { PublicKey } from '@solana/web3.js';
import { Reader, utf8 } from './bytes.js';
import { ATA_PROGRAM, SEEDS, TOKEN_2022_PROGRAM, type Params } from './constants.js';
import { decodeParams } from './params.js';

const find = (seeds: Uint8Array[], programId: PublicKey): PublicKey => PublicKey.findProgramAddressSync(seeds, programId)[0];

export const pda = {
  config: (p: PublicKey) => find([SEEDS.config], p),
  fees: (p: PublicKey) => find([SEEDS.fees], p),
  migrator: (p: PublicKey) => find([SEEDS.migrator], p),
  identity: (p: PublicKey, slhPk: Uint8Array) => find([SEEDS.identity, slhPk], p),
  vault: (p: PublicKey, identity: PublicKey) => find([SEEDS.vault, identity.toBytes()], p),
  stage: (p: PublicKey, owner: PublicKey, key: Uint8Array) => find([SEEDS.stage, owner.toBytes(), key], p),
  curve: (p: PublicKey, mint: PublicKey) => find([SEEDS.curve, mint.toBytes()], p),
  programData: (p: PublicKey) => find([p.toBytes()], new PublicKey('BPFLoaderUpgradeab1e11111111111111111111111')),
};

export function ata(owner: PublicKey, mint: PublicKey, tokenProgram: PublicKey = TOKEN_2022_PROGRAM): PublicKey {
  return find([owner.toBytes(), tokenProgram.toBytes(), mint.toBytes()], ATA_PROGRAM);
}

const DISC = {
  config: utf8('qp:confg'),
  identity: utf8('qp:ident'),
  stage: utf8('qp:stage'),
  curve: utf8('qp:curve'),
};
export const SIZES = { config: 256, identity: 192, stage: 8032, curve: 352 } as const;
export const DISCRIMINATORS = DISC;

function expect(data: Uint8Array, disc: Uint8Array, size: number, what: string): Reader {
  if (data.length !== size || !disc.every((b, i) => data[i] === b)) throw new Error(`not a quantpad ${what} account`);
  return new Reader(data);
}

export interface ConfigAccount {
  admin: PublicKey;
  params: Params;
  launches: bigint;
  migrations: bigint;
}

export function decodeConfig(data: Uint8Array): ConfigAccount {
  const r = expect(data, DISC.config, SIZES.config, 'config');
  return { admin: new PublicKey(r.bytes(16, 32)), params: decodeParams(r.bytes(48, 110)), launches: r.u64(160), migrations: r.u64(168) };
}

export interface IdentityAccount {
  nextLeaf: number;
  pqxSeed: Uint8Array;
  pqxRoot: Uint8Array;
  slhPk: Uint8Array;
  registrant: PublicKey;
  createdSlot: bigint;
  launches: number;
  generation: number;
}

export function decodeIdentity(data: Uint8Array): IdentityAccount {
  const r = expect(data, DISC.identity, SIZES.identity, 'identity');
  return {
    nextLeaf: r.u32(12),
    pqxSeed: r.bytes(16, 16),
    pqxRoot: r.bytes(32, 16),
    slhPk: r.bytes(48, 32),
    registrant: new PublicKey(r.bytes(80, 32)),
    createdSlot: r.u64(112),
    launches: r.u32(120),
    generation: r.u32(124),
  };
}

export const STAGE_STATE = ['writing', 'verifying', 'verified', 'sealed'] as const;

export interface StageAccount {
  state: (typeof STAGE_STATE)[number];
  layer: number;
  owner: PublicKey;
  key: Uint8Array;
  slhPk: Uint8Array;
  msg: Uint8Array;
  signature: Uint8Array;
}

export function decodeStage(data: Uint8Array): StageAccount {
  const r = expect(data, DISC.stage, SIZES.stage, 'stage');
  return { state: STAGE_STATE[r.u8(10)], layer: r.u8(11), owner: new PublicKey(r.bytes(16, 32)), key: r.bytes(48, 32), slhPk: r.bytes(80, 32), msg: r.bytes(112, 32), signature: r.bytes(176, 7856) };
}

export const CURVE_STATUS = ['trading', 'complete', 'migrated'] as const;

export interface CurveAccount {
  status: (typeof CURVE_STATUS)[number];
  /** the creator signed open_ts = 0: open at launch (openTs is then the launch time) */
  openNow: boolean;
  mint: PublicKey;
  identity: PublicKey;
  vault: PublicKey;
  seal: PublicKey;
  virtualSol: bigint;
  virtualToken: bigint;
  realSol: bigint;
  realToken: bigint;
  supply: bigint;
  openTs: bigint;
  createdSlot: bigint;
  statement: Uint8Array;
  quantumSeed: Uint8Array;
  pool: PublicKey;
  completeSlot: bigint;
  tokenAccount: PublicKey;
  devBuy: bigint;
}

export function decodeCurve(data: Uint8Array): CurveAccount {
  const r = expect(data, DISC.curve, SIZES.curve, 'curve');
  return {
    status: CURVE_STATUS[r.u8(10)],
    openNow: r.u8(11) === 1,
    mint: new PublicKey(r.bytes(16, 32)),
    identity: new PublicKey(r.bytes(48, 32)),
    vault: new PublicKey(r.bytes(80, 32)),
    seal: new PublicKey(r.bytes(112, 32)),
    virtualSol: r.u64(144),
    virtualToken: r.u64(152),
    realSol: r.u64(160),
    realToken: r.u64(168),
    supply: r.u64(176),
    openTs: r.i64(184),
    createdSlot: r.u64(192),
    statement: r.bytes(200, 32),
    quantumSeed: r.bytes(232, 32),
    pool: new PublicKey(r.bytes(264, 32)),
    completeSlot: r.u64(296),
    tokenAccount: new PublicKey(r.bytes(304, 32)),
    devBuy: r.u64(336),
  };
}
