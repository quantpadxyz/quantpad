/** Token-2022 mints as quantpad makes them: authorities and the metadata stored in the mint itself. */
import { PublicKey } from '@solana/web3.js';
import { Reader } from './bytes.js';

const METADATA_POINTER = 18;
const TOKEN_METADATA = 19;

export interface CoinMint {
  mintAuthority: PublicKey | null;
  freezeAuthority: PublicKey | null;
  supply: bigint;
  decimals: number;
  metadataPointer: PublicKey | null;
  metadata: TokenMetadata | null;
}

export interface TokenMetadata {
  updateAuthority: PublicKey | null;
  mint: PublicKey;
  name: string;
  symbol: string;
  uri: string;
  fields: Record<string, string>;
}

const opt = (r: Reader, at: number): PublicKey | null => (r.u32(at) === 1 ? new PublicKey(r.bytes(at + 4, 32)) : null);
const nonZero = (b: Uint8Array): PublicKey | null => (b.every((x) => x === 0) ? null : new PublicKey(b));

export function decodeMint(data: Uint8Array): CoinMint {
  if (data.length < 82) throw new Error('not a mint');
  const r = new Reader(data);
  const out: CoinMint = { mintAuthority: opt(r, 0), freezeAuthority: opt(r, 46), supply: r.u64(36), decimals: r.u8(44), metadataPointer: null, metadata: null };
  if (data.length <= 166 || data[165] !== 1) return out;
  for (let at = 166; at + 4 <= data.length; ) {
    const type = r.u16(at);
    const len = r.u16(at + 2);
    const body = data.subarray(at + 4, at + 4 + len);
    if (type === METADATA_POINTER) out.metadataPointer = nonZero(body.subarray(32, 64));
    if (type === TOKEN_METADATA) out.metadata = decodeMetadata(body);
    if (type === 0) break;
    at += 4 + len;
  }
  return out;
}

function decodeMetadata(b: Uint8Array): TokenMetadata {
  const r = new Reader(b);
  let at = 64;
  const str = (): string => {
    const n = r.u32(at);
    const s = new TextDecoder().decode(b.subarray(at + 4, at + 4 + n));
    at += 4 + n;
    return s;
  };
  const m: TokenMetadata = { updateAuthority: nonZero(b.subarray(0, 32)), mint: new PublicKey(b.subarray(32, 64)), name: str(), symbol: str(), uri: str(), fields: {} };
  const count = r.u32(at);
  at += 4;
  for (let i = 0; i < count; i++) {
    const k = str();
    m.fields[k] = str();
  }
  return m;
}
