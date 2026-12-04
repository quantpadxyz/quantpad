<p align="center"><img src="assets/banner.png" alt="quantpad — Launch after the curve. A post-quantum launchpad on Solana." width="100%"></p>

<p align="center">
  <b>A post-quantum launchpad for Solana.</b><br>
  Every coin is signed with an SLH-DSA key (FIPS 205), every signature is checked on-chain, and every curve graduates to Raydium.
</p>

<p align="center">
  <a href="https://github.com/quantpadxyz/quantpad/actions/workflows/ci.yml"><img alt="ci" src="https://img.shields.io/github/actions/workflow/status/quantpadxyz/quantpad/ci.yml?branch=main&style=flat-square&label=ci&labelColor=05090B&color=8EF0CF"></a>
  <img alt="FIPS 205" src="https://img.shields.io/badge/FIPS_205-SLH--DSA--SHA2--128s-5DC6E6?style=flat-square&labelColor=05090B">
  <img alt="Solana" src="https://img.shields.io/badge/solana-native_program-3F63F2?style=flat-square&labelColor=05090B">
  <img alt="status" src="https://img.shields.io/badge/status-pre--audit_·_devnet_first-2747E0?style=flat-square&labelColor=05090B">
  <a href="https://x.com/quantpadxyz"><img alt="X @quantpadxyz" src="https://img.shields.io/badge/@quantpadxyz-follow-ECF3F1?style=flat-square&logo=x&logoColor=ECF3F1&labelColor=05090B"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-9FB2AE?style=flat-square&labelColor=05090B"></a>
</p>

<p align="center">
  <a href="https://quantpad.xyz"><b>quantpad.xyz</b></a> ·
  <a href="https://x.com/quantpadxyz"><b>@quantpadxyz</b></a> ·
  <a href="docs/SPEC.md">Spec</a> ·
  <a href="docs/KEYS.md">Keys</a> ·
  <a href="docs/CURVE.md">Curve</a> ·
  <a href="docs/THREAT-MODEL.md">Threat model</a> ·
  <a href="docs/DEPLOY.md">Deploy</a> ·
  <a href="docs/DECISIONS.md">Decisions</a> ·
  <a href="sdk/README.md">SDK</a>
</p>

<table align="center">
  <tr>
    <td align="center"><h3>7,856 B</h3><sub>SLH-DSA signature<br>per launch</sub></td>
    <td align="center"><h3>8 steps</h3><sub>verified on-chain<br>by the program</sub></td>
    <td align="center"><h3>…Qday</h3><sub>every mint address,<br>enforced on-chain</sub></td>
    <td align="center"><h3>0</h3><sub>mint, freeze and<br>metadata authorities</sub></td>
    <td align="center"><h3>85 SOL</h3><sub>graduation to<br>Raydium, LP burned</sub></td>
  </tr>
</table>

---

**quantpad** is a token launchpad with its own bonding curve and its own migration to Raydium. What sets it apart is who is allowed to act. Every creator is an **identity made of hash-based keys**: an SLH-DSA master key that signs every launch, and a tree of one-time keys that guards the creator's vault. No Ed25519 key can launch in a creator's name, rotate their keys or move what their vault holds, and the program checks every one of those signatures itself.

The security of these keys rests on SHA-256 alone. Shor's algorithm breaks the elliptic curve behind every Solana wallet. It does nothing against a hash function. Hence the line: *launch after the curve.*

<p align="center"><img src="assets/lifecycle.png" alt="How a coin lives: register, launch, trade, graduate, vault" width="100%"></p>

## What anyone can check, without trusting us

| In a wallet or explorer | Where it comes from |
|---|---|
| Every mint address ends with **`…Qday`** | the program refuses any other mint, so a UI can't fake it |
| **Mint authority: none · freeze authority: none** | the full supply is minted once, to the curve, and the authority is revoked in the same instruction |
| Metadata **`pq_scheme`**, **`pq_root`**, **`pq_seal`**, **`quantum_seed`** | Token-2022 metadata inside the mint, then frozen (update authority: none) |
| The launch signature itself | a 7,856-byte **seal** account the curve points to, kept on-chain for good |

```sh
python3 tools/verify_coin.py <MINT> --program <PROGRAM_ID>                     # Python, standard library only
node sdk/dist/cli.js verify --mint <MINT> --program <PROGRAM_ID> --cluster mainnet  # TypeScript
```

Either verifier rebuilds the launch statement from chain data alone: the mint's metadata, plus the curve's record of the dev buy, the opening time and the quantum seed. It then re-runs the SLH-DSA verification over that statement. The two verifiers share no code with each other or with the program.

<p align="center"><img src="assets/bytes.png" alt="64 bytes (Ed25519) vs 7,856 bytes (SLH-DSA-SHA2-128s), one square per byte, drawn from a real launch signature" width="100%"></p>

## Verified on-chain, step by step

A 7,856-byte signature doesn't fit in a transaction, so it goes into a **stage account**, 1,000 bytes at a time. The program then verifies it along FIPS 205's own seams. Step 1 hashes the message and checks the 14 FORS trees. Steps 2–8 each climb one of the 7 hypertree layers. The final node must equal the public key's root. Anyone can crank the steps, and a launch keeps its stage for good as the coin's seal.

<p align="center"><img src="assets/verify.png" alt="Eight verification steps: FORS, then hypertree layers 0 to 6" width="100%"></p>

| | Master key | PQX tree |
|---|---|---|
| Scheme | SLH-DSA-SHA2-128s (FIPS 205), stateless | WOTS+ under an XMSS root, one layer of SLH-DSA's hypertree |
| Signs | register · rotate · **every launch** | vault payouts · admin actions |
| Signature | 7,856 B, via a stage account | 720 B, inside the transaction |
| On-chain check | 8 steps over 3 transactions | one instruction |
| Uses | unlimited | 1,024 per tree, then the master key rotates in a new one |

Both keys come from one 24-word phrase. Nothing is derived from a wallet. More in [docs/KEYS.md](docs/KEYS.md).

## One curve in, one pool out

<p align="center"><img src="assets/curve.png" alt="The bonding curve: price rises as 793.1M tokens sell; at 85 SOL it graduates to a Raydium CPMM pool at the curve's last price" width="100%"></p>

- **Trade.** Buys and sells follow a constant product over virtual reserves. Fees come on top of buys and out of sells: 1% to the protocol, 0.5% to the creator's vault. Buying can be paused; selling never can.
- **Graduate.** Once the last curve token sells, **anyone** can call `migrate`. It opens a Raydium CPMM pool at the curve's final price, at a fresh address nobody can create ahead of time, and burns every LP token.
- **Vault.** The dev buy and the creator fees land in the creator's vault. Only a PQX signature can move them, and `shield()` reports how much of a coin's supply sits under post-quantum keys.

## Quick start

```sh
cd sdk && npm ci && npm run build && alias qp="node $(pwd)/dist/cli.js --cluster devnet"
qp keys new --out phrase.txt                     # 24 words: your master key and PQX trees
qp register --phrase phrase.txt                  # identity on-chain: 13 transactions, signed by SLH-DSA
qp grind --suffix Qd --out mint.json             # a mint address with the launchpad's suffix
qp launch --phrase phrase.txt --mint mint.json --name "Q-Day" --symbol QDAY --dev-buy 0.5
qp verify --mint <MINT>                          # re-verify it from chain data
```

Set `QUANTPAD_PROGRAM_ID` first ([docs/DEPLOY.md](docs/DEPLOY.md)). `qp --help` lists every command.

## Repository

```
programs/quantpad/     Solana program · native Rust, no framework
  src/slh.rs            SLH-DSA-SHA2-128s verification, in steps
  src/pqx.rs            one-time PQX signatures
  src/processor/        stages · identities · coins · trading · migration · admin
  tests/                program-test: a coin's whole lifetime, 82 transactions built by the SDK
sdk/                    TypeScript SDK + `quantpad` CLI
tools/verify_coin.py    an independent verifier, Python standard library only
docs/                   spec · keys · curve · threat model · deploy · decisions · site ideas
assets/                 images, drawn from real data by assets/render.py
```

## Build and test

```sh
cargo test                                # program: unit tests, signature vectors, the 82-transaction lifetime
cd sdk && npm ci && npm test              # SDK: keys, PQX, SLH-DSA, curve, plans, verifier
python3 tools/verify_coin.py --snapshot programs/quantpad/tests/fixtures/snapshot.json
cargo build-sbf --manifest-path programs/quantpad/Cargo.toml     # the on-chain binary
```

The tests tie three implementations together:

- **SLH-DSA.** The program verifies signatures made by [@noble/post-quantum](https://github.com/paulmillr/noble-post-quantum), and rejects them with a byte flipped anywhere.
- **The whole flow.** The SDK builds a coin's entire lifetime as real transactions: config, register, launch, trades, vault payouts, pause, graduation, migration, fee withdrawal and rotation, plus a reused leaf, a tampered signature and a mint without the suffix. The program-test suite replays them against the real Token-2022, SPL Token and ATA programs.
- **Verification from the outside.** The accounts that the replay leaves behind are then re-verified by the SDK verifier and by the Python one.

## Status

**Pre-audit. Not deployed.**

- ✅ FIPS 205 verification is bit-exact against noble's independent implementation, natively and in the SDK.
- ✅ The full lifetime runs in program-test against the real token programs, and every transaction fits in 1,232 bytes.
- ⚠️ **Raydium** is a stand-in in tests: same program id, accounts, PDAs and effects. Exercise the real CPMM on devnet first ([docs/DEPLOY.md](docs/DEPLOY.md)).
- ⚠️ **Compute units** of the verification steps are estimates. Measure them on devnet and tune.
- ⚠️ No audit yet. Read [docs/THREAT-MODEL.md](docs/THREAT-MODEL.md) and report issues as described in [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). The Geist, Geist Mono and Geist Pixel fonts in `assets/fonts` are under the SIL Open Font License.
