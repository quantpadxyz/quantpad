# Curve and migration

## Defaults

| Parameter | Default | Note |
|---|---|---|
| Supply | 1,000,000,000 | 6 decimals, minted once to the curve |
| Virtual reserves | 30 SOL / 1,073,000,000 tokens | sets the starting price, ≈ 0.000000028 SOL |
| Sold on the curve | 793,100,000 | |
| Kept for the pool | 206,900,000 | minus what is burned to match the price |
| Trade fee | 1.00% | on top of buys, out of sells → fees PDA |
| Creator fee | 0.50% | → the creator's vault (PQ keys only) |
| Create fee | 0.02 SOL | |
| Migration fee | 1.5 SOL | taken from the curve's SOL at migration |
| Migration bounty | 0.01 SOL | to whoever cranks `migrate` |
| Max opening delay | 24 h | |

All of these live in Config and can be changed by the admin identity's PQX key (`set_config`). Existing curves keep their reserves; fee changes apply to new trades.

## Pricing

Constant product over virtual reserves: `k = VS × VT`.

- **Buy** `s` lamports: `VT' = ⌈k / (VS + s)⌉`, tokens out `= VT − VT'`. If that would pass the last curve token, the buyer gets exactly what is left and pays only `⌈k / (VT − left)⌉ − VS`.
- **Sell** `t` tokens: `VS' = ⌈k / (VT + t)⌉`, lamports out `= VS − VS'`.

Rounding always favors the curve, so a buy followed by a sell never returns more than went in (`curve.rs` tests this). The SDK's `quoteBuy` and `quoteSell` use the same integer arithmetic and give the same results.

## Completion

The curve completes when its last token sells. With the defaults that happens at **85.005 SOL** raised. Buying stops, and anyone can call `migrate`.

## Migration to Raydium CPMM

| | With the defaults |
|---|---|
| SOL raised | 85.005 |
| − migration fee | 1.5 |
| − bounty | 0.01 |
| − Raydium create-pool fee + rent budget | 0.15 + 0.06 (unspent rent goes back to fees) |
| **Pool SOL** | **83.285** |
| **Pool tokens** | **202,699,876**: pool SOL × VT / VS, the curve's last price |
| Burned | ≈ 4.2M of the 206.9M kept back |
| LP tokens | **all burned** |

What happens, in order:

1. The migrator PDA (a System account, because Raydium charges its fee with a System transfer from the pool's creator) receives the pool's tokens from the curve. The curve burns the remainder.
2. The curve's SOL, minus fee and bounty, goes to the migrator, which wraps the pool's share as WSOL.
3. Raydium `initialize` runs with the migrator as creator, at a **fresh pool address** (a new keypair in the transaction). The canonical PDA pool for (config, mint, WSOL) is never used, so nobody can create the coin's pool beforehand at a price of their choosing and break the migration.
4. Every LP token is burned and the migrator's token accounts are closed. Unspent lamports go to the fees PDA. The protocol fee and the bounty are paid last.

Raydium requires `token_0 < token_1` by address, and the program orders the mints itself. Token-2022 mints with `MetadataPointer` and `TokenMetadata` are on CPMM's supported list.

**Tested against:** a stand-in for CPMM in program-test, with the same id, accounts, PDAs and effects. **Not yet tested against:** the real CPMM program. Run the devnet migration in [DEPLOY.md](DEPLOY.md) before mainnet.

## Q-Vault share

The creator's dev buy and creator fees land in the creator's vault, which only PQX signatures can empty. The SDK's `shield()` sorts a coin's supply into four buckets:

- **vaulted**: in quantpad vaults, under post-quantum keys;
- **curve**: unsold;
- **pool**: in Raydium, with the LP burned;
- **open**: in ordinary Ed25519 wallets.

It reports the vaulted share of circulating supply, for example: *37% of supply in Q-Vaults, 63% open for Q-Day*.
