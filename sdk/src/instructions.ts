/**
 * Instruction builders, byte for byte what programs/quantpad expects (account order included), and the
 * statements the master key signs.
 */
import { AccountMeta, PublicKey, TransactionInstruction } from '@solana/web3.js';
import { concat, i64, sha256, u16, u32, u64, u8, utf8 } from './bytes.js';
import { ata, pda } from './accounts.js';
import {
  ATA_PROGRAM,
  type Cluster,
  domains,
  IX,
  MAX_NAME,
  MAX_SYMBOL,
  MAX_URI,
  type Params,
  RAYDIUM,
  RENT_SYSVAR,
  SYSTEM_PROGRAM,
  TOKEN_2022_PROGRAM,
  TOKEN_PROGRAM,
  WSOL_MINT,
} from './constants.js';
import { encodeParams } from './params.js';
import { pqxDigest, pqxSign, type PqxTree } from './pqx.js';

const w = (pubkey: PublicKey, isSigner = false): AccountMeta => ({ pubkey, isSigner, isWritable: true });
const r = (pubkey: PublicKey, isSigner = false): AccountMeta => ({ pubkey, isSigner, isWritable: false });
const ix = (programId: PublicKey, keys: AccountMeta[], ...data: Uint8Array[]) => new TransactionInstruction({ programId, keys, data: Buffer.from(concat(...data)) });

// ---- statements ----------------------------------------------------------------------------------------

export function registerMessage(cluster: Cluster, programId: PublicKey, slhPk: Uint8Array, pqxSeed: Uint8Array, pqxRoot: Uint8Array, payer: PublicKey): Uint8Array {
  return sha256(domains(cluster).register, programId.toBytes(), slhPk, pqxSeed, pqxRoot, payer.toBytes());
}

export function rotateMessage(cluster: Cluster, programId: PublicKey, identity: PublicKey, generation: number, pqxSeed: Uint8Array, pqxRoot: Uint8Array): Uint8Array {
  return sha256(domains(cluster).rotate, programId.toBytes(), identity.toBytes(), u32(generation), pqxSeed, pqxRoot);
}

export interface Launch {
  name: string;
  symbol: string;
  uri: string;
  /** lamports the creator spends at launch; the tokens go to the creator's vault */
  devBuy: bigint;
  /** unix seconds; 0 opens trading at once */
  openTs: bigint;
  /** 32 bytes of published randomness, e.g. SHA-256 of an IBM Quantum job's measured bits */
  quantumSeed: Uint8Array;
}

function str(s: string, max: number, min: number, what: string): Uint8Array {
  const b = utf8(s);
  if (b.length < min || b.length > max) throw new Error(`${what}: ${min}..${max} bytes`);
  if ([...b].some((c) => c < 0x20 || c === 0x7f)) throw new Error(`${what}: control characters`);
  return concat(u8(b.length), b);
}

/** open_ts ‖ quantum_seed ‖ name ‖ symbol ‖ uri: the part of create_coin's data the statement covers verbatim */
export function launchTail(l: Launch): Uint8Array {
  if (l.quantumSeed.length !== 32) throw new Error('quantum seed is 32 bytes');
  return concat(i64(l.openTs), l.quantumSeed, str(l.name, MAX_NAME, 1, 'name'), str(l.symbol, MAX_SYMBOL, 1, 'symbol'), str(l.uri, MAX_URI, 0, 'uri'));
}

export function launchMessage(cluster: Cluster, programId: PublicKey, mint: PublicKey, identity: PublicKey, l: Launch): Uint8Array {
  return sha256(domains(cluster).launch, programId.toBytes(), mint.toBytes(), identity.toBytes(), u64(l.devBuy), launchTail(l));
}

// ---- admin ---------------------------------------------------------------------------------------------

export function initConfig(programId: PublicKey, authority: PublicKey, admin: PublicKey, params: Params): TransactionInstruction {
  return ix(programId, [w(authority, true), w(pda.config(programId)), r(pda.programData(programId)), w(pda.fees(programId)), r(SYSTEM_PROGRAM)], u8(IX.INIT_CONFIG), admin.toBytes(), encodeParams(params));
}

/** A PQX-signed instruction's data: tag ‖ leaf ‖ R ‖ body ‖ signature, the leaf signing (tag, payload). */
export interface PqxSigner {
  cluster: Cluster;
  tree: PqxTree;
  leaf: number;
  /** 16 random bytes; fresh per signature */
  r: Uint8Array;
}

function pqxData(programId: PublicKey, s: PqxSigner, tag: number, body: Uint8Array, payload: Uint8Array[]): Uint8Array {
  const m = pqxDigest(s.cluster, programId.toBytes(), s.tree.pkSeed, s.tree.root, s.leaf, s.r, tag, payload);
  return concat(u8(tag), u32(s.leaf), s.r, body, pqxSign(s.tree, s.leaf, m));
}

export function setConfig(programId: PublicKey, adminIdentity: PublicKey, s: PqxSigner, newAdmin: PublicKey, params: Params): TransactionInstruction {
  const p = encodeParams(params);
  return ix(programId, [w(pda.config(programId)), w(adminIdentity)], pqxData(programId, s, IX.SET_CONFIG, concat(newAdmin.toBytes(), p), [newAdmin.toBytes(), p]));
}

export function withdrawFees(programId: PublicKey, adminIdentity: PublicKey, s: PqxSigner, to: PublicKey, lamports: bigint): TransactionInstruction {
  return ix(programId, [r(pda.config(programId)), w(adminIdentity), w(pda.fees(programId)), w(to), r(SYSTEM_PROGRAM)], pqxData(programId, s, IX.WITHDRAW_FEES, u64(lamports), [to.toBytes(), u64(lamports)]));
}

// ---- stages --------------------------------------------------------------------------------------------

export function stageOpen(programId: PublicKey, owner: PublicKey, key: Uint8Array, slhPk: Uint8Array, msg: Uint8Array): TransactionInstruction {
  return ix(programId, [w(owner, true), w(pda.stage(programId, owner, key)), r(SYSTEM_PROGRAM)], u8(IX.STAGE_OPEN), key, slhPk, msg);
}

export function stageWrite(programId: PublicKey, owner: PublicKey, stage: PublicKey, offset: number, bytes: Uint8Array): TransactionInstruction {
  return ix(programId, [r(owner, true), w(stage)], u8(IX.STAGE_WRITE), u16(offset), bytes);
}

export function stageVerify(programId: PublicKey, stage: PublicKey, steps: number): TransactionInstruction {
  return ix(programId, [w(stage)], u8(IX.STAGE_VERIFY), u8(steps));
}

export function stageClose(programId: PublicKey, owner: PublicKey, stage: PublicKey): TransactionInstruction {
  return ix(programId, [w(owner, true), w(stage)], u8(IX.STAGE_CLOSE));
}

// ---- identities ----------------------------------------------------------------------------------------

export function register(programId: PublicKey, payer: PublicKey, stage: PublicKey, slhPk: Uint8Array, pqxSeed: Uint8Array, pqxRoot: Uint8Array): TransactionInstruction {
  const identity = pda.identity(programId, slhPk);
  return ix(programId, [w(payer, true), w(stage), w(identity), w(pda.vault(programId, identity)), r(SYSTEM_PROGRAM)], u8(IX.REGISTER), pqxSeed, pqxRoot);
}

export function rotate(programId: PublicKey, payer: PublicKey, stage: PublicKey, identity: PublicKey, pqxSeed: Uint8Array, pqxRoot: Uint8Array): TransactionInstruction {
  return ix(programId, [w(payer, true), w(stage), w(identity)], u8(IX.ROTATE), pqxSeed, pqxRoot);
}

export function sendSol(programId: PublicKey, identity: PublicKey, s: PqxSigner, to: PublicKey, lamports: bigint): TransactionInstruction {
  return ix(programId, [w(identity), w(pda.vault(programId, identity)), w(to), r(SYSTEM_PROGRAM)], pqxData(programId, s, IX.SEND_SOL, u64(lamports), [to.toBytes(), u64(lamports)]));
}

export function sendToken(programId: PublicKey, identity: PublicKey, s: PqxSigner, mint: PublicKey, destination: PublicKey, amount: bigint, tokenProgram = TOKEN_2022_PROGRAM): TransactionInstruction {
  const vault = pda.vault(programId, identity);
  return ix(
    programId,
    [w(identity), r(vault), w(ata(vault, mint, tokenProgram)), r(mint), w(destination), r(tokenProgram)],
    pqxData(programId, s, IX.SEND_TOKEN, u64(amount), [mint.toBytes(), destination.toBytes(), u64(amount)]),
  );
}

// ---- coins ---------------------------------------------------------------------------------------------

export function createCoin(programId: PublicKey, payer: PublicKey, identity: PublicKey, mint: PublicKey, l: Launch, minDevTokens: bigint): TransactionInstruction {
  const curve = pda.curve(programId, mint);
  const vault = pda.vault(programId, identity);
  return ix(
    programId,
    [
      w(payer, true),
      w(pda.config(programId)),
      w(identity),
      w(pda.stage(programId, payer, mint.toBytes())),
      w(mint, true),
      w(curve),
      w(ata(curve, mint)),
      w(vault),
      w(ata(vault, mint)),
      w(pda.fees(programId)),
      r(TOKEN_2022_PROGRAM),
      r(ATA_PROGRAM),
      r(SYSTEM_PROGRAM),
    ],
    u8(IX.CREATE_COIN),
    u64(l.devBuy),
    u64(minDevTokens),
    launchTail(l),
  );
}

function market(programId: PublicKey, trader: PublicKey, mint: PublicKey, identity: PublicKey, traderAta: PublicKey): AccountMeta[] {
  const curve = pda.curve(programId, mint);
  return [w(trader, true), r(pda.config(programId)), w(curve), r(mint), w(ata(curve, mint)), w(traderAta), w(pda.fees(programId)), w(pda.vault(programId, identity)), r(TOKEN_2022_PROGRAM), r(SYSTEM_PROGRAM)];
}

/** `identity` is the coin's creator (curve.identity); the trader's token account defaults to their ATA. */
export function buy(programId: PublicKey, buyer: PublicKey, mint: PublicKey, identity: PublicKey, solIn: bigint, minTokens: bigint, buyerAta = ata(buyer, mint)): TransactionInstruction {
  return ix(programId, market(programId, buyer, mint, identity, buyerAta), u8(IX.BUY), u64(solIn), u64(minTokens));
}

export function sell(programId: PublicKey, seller: PublicKey, mint: PublicKey, identity: PublicKey, tokens: bigint, minSol: bigint, sellerAta = ata(seller, mint)): TransactionInstruction {
  return ix(programId, market(programId, seller, mint, identity, sellerAta), u8(IX.SELL), u64(tokens), u64(minSol));
}

/** The trader's associated token account, created if missing (ATA CreateIdempotent). */
export function createAta(payer: PublicKey, owner: PublicKey, mint: PublicKey, tokenProgram = TOKEN_2022_PROGRAM): TransactionInstruction {
  return new TransactionInstruction({
    programId: ATA_PROGRAM,
    keys: [w(payer, true), w(ata(owner, mint, tokenProgram)), r(owner), r(mint), r(SYSTEM_PROGRAM), r(tokenProgram)],
    data: Buffer.from([1]),
  });
}

// ---- migration -----------------------------------------------------------------------------------------

export interface PoolAccounts {
  cpmm: PublicKey;
  authority: PublicKey;
  lpMint: PublicKey;
  vault0: PublicKey;
  vault1: PublicKey;
  observation: PublicKey;
  coinFirst: boolean;
}

export function poolAccounts(cluster: Cluster, mint: PublicKey, poolState: PublicKey): PoolAccounts {
  const cpmm = RAYDIUM[cluster].cpmm;
  const f = (...s: Uint8Array[]) => PublicKey.findProgramAddressSync(s, cpmm)[0];
  const coinFirst = Buffer.compare(mint.toBuffer(), WSOL_MINT.toBuffer()) < 0;
  const [m0, m1] = coinFirst ? [mint, WSOL_MINT] : [WSOL_MINT, mint];
  const p = poolState.toBytes();
  return {
    cpmm,
    authority: f(utf8('vault_and_lp_mint_auth_seed')),
    lpMint: f(utf8('pool_lp_mint'), p),
    vault0: f(utf8('pool_vault'), p, m0.toBytes()),
    vault1: f(utf8('pool_vault'), p, m1.toBytes()),
    observation: f(utf8('observation'), p),
    coinFirst,
  };
}

/** `poolState` is a fresh keypair's public key; that keypair signs the transaction too. */
export function migrate(cluster: Cluster, programId: PublicKey, cranker: PublicKey, mint: PublicKey, poolState: PublicKey, ammConfig: PublicKey): TransactionInstruction {
  const curve = pda.curve(programId, mint);
  const migrator = pda.migrator(programId);
  const p = poolAccounts(cluster, mint, poolState);
  return ix(
    programId,
    [
      w(cranker, true),
      w(pda.config(programId)),
      w(curve),
      w(mint),
      w(ata(curve, mint)),
      w(migrator),
      w(ata(migrator, mint)),
      w(ata(migrator, WSOL_MINT, TOKEN_PROGRAM)),
      w(ata(migrator, p.lpMint, TOKEN_PROGRAM)),
      w(pda.fees(programId)),
      r(WSOL_MINT),
      r(p.cpmm),
      r(ammConfig),
      r(p.authority),
      w(poolState, true),
      w(p.lpMint),
      w(p.vault0),
      w(p.vault1),
      w(RAYDIUM[cluster].createPoolFee),
      w(p.observation),
      r(TOKEN_PROGRAM),
      r(TOKEN_2022_PROGRAM),
      r(ATA_PROGRAM),
      r(SYSTEM_PROGRAM),
      r(RENT_SYSVAR),
    ],
    u8(IX.MIGRATE),
  );
}
