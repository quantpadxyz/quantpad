# Changelog

## 0.1.0 — unreleased

The first version of the launchpad, with its own bonding curve and migration to Raydium CPMM.

- **Identities** with an SLH-DSA-SHA2-128s master key (FIPS 205) and a 1,024-leaf PQX tree, both derived from one 24-word phrase. Registration and rotation are signed by the master key.
- **On-chain SLH-DSA verification** in eight steps over a stage account. A launch's stage is kept as the coin's seal.
- **Coins**: Token-2022 mints ending in `…Qday`, with name, symbol, uri and the `pq_scheme`, `pq_root`, `pq_seal` and `quantum_seed` fields inside the mint. Mint, freeze and metadata update authorities are all none. The dev buy lands in the creator's vault.
- **Bonding curve** over virtual reserves, with protocol and creator fees and delayed opening (`open_ts`). Buys can be paused; sells can't.
- **Migration** to Raydium CPMM: permissionless, at the curve's last price, at a fresh pool address, with every LP token burned.
- **Vaults** that pay out only with PQX signatures. The admin acts with PQX signatures too.
- **SDK and CLI** in TypeScript, an independent Python verifier, and a program-test suite that replays an 82-transaction lifetime built by the SDK.
- **Design**: banner, social preview, avatar and figures in one visual language (black, white, one signal colour; dot-matrix headlines and numbers; the double-slit field), all drawn from real data by `assets/render.py`. One-command publishing with `scripts/publish.sh`.
