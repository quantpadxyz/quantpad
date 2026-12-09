<p align="center"><img src="assets/banner.png" alt="quantpad — Q-Day proof. A post-quantum launchpad on Solana." width="100%"></p>

<h3 align="center">The post-quantum launchpad for Solana.</h3>

<p align="center">
  Every coin is signed with a hash-based key (SLH-DSA, NIST FIPS 205) and verified by the chain itself.<br>
  Creator vaults open only to one-time hash signatures. Every curve graduates to Raydium with its LP burned.
</p>

<p align="center">
  <a href="https://quantpad.xyz/rewards"><img alt="Season 0: farm points" src="https://img.shields.io/badge/season_0-farm_points_%E2%86%92-8EF0CF?style=for-the-badge&labelColor=000000"></a>
  <a href="https://quantpad.xyz/launch"><img alt="Launch early: reserve a slot" src="https://img.shields.io/badge/launch_early-reserve_a_slot_%E2%86%92-EDEDED?style=for-the-badge&labelColor=000000"></a>
</p>

<p align="center">
  <a href="https://github.com/quantpadxyz/quantpad/actions/workflows/ci.yml"><img alt="ci" src="https://img.shields.io/github/actions/workflow/status/quantpadxyz/quantpad/ci.yml?branch=main&style=flat-square&label=ci&labelColor=000000&color=8EF0CF"></a>
  <img alt="FIPS 205" src="https://img.shields.io/badge/FIPS_205-SLH--DSA--SHA2--128s-EDEDED?style=flat-square&labelColor=000000">
  <img alt="Solana" src="https://img.shields.io/badge/solana-native_program-EDEDED?style=flat-square&labelColor=000000">
  <img alt="Token-2022" src="https://img.shields.io/badge/token--2022-metadata_in_mint-EDEDED?style=flat-square&labelColor=000000">
  <img alt="Raydium" src="https://img.shields.io/badge/graduates_to-Raydium_CPMM-EDEDED?style=flat-square&labelColor=000000">
  <a href="https://x.com/quantpadxyz"><img alt="X @quantpadxyz" src="https://img.shields.io/badge/@quantpadxyz-follow-EDEDED?style=flat-square&logo=x&logoColor=EDEDED&labelColor=000000"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-8A8A8A?style=flat-square&labelColor=000000"></a>
</p>

<p align="center">
  <a href="https://quantpad.xyz"><b>quantpad.xyz</b></a> ·
  <a href="https://x.com/quantpadxyz"><b>@quantpadxyz</b></a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#use-it">Use it</a> ·
  <a href="docs/SPEC.md">Spec</a> ·
  <a href="docs/THREAT-MODEL.md">Security</a> ·
  <a href="#faq">FAQ</a>
</p>

<table align="center">
  <tr>
    <td align="center"><h3>7,856 B</h3><sub>SLH-DSA signature<br>behind every launch</sub></td>
    <td align="center"><h3>8 steps</h3><sub>of FIPS 205, run<br>by the program</sub></td>
    <td align="center"><h3>…Qday</h3><sub>every mint address,<br>enforced on-chain</sub></td>
    <td align="center"><h3>0</h3><sub>mint, freeze and<br>metadata authorities</sub></td>
    <td align="center"><h3>85 SOL</h3><sub>graduation to Raydium,<br>LP burned</sub></td>
  </tr>
</table>

---

## Why quantpad

On Solana, **an address is a public key**. Every wallet, every creator and every holder publishes the Ed25519 key that protects it, from its very first transaction. Ed25519 rests on the elliptic-curve discrete logarithm problem, and Shor's algorithm solves that problem on a large enough quantum computer. When one exists, whoever runs it can sign as anyone whose key is on-chain.

Hash-based signatures don't have that weakness. Their security reduces to the hash function itself: here SHA-256, against which a quantum computer gains only Grover's square-root speedup, which the parameters already account for. NIST standardized the scheme as **SLH-DSA in FIPS 205** in August 2024.

**quantpad moves a launchpad's authority off the curve.** Launching a coin, rotating keys, paying out of a creator's vault and administering the launchpad all require hash-based signatures, which the program checks on-chain. A wallet only pays the fees. The line on the banner, *Q-Day proof*, is the point: Q-Day is the day a quantum computer forges elliptic-curve signatures, and nothing that gates a quantpad coin uses one.

## What you get

<table>
  <tr>
    <td width="33%" valign="top"><b>On-chain SLH-DSA</b><br><sub>The full FIPS 205 verification runs inside the program, split along the standard's own seams into 8 steps. No oracle, no off-chain checker, no trusted server.</sub></td>
    <td width="33%" valign="top"><b>A seal for every coin</b><br><sub>The 7,856-byte launch signature stays on-chain for good. Anyone can re-verify any coin, years later, from its accounts alone.</sub></td>
    <td width="33%" valign="top"><b>Q-Vaults</b><br><sub>The dev buy and creator fees land in a vault that only one-time PQX signatures can open. <code>shield()</code> shows what share of a coin's supply sits under post-quantum keys.</sub></td>
  </tr>
  <tr>
    <td valign="top"><b>…Qday mints</b><br><sub>Every coin's address ends in <code>Qday</code>. The program checks the base58 suffix itself (<code>key mod 58^L</code>), so no UI can fake it.</sub></td>
    <td valign="top"><b>Nothing left to rug</b><br><sub>The supply is minted once, to the curve. Mint, freeze and metadata update authorities are all set to none in the launch instruction itself.</sub></td>
    <td valign="top"><b>Fair graduation</b><br><sub>At 85 SOL, anyone can migrate the curve to Raydium CPMM. The pool opens at the curve's last price, at an address nobody can claim first, and every LP token is burned.</sub></td>
  </tr>
  <tr>
    <td valign="top"><b>Metadata that proves itself</b><br><sub><code>pq_scheme</code>, <code>pq_root</code>, <code>pq_seal</code> and <code>quantum_seed</code> live in the Token-2022 mint, visible in Phantom, Solscan and every explorer.</sub></td>
    <td valign="top"><b>One phrase, all keys</b><br><sub>24 words derive the master key and every PQX tree, per cluster. Nothing is derived from a wallet, so a broken wallet key gives nothing away.</sub></td>
    <td valign="top"><b>Three implementations, one answer</b><br><sub>Rust on-chain, the TypeScript SDK, and a standard-library Python verifier agree bit for bit with an independent FIPS 205 implementation.</sub></td>
  </tr>
</table>

<p align="center"><img src="assets/lifecycle.png" alt="How a coin lives: register, launch, trade, graduate, vault" width="100%"></p>

## How it works

### 1 · Register

A creator's identity is a pair of hash-based keys, both derived from one 24-word phrase:

- the **master key**, SLH-DSA-SHA2-128s. It is stateless, so it can sign any number of times.
- a **PQX tree**: 1,024 one-time WOTS+ keys under one XMSS root, which is exactly one layer of SLH-DSA's hypertree.

The master key signs the PQX root and the paying wallet. The program verifies that signature and creates the identity and its vault. The whole registration takes 13 transactions.

### 2 · Launch

The master key signs a single 32-byte statement that covers everything about the coin:

```
SHA-256("quantpad:launch:v1" ‖ program ‖ mint ‖ identity ‖ dev_buy ‖
        open_ts ‖ quantum_seed ‖ name ‖ symbol ‖ uri)
```

The signature goes into a stage account and is verified in 8 steps. Then `create_coin` does the rest in one instruction:

1. checks the stage and the mint's `…Qday` suffix;
2. creates the Token-2022 mint with its metadata and `pq_*` fields;
3. mints the full supply to the curve and revokes every authority;
4. puts the dev buy into the creator's vault.

The stage stays on-chain as the coin's **seal**.

### 3 · Trade

Buys and sells follow a constant product over virtual reserves. Rounding always favors the curve, so a buy followed by a sell never returns more than went in. Fees are charged on top of buys and out of sells: 1% to the protocol, 0.5% to the creator's vault. Trading can open at a scheduled `open_ts`, up to 24 hours after launch. The admin can pause buying; **selling can never be paused**.

### 4 · Graduate

When the last of the 793.1M curve tokens sells, at about 85 SOL raised, anyone can call `migrate` and collect a small bounty:

- **The pool opens at the curve's final price.** The SOL raised, minus fees, is paired with exactly the tokens that match that price, and the rest are burned.
- **The pool's address is fresh.** It is a new keypair rather than the canonical PDA, so nobody can create the pool first at a price of their choosing.
- **Liquidity is locked for good.** Every LP token is burned.

### 5 · Spend from the vault

Anything in a creator's vault moves only with a PQX signature: 720 bytes, one leaf, one transaction. The identity stores `next_leaf` on-chain and the program refuses any lower leaf, so no one-time key can sign twice. When a tree runs low, the master key rotates in a new one.

## What anyone can check, without trusting us

| In a wallet or explorer | Where it comes from |
|---|---|
| The mint address ends with **`…Qday`** | the program refuses any other mint |
| **Mint authority: none · freeze authority: none** | the supply is minted once, to the curve, and the authority is revoked in the same instruction |
| Metadata **`pq_scheme`**, **`pq_root`**, **`pq_seal`**, **`quantum_seed`** | Token-2022 metadata inside the mint, then frozen (update authority: none) |
| The launch signature itself | the 7,856-byte **seal** account the curve points to |

```sh
python3 tools/verify_coin.py <MINT> --program <PROGRAM_ID>                         # Python, standard library only
node sdk/dist/cli.js verify --mint <MINT> --program <PROGRAM_ID> --cluster mainnet  # TypeScript
```

Both verifiers do the same three things. They rebuild the launch statement from chain data alone: the mint's metadata, plus the curve's record of the dev buy, opening time and quantum seed. They check every authority and field. Then they replay the SLH-DSA verification step by step. Neither shares any code with the program or with the other.

<p align="center"><img src="assets/bytes.png" alt="64 bytes (Ed25519) vs 7,856 bytes (SLH-DSA-SHA2-128s), one square per byte, drawn from a real launch signature" width="100%"></p>

## Architecture

<p align="center"><img src="assets/architecture.png" alt="Architecture: the creator's keys sign; the quantpad program holds identities, vaults, stages, curves and config; Token-2022 holds the mint; Raydium CPMM receives the pool" width="100%"></p>

| Account | Address | What it holds |
|---|---|---|
| **Identity** | PDA `["id", slh_pk]` | master public key, current PQX root, `next_leaf`, generation |
| **Vault** | PDA `["vault", identity]` | the creator's SOL and tokens; it signs only through the program, on a PQX signature |
| **Stage → Seal** | PDA `["stage", owner, key]` | a 7,856-byte signature and the verification state; a launch keeps it as the coin's seal |
| **Curve** | PDA `["curve", mint]` | virtual and real reserves, the SOL reserve, the signed statement, the quantum seed, the pool after migration |
| **Config** | PDA `["config"]` | fees, curve parameters, suffix, the Raydium AMM config, the admin identity |
| **Fees · Migrator** | PDA `["fees"]` · `["migrator"]` | protocol fees · the system-owned creator of each Raydium pool |

The program is native Rust with no framework: fixed byte layouts, hand-encoded CPIs and a hash-heavy verifier, all visible in review. Its only dependencies are nine small Solana crates. The full byte-level reference is in [docs/SPEC.md](docs/SPEC.md).

## Verified on-chain, step by step

<p align="center"><img src="assets/verify.png" alt="Eight verification steps: FORS, then hypertree layers 0 to 6" width="100%"></p>

| Step | FIPS 205 | Work |
|---|---|---|
| `stage_open` + 8 × `stage_write` | – | the public key, the 32-byte statement and the signature, 1,000 bytes at a time |
| 1 | `H_msg`, then 14 FORS trees (Alg. 17) | ≈ 185 SHA-256 |
| 2 – 8 | `xmss_pkFromSig` on hypertree layers 0 – 6 (Alg. 11) | ≤ 545 SHA-256 each |
| end of 8 | node = `PK.root` | or `BAD_SIGNATURE` |

The state between steps lives in the stage account, so anyone can crank them; the SDK packs three steps into each transaction. Every hash goes through the `sol_sha256` syscall. Details are in [docs/KEYS.md](docs/KEYS.md).

| | Master key | PQX tree |
|---|---|---|
| Scheme | SLH-DSA-SHA2-128s (FIPS 205), stateless | WOTS+ under an XMSS root of height 10 |
| Signs | register · rotate · **every launch** | vault payouts · admin actions |
| Signature | 7,856 B, through a stage account | 720 B, inside the transaction |
| On-chain check | 8 steps over 3 transactions | one instruction |
| Lifetime | unlimited | 1,024 signatures, then rotate |

## One curve in, one pool out

<p align="center"><img src="assets/curve.png" alt="The bonding curve: price rises as 793.1M tokens sell; at 85 SOL it graduates to a Raydium CPMM pool at the curve's last price" width="100%"></p>

```
k = VS × VT
buy  s lamports:  VT' = ⌈k / (VS + s)⌉        tokens out  = VT − VT'
sell t tokens:    VS' = ⌈k / (VT + t)⌉        lamports out = VS − VS'
pool tokens at migration = pool SOL × VT / VS   (the curve's last price)
```

| Parameter | Default | | Parameter | Default |
|---|---|---|---|---|
| Supply | 1,000,000,000 · 6 decimals | | Trade fee | 1.00% → protocol |
| Virtual reserves | 30 SOL / 1.073B | | Creator fee | 0.50% → creator's vault |
| Sold on the curve | 793,100,000 | | Create fee | 0.02 SOL |
| Raised at graduation | 85.005 SOL | | Migration fee · bounty | 1.5 SOL · 0.01 SOL |
| Into the pool | 83.285 SOL + 202.7M | | Opening delay | up to 24 h |

Every parameter lives in Config and changes only with a PQX signature from the admin identity. More in [docs/CURVE.md](docs/CURVE.md).

## quantpad vs. a typical launchpad

| | Typical launchpad | **quantpad** |
|---|---|---|
| Who can launch in a creator's name | whoever holds their wallet key | only their SLH-DSA master key |
| Proof of who launched | a 64-byte Ed25519 transaction signature | a 7,856-byte FIPS 205 seal, stored on-chain and re-verifiable |
| Where creator rewards land | an Ed25519 wallet | a vault that only one-time hash signatures can open |
| Survives Shor's algorithm | no | yes: security rests on SHA-256 |
| Launch provenance in the token | none | `pq_*` fields in the mint's own metadata |
| Address of a launched coin | random | always `…Qday`, checked on-chain |
| Graduation pool | at a predictable address | at a fresh address nobody can claim first, opened at the curve's price, LP burned |
| How the platform is administered | an Ed25519 admin key | an identity's one-time hash signatures |

## Use it

### Command line

```sh
cd sdk && npm ci && npm run build && alias qp="node $(pwd)/dist/cli.js --cluster devnet"
export QUANTPAD_PROGRAM_ID=<PROGRAM_ID>

qp keys new --out phrase.txt                     # 24 words → master key + PQX trees
qp register --phrase phrase.txt                  # your identity on-chain
qp grind --suffix Qday --out mint.json           # a …Qday mint address
qp launch --phrase phrase.txt --mint mint.json --name "Q-Day" --symbol QDAY --dev-buy 0.5
qp verify --mint <MINT>                          # re-verify any coin from chain data
qp shield --mint <MINT>                          # its Q-Vault share
```

<details>
<summary><b>Every command</b></summary>

| Command | What it does |
|---|---|
| `keys new --out FILE` · `keys show` | create a 24-word phrase · print the master key, `pq_root`, identity and vault |
| `register` | sign with the master key and register the identity (13 transactions) |
| `rotate` | switch to the next PQX tree, signed by the master key |
| `grind --suffix S --out FILE` | find a mint keypair ending in the suffix (`solana-keygen grind` is faster) |
| `launch --mint FILE --name --symbol [--uri] [--dev-buy SOL] [--open-in SECONDS] [--quantum-seed HEX \| --quantum-job FILE]` | sign and launch a coin |
| `buy --mint M --sol S` · `sell --mint M --tokens T \| --all` | trade on the curve, with `--slippage` (default 1%) |
| `migrate --mint M` | graduate a completed curve to Raydium and collect the bounty |
| `verify --mint M` | re-verify a coin's seal, statement, authorities and metadata |
| `shield --mint M` | split a coin's supply into vaulted, curve, pool and open |
| `send-sol --to X --sol S` · `send-token --mint M --to X --amount A` | pay out of your vault with a PQX signature |
| `config init \| show \| set` · `withdraw --sol S --to X` | administer the launchpad with the admin identity's PQX keys |

Global flags: `--cluster devnet|mainnet` · `--rpc URL` · `--program ID` · `--keypair FILE` · `--phrase FILE`.
</details>

### SDK

```ts
import { Keys, launchPlan, verifyCoin, shield, LAMPORTS } from '@quantpad/sdk';

// keys: one phrase, every cluster separated
const keys = Keys.fromPhrase(phrase, 'mainnet');

// launch: a plan of transactions, each under 1,232 bytes; the last is signed by the mint too
const { steps, sig } = launchPlan('mainnet', programId, payer.publicKey, keys.master(), mint.publicKey, {
  name: 'Q-Day', symbol: 'QDAY', uri: 'https://quantpad.xyz/c/qday.json',
  devBuy: LAMPORTS / 2n, openTs: 0n, quantumSeed,
}, 0n);

// verify any coin from chain data alone, watching each FIPS 205 step
const report = await verifyCoin(connection, 'mainnet', programId, mint, (step) => draw(step.node));

// how much of the supply sits under post-quantum keys
const { share } = await shield(connection, 'mainnet', programId, mint);
```

The SDK covers keys, SLH-DSA and PQX signing, every instruction byte for byte, transaction plans, account decoders, curve quotes identical to the program's rounding, the verifier and the Q-Vault share. See [sdk/README.md](sdk/README.md).

<details>
<summary><b>Instruction reference</b></summary>

| Tag | Instruction | Authorized by |
|---|---|---|
| 0 | `init_config` | the program's upgrade authority, checked against ProgramData |
| 1 – 4 | `stage_open` · `stage_write` · `stage_verify` · `stage_close` | the stage's owner · anyone (verify) |
| 5 | `register` | SLH-DSA master key |
| 6 | `rotate` | SLH-DSA master key |
| 7 | `create_coin` | SLH-DSA master key + the mint keypair |
| 8 · 9 | `buy` · `sell` | the trader |
| 10 | `migrate` | anyone, once the curve is complete |
| 11 · 12 | `send_sol` · `send_token` | a PQX leaf of the vault's identity |
| 13 · 14 | `set_config` · `withdraw_fees` | a PQX leaf of the admin identity |

Data layouts, signed statements and error codes are in [docs/SPEC.md](docs/SPEC.md).
</details>

## Built to be checked

- **SLH-DSA, bit-exact.** The on-chain verifier accepts signatures from [@noble/post-quantum](https://github.com/paulmillr/noble-post-quantum), an independent FIPS 205 implementation, and rejects them with any single byte flipped.
- **A whole coin's lifetime, replayed.** The SDK builds 82 real transactions:
  - config, registration, a launch, trades and vault payouts;
  - a reused leaf, a pause, graduation and the Raydium migration;
  - fee withdrawal and a key rotation;
  - a tampered signature and a mint without the suffix.

  The program-test suite replays them against the real Token-2022, SPL Token and ATA programs and checks every balance, authority and field. Every transaction fits within Solana's 1,232 bytes.
- **Verified from the outside.** The accounts the replay leaves behind are re-verified by the SDK verifier and by the Python one.
- **CI on every push.** Native tests, clippy, the SBF build of the on-chain binary, the SDK suite and the Python verifier.

```sh
cargo test                                   # program
cd sdk && npm ci && npm test                 # SDK
python3 tools/verify_coin.py --snapshot programs/quantpad/tests/fixtures/snapshot.json
cargo build-sbf --manifest-path programs/quantpad/Cargo.toml
```

## Security model

- **Hash-based signatures guard everything that carries authority:** launches, key rotation, vault payouts and administration. SHA-256 is the only assumption.
- **A wallet only pays.** A compromised fee payer can waste its own SOL, nothing else.
- **No signature is reusable anywhere else.** Each one is bound to its program, its action and its cluster.
- **The admin can't trap anyone.** It can pause launches and buys, but never sells or migrations.
- **The upgrade path ends in a finalized program.** For mainnet, the upgrade authority goes to a multisig, and the program is then made immutable.

The full analysis, including what post-quantum does *not* cover, is in [docs/THREAT-MODEL.md](docs/THREAT-MODEL.md). To report a vulnerability, see [SECURITY.md](SECURITY.md).

## Roadmap

- [x] **Protocol:**
  - [x] on-chain SLH-DSA;
  - [x] identities, PQX vaults and stages;
  - [x] Token-2022 coins, the bonding curve and Raydium migration;
  - [x] the SDK, the CLI and two independent verifiers.
- [ ] **quantpad.xyz:**
  - [ ] launch and trade, with every coin's seal drawn from its signature;
  - [ ] the verify ritual, the Q-Vault leaderboard, the quantum start and the creator's key tree ([docs/EXPERIENCE.md](docs/EXPERIENCE.md)).
- [ ] **Devnet → mainnet:**
  - [ ] a migration on the real Raydium CPMM;
  - [ ] compute-unit tuning;
  - [ ] a security review;
  - [ ] a multisig upgrade authority, then mainnet.
- [ ] **Next:**
  - [ ] trading straight from a vault with PQX signatures;
  - [ ] Raydium creator fees to the vault;
  - [ ] a finalized, immutable program.

## FAQ

<details>
<summary><b>Is my Phantom wallet quantum-safe now?</b></summary>

No, and quantpad doesn't pretend otherwise. Tokens in an ordinary wallet are exactly as safe as its Ed25519 key. What changes is everything around the coin: who can launch it, who can touch the creator's share, and who runs the launchpad. <code>shield()</code> shows how much of a coin's supply is held under post-quantum keys and how much is "open for Q-Day".
</details>

<details>
<summary><b>Why SLH-DSA, and not ML-DSA or Falcon?</b></summary>

SLH-DSA assumes nothing beyond the hash function. Lattice schemes are smaller, but they add a mathematical assumption that is younger than SHA-256. SHA-256 is also cheap on Solana through the <code>sol_sha256</code> syscall, which makes on-chain verification practical.
</details>

<details>
<summary><b>Why 7,856 bytes, and why "128s"?</b></summary>

128s is the parameter set with the smallest signatures and the cheapest verification; its slow signing (about a second) happens once per launch, off-chain. The size is the honest price of security from hashing alone, and the seal keeps it on-chain so anyone can check it later.
</details>

<details>
<summary><b>Why two kinds of keys?</b></summary>

SLH-DSA is stateless and standardized, which makes it the right key for launches and rotation. At 7,856 bytes it needs a stage and 12 extra transactions, though. PQX signs in one transaction with 720 bytes, and keeps its one-time state on-chain where it can't be lost. Payouts and admin actions need exactly that.
</details>

<details>
<summary><b>Why is the mint authority "none" and not the program?</b></summary>

Wallets and scanners (Phantom, Jupiter, RugCheck) flag any non-null mint authority as "mintable", whoever holds it. The program never needs to mint again, so the authority is removed. The coin's provenance lives where it can't be faked instead: the suffix, the metadata and the seal.
</details>

<details>
<summary><b>What is the quantum seed?</b></summary>

32 bytes of randomness that the creator publishes and signs into the launch: typically the hash of a job's measured bits on a quantum processor. It is stored in the curve and in the <code>quantum_seed</code> metadata field, so anyone can match it against the job's published output.
</details>

<details>
<summary><b>What does "…Qday" mean?</b></summary>

Q-Day is the day a quantum computer breaks today's public-key cryptography. Every quantpad mint ends with it, and the program checks the suffix itself. Anyone can grind a <code>…Qday</code> address for a coin elsewhere, though, so the real proof is the coin's curve and seal, and <code>verify</code> checks both.
</details>

## Repository

```
programs/quantpad/      Solana program · native Rust
  src/slh.rs            SLH-DSA-SHA2-128s verification, in steps
  src/pqx.rs            one-time PQX signatures
  src/hash.rs           FIPS 205 tweakable hashes, WOTS+, XMSS
  src/curve.rs          bonding-curve math, parameters, vanity suffix
  src/processor/        stages · identities · coins · trading · migration · admin
  tests/                a coin's whole lifetime, 82 transactions built by the SDK
sdk/                    TypeScript SDK + `quantpad` CLI
tools/verify_coin.py    an independent verifier, Python standard library only
docs/                   spec · keys · curve · threat model · deploy · decisions · experience
assets/                 brand and figures, drawn from real data by assets/render.py
scripts/publish.sh      one-command publishing
```

## Documentation

| | |
|---|---|
| [SPEC](docs/SPEC.md) | accounts, instructions, signed statements and errors, byte by byte |
| [KEYS](docs/KEYS.md) | derivation, SLH-DSA in steps, PQX |
| [CURVE](docs/CURVE.md) | pricing, fees, graduation, migration, Q-Vault share |
| [THREAT MODEL](docs/THREAT-MODEL.md) | what post-quantum covers and what it doesn't, the attacks considered |
| [DEPLOY](docs/DEPLOY.md) | the devnet runbook and the path to mainnet |
| [DECISIONS](docs/DECISIONS.md) | why things are the way they are |
| [EXPERIENCE](docs/EXPERIENCE.md) | the quantpad.xyz screens and the visual language |

## Contributing

Byte layouts are a contract between the program, the SDK and the verifiers: change them together. [CONTRIBUTING.md](CONTRIBUTING.md) has the loop that keeps all three in step.

## License

[MIT](LICENSE). The Geist, Geist Mono and Geist Pixel fonts in `assets/fonts` are under the SIL Open Font License.

<p align="center"><br><a href="https://quantpad.xyz"><img src="assets/logo.svg" width="56" alt="quantpad"></a><br><sub><a href="https://quantpad.xyz">quantpad.xyz</a> · <a href="https://x.com/quantpadxyz">@quantpadxyz</a></sub></p>
