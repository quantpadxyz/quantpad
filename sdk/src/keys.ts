/**
 * Keys: one BIP-39 phrase (24 words) → an SLH-DSA master key and a PQX tree per generation. Nothing is
 * derived from a wallet: an Ed25519 key that falls to a quantum computer gives away nothing here.
 *
 *   seed      = PBKDF2-HMAC-SHA512(phrase, "mnemonic" ‖ passphrase, 2048)        (BIP-39)
 *   slh seed  = HKDF-SHA256(seed, salt "quantpad", info "slh/v1/<cluster>", 48)  SK.seed ‖ SK.prf ‖ PK.seed
 *   pqx n     = HKDF-SHA256(seed, salt "quantpad", info "pqx/v1/<cluster>/<n>/sk" | ".../pk", 16 each)
 */
import { hkdf } from '@noble/hashes/hkdf.js';
import { sha256 as nobleSha256 } from '@noble/hashes/sha2.js';
import { generateMnemonic, mnemonicToSeedSync, validateMnemonic } from '@scure/bip39';
import { wordlist } from '@scure/bip39/wordlists/english.js';
import { utf8 } from './bytes.js';
import type { Cluster } from './constants.js';
import { pqxKeygen, type PqxTree } from './pqx.js';
import { slhKeygen, type SlhKey } from './slh.js';

export const newPhrase = (): string => generateMnemonic(wordlist, 256);
export const isPhrase = (p: string): boolean => validateMnemonic(p.trim().replace(/\s+/g, ' '), wordlist);

export class Keys {
  private constructor(private seed: Uint8Array, readonly cluster: Cluster) {}

  static fromPhrase(phrase: string, cluster: Cluster, passphrase = ''): Keys {
    const p = phrase.trim().replace(/\s+/g, ' ');
    if (!validateMnemonic(p, wordlist)) throw new Error('not a valid BIP-39 phrase');
    return new Keys(mnemonicToSeedSync(p, passphrase), cluster);
  }

  private derive(info: string, length: number): Uint8Array {
    return hkdf(nobleSha256, this.seed, utf8('quantpad'), utf8(info), length);
  }

  /** The SLH-DSA-SHA2-128s master key. */
  master(): SlhKey {
    return slhKeygen(this.derive(`slh/v1/${this.cluster}`, 48));
  }

  /** PQX tree number `generation` (0 at registration, +1 per rotation). */
  pqx(generation: number): PqxTree {
    const base = `pqx/v1/${this.cluster}/${generation}`;
    return pqxKeygen(this.derive(`${base}/sk`, 16), this.derive(`${base}/pk`, 16));
  }
}
