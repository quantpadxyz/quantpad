import { PublicKey } from '@solana/web3.js';
import { utf8 } from './bytes.js';

export type Cluster = 'mainnet' | 'devnet';

/** Instruction tags (first byte of instruction data). */
export const IX = {
  INIT_CONFIG: 0,
  STAGE_OPEN: 1,
  STAGE_WRITE: 2,
  STAGE_VERIFY: 3,
  STAGE_CLOSE: 4,
  REGISTER: 5,
  ROTATE: 6,
  CREATE_COIN: 7,
  BUY: 8,
  SELL: 9,
  MIGRATE: 10,
  SEND_SOL: 11,
  SEND_TOKEN: 12,
  SET_CONFIG: 13,
  WITHDRAW_FEES: 14,
} as const;

/** Program errors (ProgramError::Custom). */
export const ERRORS: Record<number, string> = {
  0x5100: 'BAD_SIGNATURE',
  0x5101: 'LEAF_USED',
  0x5102: 'LEAF_RANGE',
  0x5103: 'BAD_VAULT',
  0x5104: 'BAD_PDA',
  0x5105: 'VAULT_MINIMUM',
  0x5106: 'BAD_TOKEN_PROGRAM',
  0x5107: 'BAD_DATA',
  0x5108: 'BAD_PARAMS',
  0x5109: 'BAD_STAGE',
  0x510a: 'STAGE_STATE',
  0x510b: 'BAD_MESSAGE',
  0x510c: 'BAD_SUFFIX',
  0x510d: 'PAUSED',
  0x510e: 'NOT_OPEN',
  0x510f: 'NOT_TRADING',
  0x5110: 'SLIPPAGE',
  0x5111: 'NOT_COMPLETE',
  0x5112: 'BAD_RAYDIUM',
  0x5113: 'BAD_OPEN_TS',
  0x5114: 'BAD_METADATA',
  0x5115: 'NOT_AUTHORITY',
  0x5116: 'MATH',
};

export const SEEDS = {
  config: utf8('config'),
  identity: utf8('id'),
  vault: utf8('vault'),
  stage: utf8('stage'),
  curve: utf8('curve'),
  fees: utf8('fees'),
  migrator: utf8('migrator'),
};

/** Domains: what each kind of signature is for, per cluster (a devnet signature never verifies on mainnet). */
export function domains(cluster: Cluster) {
  const v = cluster === 'mainnet' ? 'v1' : 'd1';
  return {
    pqx: utf8(`quantpad:pqx:${v}`),
    register: utf8(`quantpad:register:${v}`),
    rotate: utf8(`quantpad:rotate:${v}`),
    launch: utf8(`quantpad:launch:${v}`),
  };
}

export const SYSTEM_PROGRAM = PublicKey.default;
export const TOKEN_PROGRAM = new PublicKey('TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA');
export const TOKEN_2022_PROGRAM = new PublicKey('TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb');
export const ATA_PROGRAM = new PublicKey('ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL');
export const WSOL_MINT = new PublicKey('So11111111111111111111111111111111111111112');
export const RENT_SYSVAR = new PublicKey('SysvarRent111111111111111111111111111111111');
export const LOADER_UPGRADEABLE = new PublicKey('BPFLoaderUpgradeab1e11111111111111111111111');
export const COMPUTE_BUDGET = new PublicKey('ComputeBudget111111111111111111111111111111');

export const RAYDIUM = {
  mainnet: {
    cpmm: new PublicKey('CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C'),
    createPoolFee: new PublicKey('DNXgeM9EiiaAbaWvwjHj9fQQLAX5ZsfHyvmYUNRAdNC8'),
  },
  devnet: {
    cpmm: new PublicKey('DRaycpLY18LhpbydsBWbVJtxpNv9oXPgjRSfpF2bWpYb'),
    createPoolFee: new PublicKey('3oE58BKVt8KuYkGxx8zBojugnymWmBiyafWgMrnb6eYy'),
  },
} as const;

/** sha256("global:initialize")[..8], Raydium CP-Swap (Anchor) */
export const RAYDIUM_INITIALIZE = Uint8Array.from([175, 175, 109, 31, 13, 152, 155, 237]);

export const DECIMALS = 6;
export const MAX_NAME = 32;
export const MAX_SYMBOL = 10;
export const MAX_URI = 200;
export const PQ_SCHEME = 'SLH-DSA-SHA2-128s';

/** Mainnet's vanity suffix: every coin's mint address ends with it. */
export const SUFFIX = 'Qday';

/** Launch parameters, as stored in Config. */
export interface Params {
  tradeFeeBps: number;
  creatorFeeBps: number;
  paused: boolean;
  suffix: string;
  createFee: bigint;
  migrateFee: bigint;
  migrateBounty: bigint;
  virtualSol: bigint;
  virtualToken: bigint;
  realToken: bigint;
  supply: bigint;
  maxOpenDelay: bigint;
  ammConfig: PublicKey;
}

export const LAMPORTS = 1_000_000_000n;
export const TOKEN = 1_000_000n;

/**
 * The defaults: a 1,000,000,000-token supply, 793.1M sold on the curve from 30 SOL / 1.073B virtual reserves,
 * 206.9M kept for the pool. The curve completes at about 85 SOL raised and the pool opens at the curve's last
 * price. `ammConfig` is Raydium's (look it up for the fee tier you want; see docs/DEPLOY.md).
 */
export function defaultParams(ammConfig: PublicKey): Params {
  return {
    tradeFeeBps: 100,
    creatorFeeBps: 50,
    paused: false,
    suffix: SUFFIX,
    createFee: 20_000_000n,
    migrateFee: 1_500_000_000n,
    migrateBounty: 10_000_000n,
    virtualSol: 30n * LAMPORTS,
    virtualToken: 1_073_000_000n * TOKEN,
    realToken: 793_100_000n * TOKEN,
    supply: 1_000_000_000n * TOKEN,
    maxOpenDelay: 24n * 3600n,
    ammConfig,
  };
}
