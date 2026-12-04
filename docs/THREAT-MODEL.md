# Threat model

## What "post-quantum" means here, and what it doesn't

**It covers:** anything that needs the creator's authority. That means launching under an identity, rotating its keys, moving SOL or tokens out of its vault, and the admin's control of the launchpad. All of these are authorized by SLH-DSA or PQX signatures, whose security rests on SHA-256's preimage and collision resistance. A large quantum computer gets Grover's square-root speedup against them, which category-1 parameters (n = 16) account for. It gets nothing from Shor.

**It does not cover:**

- **Holders' wallets.** Tokens in an ordinary wallet are exactly as safe as that wallet's Ed25519 key. `shield()` makes this visible ("open for Q-Day") rather than hiding it.
- **Solana itself.** Validators, vote accounts and the program's upgrade authority are Ed25519. If Solana's consensus falls, everything on it does.
- **The fee payer.** Any wallet can pay for a transaction. Paying grants no authority; a compromised payer can waste its own SOL and nothing else.

## Assets and who guards them

| Asset | Guard | Worst case if that guard is broken |
|---|---|---|
| Creator's vault (fees, dev buy) | PQX tree | vault drained; rotate with the master key |
| Launching under an identity | SLH-DSA master key | impostor coins under that identity; register a new identity |
| Curve SOL reserve | program logic only (no key) | – |
| Config | admin identity's PQX tree | fees and pause changed; it can't touch curves' reserves or holders |
| Fees PDA | admin identity's PQX tree | protocol fees withdrawn |
| Program code | **upgrade authority (Ed25519)** | anything. See below |

## The upgrade authority

The upgrade authority is the strongest key in the system and it is Ed25519. Recommended path:

1. Devnet: a single key, for speed.
2. Mainnet launch: a multisig (e.g. Squads) as upgrade authority, with a published timelock.
3. Once stable: make the program immutable (`solana program set-upgrade-authority --final`). From then on the guarantees in this document hold without any Ed25519 key in the loop.

`init_config` accepts only the upgrade authority, checked against the ProgramData account, so nobody can front-run the deployment and install a different admin.

## Specific attacks considered

- **Leaf reuse (PQX).** Each WOTS+ key is one-time. The identity's `next_leaf` only goes up and the program refuses lower leaves. Tested: replaying a signed `send_sol` fails with `LEAF_USED`.
- **Signature replay across actions or deployments.** PQX digests bind the program id, the identity's tree, the leaf, the action tag and every amount and recipient. Master-key statements bind the program id and a domain per action. Devnet and mainnet use different domains.
- **Stage hijacking.** Stages are PDAs of the owner, and consuming one requires the owner to sign. A copied signature in someone else's stage changes nothing: the register statement names the payer, and the launch statement names the mint (whose keypair must sign).
- **Tampered seal.** Verification is FIPS 205 exactly. Tested with flips at the start, in FORS, in the hypertree and in the last byte, against the program, the SDK and the Python verifier.
- **Pool sniping before migration.** The pool uses a fresh keypair address, not the canonical PDA. Prices are fixed by the curve's last state, not by anything an attacker controls.
- **Fake coins.** The `…Qday` suffix is checked on-chain, but anyone can grind a `…Qday` address for a coin elsewhere. The real proof is the curve PDA and the seal; `verify` checks both.
- **Front-running a launch.** The launch statement covers the mint, so it can't be reused for another mint. The mint keypair signs `create_coin`, so nobody else can create that mint.
- **Rounding.** Every division rounds toward the curve. Tests check that a buy followed by a sell never profits.
- **Lamport accounting across CPIs.** The program moves the curve's own lamports directly. During migration, every such move is either followed by a CPI that lists the curve, or comes after the last CPI. Otherwise the runtime would see an unbalanced instruction.

## Not yet done

- An external audit.
- Compute-unit measurements on a real validator. The SLH-DSA step sizes are estimates.
- A migration against the real Raydium CPMM on devnet.
- Fuzzing the instruction parsers.
