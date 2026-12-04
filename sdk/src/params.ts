/** ConfigParams: 110 bytes, the layout of programs/quantpad/src/curve.rs. */
import { PublicKey } from '@solana/web3.js';
import { Reader, concat, i64, u16, u64, u8, utf8 } from './bytes.js';
import type { Params } from './constants.js';

export const PARAMS_BYTES = 110;
export const BASE58 = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz';

export function encodeParams(p: Params): Uint8Array {
  if (p.suffix.length > 8 || [...p.suffix].some((c) => !BASE58.includes(c))) throw new Error(`suffix "${p.suffix}" is not base58 (max 8)`);
  const suffix = new Uint8Array(8);
  suffix.set(utf8(p.suffix));
  const out = concat(
    u16(p.tradeFeeBps),
    u16(p.creatorFeeBps),
    u8(p.paused ? 1 : 0),
    u8(p.suffix.length),
    suffix,
    u64(p.createFee),
    u64(p.migrateFee),
    u64(p.migrateBounty),
    u64(p.virtualSol),
    u64(p.virtualToken),
    u64(p.realToken),
    u64(p.supply),
    i64(p.maxOpenDelay),
    p.ammConfig.toBytes(),
  );
  if (out.length !== PARAMS_BYTES) throw new Error('params layout');
  return out;
}

export function decodeParams(d: Uint8Array): Params {
  const r = new Reader(d);
  const len = r.u8(5);
  return {
    tradeFeeBps: r.u16(0),
    creatorFeeBps: r.u16(2),
    paused: r.u8(4) !== 0,
    suffix: new TextDecoder().decode(r.bytes(6, len)),
    createFee: r.u64(14),
    migrateFee: r.u64(22),
    migrateBounty: r.u64(30),
    virtualSol: r.u64(38),
    virtualToken: r.u64(46),
    realToken: r.u64(54),
    supply: r.u64(62),
    maxOpenDelay: r.i64(70),
    ammConfig: new PublicKey(r.bytes(78, 32)),
  };
}

/** Does the base58 form of `key` end with `suffix`? (What the program checks: key mod 58^L.) */
export function hasSuffix(key: PublicKey, suffix: string): boolean {
  return key.toBase58().endsWith(suffix);
}
