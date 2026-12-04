# Deployment

Devnet first, the whole way through, before anything touches mainnet.

## 0. Toolchain

- Rust (stable) and the Solana toolchain (Agave CLI ≥ 2.x, with `cargo build-sbf`)
- Node ≥ 20

```sh
cargo test                                         # everything green before you build
cargo build-sbf --manifest-path programs/quantpad/Cargo.toml --features devnet
(cd sdk && npm ci && npm run build)
```

The `devnet` feature switches the Raydium program ids and the signature domains (`…:d1`). Build without it for mainnet.

## 1. Program id

```sh
solana-keygen new -o deploy/quantpad-devnet.json          # keep it out of git
solana program deploy target/deploy/quantpad.so --program-id deploy/quantpad-devnet.json -u devnet
export QUANTPAD_PROGRAM_ID=$(solana-keygen pubkey deploy/quantpad-devnet.json)
```

## 2. Admin identity and config

The admin is an identity like any other. Make one and register it, then initialize the config with the upgrade authority as payer:

```sh
alias qp="node sdk/dist/cli.js --cluster devnet"
qp keys new --out deploy/admin-phrase.txt                  # 24 words, written down offline
qp register --phrase deploy/admin-phrase.txt
qp config init --phrase deploy/admin-phrase.txt --amm-config <RAYDIUM_DEVNET_AMM_CONFIG> --suffix Qd
```

- **`--amm-config`** is the Raydium CPMM fee tier the pools will use. Take the address from Raydium's API (`/main/cpmm-config` on the devnet API host) or from the devnet CPMM program's accounts, and check it's owned by `DRaycpLY18LhpbydsBWbVJtxpNv9oXPgjRSfpF2bWpYb`.
- **`--suffix Qd`** keeps vanity grinding fast on devnet. Mainnet uses `Qday` (about 11.3 million tries on average; `solana-keygen grind --ends-with Qday:1` finds one in a minute or two on a laptop).

## 3. Devnet runbook

Run these in order and keep the transaction signatures. Each step answers a question the tests can't.

| # | Do | Check |
|---|---|---|
| 1 | `qp register` | identity and vault exist; record the CU used by each `stage_verify` |
| 2 | `qp grind --suffix Qd --out mint.json` then `qp launch --mint mint.json --name … --symbol … --dev-buy 0.5` | `qp verify --mint …` passes; Phantom and Solscan show the name, the symbol and the `pq_*` fields |
| 3 | `qp buy` / `qp sell` from a second wallet | fees land in fees PDA and vault; slippage errors read correctly |
| 4 | buy until complete (devnet SOL from the faucet; or first make a cheap test curve that completes at ≈ 1 SOL: `qp config set --virtual-sol 1 --real-token 536500000 --migrate-fee 0.1`) | status `complete`, buys refused |
| 5 | `qp migrate --mint …` | a pool on the **real** CPMM; LP supply 0; pool price ≈ curve's last price; the pool trades on Raydium devnet |
| 6 | `qp send-sol`, `qp send-token` | vault payouts with PQX; `next_leaf` increments |
| 7 | `qp rotate` | generation 1; an old-tree signature fails |
| 8 | `qp config set --pause` then `--unpause`; `qp withdraw` | admin path works with PQX only |

If `stage_verify` uses more compute than expected, lower `stepsPerTx` in the SDK (`PlanOptions`). With 2 steps per transaction, a launch takes 4 verification transactions instead of 3.

## 4. Mainnet

1. Build without `--features devnet` and record the binary's hash (`sha256sum target/deploy/quantpad.so`). Consider a verifiable build (`solana-verify`) so anyone can match the deployed bytes to this repository.
2. Deploy with the upgrade authority on a multisig ([THREAT-MODEL.md](THREAT-MODEL.md)).
3. `config init` with the mainnet AMM config and suffix `Qday`.
4. Launch one coin yourself and run `verify` with both verifiers (TypeScript and Python) before announcing anything.
5. Publish the program id and config address in this README.

## Keys

- The admin phrase and creators' phrases are the only way to the identity's keys. Store them offline.
- A key that ever appeared in a chat, a ticket or a log should be rotated: `qp rotate` for PQX, and a new identity if the phrase itself leaked.
- `deploy/` is in `.gitignore`.
