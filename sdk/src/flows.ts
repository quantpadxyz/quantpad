/**
 * Transaction plans: what it takes, transaction by transaction, to register, rotate and launch with an
 * SLH-DSA master key. Every transaction fits Solana's 1,232-byte limit; the program-test suite replays these
 * plans (programs/quantpad/tests) to keep the two in step.
 *
 * A master-key action costs 1 open + 8 writes + 3 verifications + the action itself. The stage's rent comes
 * back when it is consumed (register, rotate); a launch keeps it as the coin's seal (≈ 0.057 SOL).
 */
import { ComputeBudgetProgram, PublicKey, TransactionInstruction } from '@solana/web3.js';
import { pda } from './accounts.js';
import type { Cluster } from './constants.js';
import { createCoin, type Launch, launchMessage, register, registerMessage, rotate, rotateMessage, stageOpen, stageVerify, stageWrite } from './instructions.js';
import type { PqxTree } from './pqx.js';
import { slhSign, type SlhKey, SLH_SIG_BYTES } from './slh.js';

export interface Step {
  label: string;
  instructions: TransactionInstruction[];
  /** extra signers beyond the payer, by role */
  signers: ('mint' | 'pool')[];
}

export interface PlanOptions {
  /** signature bytes per stage_write (≤ 1,000 keeps the transaction under 1,232 bytes) */
  chunk?: number;
  /** verification steps per transaction: 8 in all (FORS, then 7 hypertree layers) */
  stepsPerTx?: number;
}

/** Compute units per verification step: an estimate (≈ 550 SHA-256 calls), measured on devnet before mainnet. */
export const CU_PER_STEP = 220_000;

const budget = (units: number) => ComputeBudgetProgram.setComputeUnitLimit({ units: Math.min(1_400_000, units) });

export function stagePlan(programId: PublicKey, owner: PublicKey, key: Uint8Array, slhPk: Uint8Array, msg: Uint8Array, sig: Uint8Array, o: PlanOptions = {}): Step[] {
  if (sig.length !== SLH_SIG_BYTES) throw new Error('SLH-DSA-SHA2-128s signatures are 7,856 bytes');
  const chunk = o.chunk ?? 1000;
  const per = o.stepsPerTx ?? 3;
  const stage = pda.stage(programId, owner, key);
  const steps: Step[] = [{ label: 'stage: open', instructions: [stageOpen(programId, owner, key, slhPk, msg)], signers: [] }];
  for (let at = 0; at < sig.length; at += chunk) {
    steps.push({ label: `stage: write ${at}–${Math.min(sig.length, at + chunk)}`, instructions: [stageWrite(programId, owner, stage, at, sig.subarray(at, at + chunk))], signers: [] });
  }
  for (let done = 0; done < 8; done += per) {
    const n = Math.min(per, 8 - done);
    steps.push({ label: `stage: verify ${done + 1}–${done + n} of 8`, instructions: [budget(n * CU_PER_STEP + 20_000), stageVerify(programId, stage, n)], signers: [] });
  }
  return steps;
}

export interface Signed {
  steps: Step[];
  msg: Uint8Array;
  sig: Uint8Array;
}

/** Register an identity: the master key signs its first PQX tree and the paying wallet. */
export function registerPlan(cluster: Cluster, programId: PublicKey, payer: PublicKey, master: SlhKey, tree: PqxTree, o?: PlanOptions): Signed {
  const msg = registerMessage(cluster, programId, master.publicKey, tree.pkSeed, tree.root, payer);
  const sig = slhSign(master, msg);
  const key = pda.identity(programId, master.publicKey).toBytes();
  const steps = stagePlan(programId, payer, key, master.publicKey, msg, sig, o);
  steps.push({ label: 'register', instructions: [register(programId, payer, pda.stage(programId, payer, key), master.publicKey, tree.pkSeed, tree.root)], signers: [] });
  return { steps, msg, sig };
}

/** Replace the PQX tree with generation `generation` (the identity's current generation + 1). */
export function rotatePlan(cluster: Cluster, programId: PublicKey, payer: PublicKey, master: SlhKey, generation: number, tree: PqxTree, o?: PlanOptions): Signed {
  const identity = pda.identity(programId, master.publicKey);
  const msg = rotateMessage(cluster, programId, identity, generation, tree.pkSeed, tree.root);
  const sig = slhSign(master, msg);
  const key = new Uint8Array(32);
  key.set(tree.root);
  const steps = stagePlan(programId, payer, key, master.publicKey, msg, sig, o);
  steps.push({ label: `rotate to generation ${generation}`, instructions: [rotate(programId, payer, pda.stage(programId, payer, key), identity, tree.pkSeed, tree.root)], signers: [] });
  return { steps, msg, sig };
}

/** Launch a coin. `mint` must end with the launchpad's suffix; its keypair signs the last transaction. */
export function launchPlan(cluster: Cluster, programId: PublicKey, payer: PublicKey, master: SlhKey, mint: PublicKey, launch: Launch, minDevTokens: bigint, o?: PlanOptions): Signed {
  const identity = pda.identity(programId, master.publicKey);
  const msg = launchMessage(cluster, programId, mint, identity, launch);
  const sig = slhSign(master, msg);
  const steps = stagePlan(programId, payer, mint.toBytes(), master.publicKey, msg, sig, o);
  steps.push({ label: 'create coin', instructions: [budget(500_000), createCoin(programId, payer, identity, mint, launch, minDevTokens)], signers: ['mint'] });
  return { steps, msg, sig };
}
