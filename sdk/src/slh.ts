/**
 * The SLH-DSA-SHA2-128s master key (FIPS 205), signing in "pure" mode with an empty context: exactly what the
 * program verifies. Signing is @noble/post-quantum (hedged with fresh randomness); verification runs either
 * through noble or through this SDK's own step-by-step verifier (fips205.ts), which mirrors the program.
 */
import { slh_dsa_sha2_128s as slh } from '@noble/post-quantum/slh-dsa.js';
import { SLH, slhDone, slhSteps } from './fips205.js';

export interface SlhKey {
  publicKey: Uint8Array;
  secretKey: Uint8Array;
}

export const SLH_PK_BYTES = 32;
export const SLH_SIG_BYTES = SLH.sigBytes;

/** seed = SK.seed ‖ SK.prf ‖ PK.seed (48 bytes) */
export function slhKeygen(seed: Uint8Array): SlhKey {
  if (seed.length !== 48) throw new Error('SLH-DSA-SHA2-128s seed is 48 bytes');
  const { publicKey, secretKey } = slh.keygen(seed);
  return { publicKey, secretKey };
}

export function slhSign(key: SlhKey, msg: Uint8Array): Uint8Array {
  return slh.sign(msg, key.secretKey);
}

export function slhVerify(publicKey: Uint8Array, msg: Uint8Array, sig: Uint8Array): boolean {
  if (sig.length !== SLH_SIG_BYTES) return false;
  let last;
  for (const p of slhSteps(publicKey, msg, sig)) last = p;
  return !!last && slhDone(publicKey, last);
}

/** Cross-check with noble's own verifier. */
export const slhVerifyNoble = (publicKey: Uint8Array, msg: Uint8Array, sig: Uint8Array): boolean => slh.verify(sig, msg, publicKey);

/** PK.root, as shown in the coin's `pq_root` metadata field. */
export const slhRoot = (publicKey: Uint8Array): Uint8Array => publicKey.slice(16, 32);
