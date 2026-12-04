/** Bonding-curve math in bigint, identical to programs/quantpad/src/curve.rs (rounding included). */
import type { CurveAccount } from './accounts.js';

export interface Reserves {
  virtualSol: bigint;
  virtualToken: bigint;
  realSol: bigint;
  realToken: bigint;
}

const ceilDiv = (a: bigint, b: bigint): bigint => (a + b - 1n) / b;

export const fee = (amount: bigint, bps: number): bigint => ceilDiv(amount * BigInt(bps), 10_000n);

export interface BuyQuote {
  tokens: bigint;
  /** lamports that go into the curve */
  sol: bigint;
  after: Reserves;
}

export function quoteBuy(r: Reserves, solIn: bigint): BuyQuote | null {
  if (solIn <= 0n || r.realToken === 0n) return null;
  const k = r.virtualSol * r.virtualToken;
  const vt = ceilDiv(k, r.virtualSol + solIn);
  let tokens = r.virtualToken - vt;
  let sol = solIn;
  if (tokens >= r.realToken) {
    tokens = r.realToken;
    sol = ceilDiv(k, r.virtualToken - tokens) - r.virtualSol;
  }
  if (tokens === 0n) return null;
  return { tokens, sol, after: { virtualSol: r.virtualSol + sol, virtualToken: r.virtualToken - tokens, realSol: r.realSol + sol, realToken: r.realToken - tokens } };
}

export interface SellQuote {
  /** lamports out of the curve, before fees */
  sol: bigint;
  after: Reserves;
}

export function quoteSell(r: Reserves, tokensIn: bigint): SellQuote | null {
  if (tokensIn <= 0n) return null;
  const k = r.virtualSol * r.virtualToken;
  const vt = r.virtualToken + tokensIn;
  const sol = r.virtualSol - ceilDiv(k, vt);
  if (sol <= 0n || sol > r.realSol) return null;
  return { sol, after: { virtualSol: r.virtualSol - sol, virtualToken: vt, realSol: r.realSol - sol, realToken: r.realToken + tokensIn } };
}

/** SOL per whole token (10^6 base units), as a float for display. */
export const price = (r: Reserves): number => (Number(r.virtualSol) / Number(r.virtualToken)) * 1e6 / 1e9;

/** How much of the curve has sold, 0..1 */
export const progress = (c: Pick<CurveAccount, 'realToken'>, initialRealToken: bigint): number => 1 - Number(c.realToken) / Number(initialRealToken);

/** Tokens that open the pool at the curve's last price, for `sol` lamports. */
export const poolTokens = (r: Reserves, sol: bigint): bigint => (sol * r.virtualToken) / r.virtualSol;
