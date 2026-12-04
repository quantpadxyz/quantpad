/**
 * Q-Vault share: how much of a coin's supply sits under post-quantum keys right now.
 *
 * A quantpad vault (PDA ["vault", identity]) can only be emptied by a PQX signature; the curve and the burned
 * Raydium LP can't be emptied by anyone's key. Everything else is held by ordinary Ed25519 wallets — "open for
 * Q-Day".
 */
import { Connection, PublicKey } from '@solana/web3.js';
import { Reader } from './bytes.js';
import { DISCRIMINATORS, SIZES, decodeCurve, pda } from './accounts.js';
import { type Cluster, TOKEN_2022_PROGRAM } from './constants.js';
import { poolAccounts } from './instructions.js';

export interface Holding {
  owner: PublicKey;
  account: PublicKey;
  amount: bigint;
}

export interface Shield {
  supply: bigint;
  /** held by quantpad vaults, largest first */
  vaults: (Holding & { identity: PublicKey })[];
  vaulted: bigint;
  /** unsold, on the curve */
  curve: bigint;
  /** in the Raydium pool (its LP is burned) */
  pool: bigint;
  /** in ordinary wallets */
  open: bigint;
  /** vaulted / circulating (supply − curve − pool), 0..1 */
  share: number;
}

export async function shield(conn: Connection, cluster: Cluster, programId: PublicKey, mint: PublicKey): Promise<Shield> {
  const curveInfo = await conn.getAccountInfo(pda.curve(programId, mint));
  if (!curveInfo) throw new Error('not a quantpad coin');
  const curve = decodeCurve(curveInfo.data);

  const identities = await conn.getProgramAccounts(programId, {
    filters: [{ dataSize: SIZES.identity }, { memcmp: { offset: 0, bytes: Buffer.from(DISCRIMINATORS.identity).toString('base64'), encoding: 'base64' } }],
    dataSlice: { offset: 0, length: 0 },
  });
  const vaultOf = new Map(identities.map(({ pubkey }) => [pda.vault(programId, pubkey).toBase58(), pubkey]));

  const accounts = await conn.getProgramAccounts(TOKEN_2022_PROGRAM, { filters: [{ memcmp: { offset: 0, bytes: mint.toBase58() } }] });
  const pool = curve.status === 'migrated' ? poolAccounts(cluster, mint, curve.pool) : null;
  const poolVault = pool ? (pool.coinFirst ? pool.vault0 : pool.vault1) : null;

  const s: Shield = { supply: curve.supply, vaults: [], vaulted: 0n, curve: 0n, pool: 0n, open: 0n, share: 0 };
  for (const { pubkey, account } of accounts) {
    const r = new Reader(account.data);
    const owner = new PublicKey(r.bytes(32, 32));
    const amount = r.u64(64);
    if (amount === 0n) continue;
    const identity = vaultOf.get(owner.toBase58());
    if (identity) {
      s.vaults.push({ owner, account: pubkey, amount, identity });
      s.vaulted += amount;
    } else if (pubkey.equals(curve.tokenAccount)) s.curve += amount;
    else if (poolVault && pubkey.equals(poolVault)) s.pool += amount;
    else s.open += amount;
  }
  s.vaults.sort((a, b) => (b.amount > a.amount ? 1 : b.amount < a.amount ? -1 : 0));
  const circulating = s.vaulted + s.open;
  s.share = circulating === 0n ? 0 : Number((s.vaulted * 1_000_000n) / circulating) / 1_000_000;
  return s;
}
