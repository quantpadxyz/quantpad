# Decisions

Short records of choices that shape the system, and what was turned down.

### Mint authority is revoked, not handed to the program

*Considered:* make the quantpad program the mint authority, so wallets would show "Mint authority: quantpad".
*Chosen:* the full supply is minted once, to the curve, and the mint authority is set to **none** in the same instruction.
*Why:* wallets and scanners (Phantom, Jupiter, RugCheck, Birdeye) treat any non-null mint authority as "mintable": a red flag, whoever holds it. The program never needs to mint again, and an authority that is never used is only an upgrade risk. The coin's post-quantum provenance is shown where it can't be faked instead: the `…Qday` address, the `pq_*` metadata and the on-chain seal.

### Freeze authority: none. Metadata update authority: none

Same reasoning. Name, symbol, uri and the `pq_*` fields are fixed at launch, and the master key's signature covers them.

### Token-2022 with metadata in the mint

Token-2022 is the token program that can carry `pq_scheme`, `pq_root`, `pq_seal` and `quantum_seed` as on-chain fields without a separate metadata program. Raydium CPMM supports Token-2022 mints that use only `MetadataPointer` and `TokenMetadata`, which is all this mint has.

### Two signature schemes instead of one

SLH-DSA signs launches: it is stateless and standardized, and its signature is the coin's seal. PQX signs vault actions: one transaction instead of about 12, and its one-time state lives on-chain. See [KEYS.md](KEYS.md).

### SLH-DSA-SHA2-128s (the "small" parameter set)

128s has the smallest signatures (7,856 bytes, against 17,088 for 128f) and the cheapest verification by far. Its slow signing (about a second) happens once per launch, off-chain.

### Signatures verified in steps, in a stage account

A transaction holds 1,232 bytes, and verifying everything in one transaction is heavy. FIPS 205's structure splits cleanly: FORS first, then one hypertree layer per step. The stage of a launch is kept as the seal so the signature can be re-verified years later from the account alone.

### Raydium CPMM, at a fresh pool address, LP burned

CPMM accepts Token-2022 and has a simple `initialize`. The canonical pool PDA could be created by anyone before migration, at a price of their choosing; a fresh keypair address avoids that. Burning the LP locks the liquidity for good, which holders expect.

### A system-owned migrator PDA

Raydium takes its create-pool fee with a System transfer from the creator, so the creator must be a System-owned account. A program-owned curve can't be that creator; the migrator PDA can, and is emptied in the same instruction.

### Native Rust, no framework

The program's surface is small and byte-level: fixed layouts, hand-encoded CPIs, a hash-heavy verifier. Without a framework, every byte that moves is visible in review, and the SDK can mirror the layouts exactly.

### Selling is never paused

The admin can pause launches and buys, but not sells or migrations. Nobody can lock holders in.

### Not built (yet)

- **Vault trading**, i.e. buy and sell straight from a vault with PQX signatures. It is possible, but needs larger transactions; for now tokens leave the vault with `send_token`.
- **Raydium creator fees** for the migrator. Not collected in v0.1.
- **Refund mode** for curves that can't migrate. Migration is permissionless and the AMM config can be changed by the admin, so a curve can't get stuck as long as Raydium accepts pools.
