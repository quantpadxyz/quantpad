/**
 * Verify a coin from chain data alone: no server, no indexer, nothing of ours to trust. Every check is one the
 * program already made at launch; this re-makes them, and replays the SLH-DSA verification step by step.
 */
import { Connection, PublicKey } from '@solana/web3.js';
import { equal, hex } from './bytes.js';
import { decodeConfig, decodeCurve, decodeIdentity, decodeStage, pda } from './accounts.js';
import { type Cluster, PQ_SCHEME, TOKEN_2022_PROGRAM } from './constants.js';
import { slhDone, slhSteps, type Progress } from './fips205.js';
import { launchMessage } from './instructions.js';
import { decodeMint } from './metadata.js';

export interface Check {
  name: string;
  ok: boolean;
  detail?: string;
}

export interface CoinReport {
  ok: boolean;
  checks: Check[];
  mint: PublicKey;
  identity: PublicKey;
  slhPk: Uint8Array;
  statement: Uint8Array;
  signature: Uint8Array;
}

async function data(conn: Connection, k: PublicKey, what: string) {
  const a = await conn.getAccountInfo(k);
  if (!a) throw new Error(`${what} ${k.toBase58()} not found`);
  return a;
}

export async function verifyCoin(conn: Connection, cluster: Cluster, programId: PublicKey, mint: PublicKey, onStep?: (p: Progress) => void): Promise<CoinReport> {
  const checks: Check[] = [];
  const check = (name: string, ok: boolean, detail?: string) => checks.push({ name, ok, detail });

  const config = decodeConfig((await data(conn, pda.config(programId), 'config')).data);
  const curve = decodeCurve((await data(conn, pda.curve(programId, mint), 'curve')).data);
  const mintAcct = await data(conn, mint, 'mint');
  const m = decodeMint(mintAcct.data);
  const id = decodeIdentity((await data(conn, curve.identity, 'identity')).data);
  const seal = decodeStage((await data(conn, curve.seal, 'seal')).data);
  const md = m.metadata;

  check('mint is Token-2022', mintAcct.owner.equals(TOKEN_2022_PROGRAM));
  check(`mint address ends with "${config.params.suffix}"`, mint.toBase58().endsWith(config.params.suffix));
  check('mint authority: none', m.mintAuthority === null);
  check('freeze authority: none', m.freezeAuthority === null);
  check('supply minted once, in full', m.supply === curve.supply, `${m.supply}`);
  check('metadata lives in the mint, frozen', !!md && !!m.metadataPointer?.equals(mint) && md.updateAuthority === null);

  const tail = { name: md?.name ?? '', symbol: md?.symbol ?? '', uri: md?.uri ?? '', devBuy: curve.devBuy, openTs: curve.openNow ? 0n : curve.openTs, quantumSeed: curve.quantumSeed };
  const statement = launchMessage(cluster, programId, mint, curve.identity, tail);
  check('statement recomputed from chain data matches', equal(statement, curve.statement), hex(statement));
  check('seal belongs to this coin', seal.state === 'sealed' && equal(seal.key, mint.toBytes()) && equal(seal.msg, statement));
  check('seal key is the identity master key', equal(seal.slhPk, id.slhPk) && pda.identity(programId, id.slhPk).equals(curve.identity));
  check(`pq_scheme = ${PQ_SCHEME}`, md?.fields.pq_scheme === PQ_SCHEME);
  check('pq_root = master key PK.root', md?.fields.pq_root === hex(id.slhPk.subarray(16)));
  check('pq_seal = statement', md?.fields.pq_seal === hex(statement));
  check('quantum_seed recorded', md?.fields.quantum_seed === hex(curve.quantumSeed));

  let last: Progress | undefined;
  for (const p of slhSteps(id.slhPk, statement, seal.signature)) {
    last = p;
    onStep?.(p);
  }
  check('SLH-DSA-SHA2-128s signature verifies (FIPS 205)', !!last && slhDone(id.slhPk, last));

  return { ok: checks.every((c) => c.ok), checks, mint, identity: curve.identity, slhPk: id.slhPk, statement, signature: seal.signature };
}
