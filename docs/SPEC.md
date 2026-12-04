# Specification

The program is native Rust with no framework. Instruction data is a one-byte tag followed by fixed little-endian fields. Accounts use fixed offsets. The source of truth is `programs/quantpad/src`; this page restates it for reviewers and integrators.

## Accounts

| Account  | Address                    | Size  | Owner     | Lifetime |
|----------|----------------------------|-------|-----------|----------|
| Config   | PDA `["config"]`           | 256   | quantpad | one per deployment |
| Identity | PDA `["id", slh_pk]`       | 192   | quantpad | for good |
| Vault    | PDA `["vault", identity]`  | 0     | System    | for good; only the program signs for it |
| Stage    | PDA `["stage", owner, key]`| 8,032 | quantpad | closed after register/rotate; a launch's stage is kept as the coin's **seal** |
| Curve    | PDA `["curve", mint]`      | 352   | quantpad | for good; holds the SOL reserve as its own lamports |
| Fees     | PDA `["fees"]`             | 0     | System    | protocol fees |
| Migrator | PDA `["migrator"]`         | 0     | System    | exists only during a migration |

Every program-owned account starts with an 8-byte discriminator (`qp:confg`, `qp:ident`, `qp:stage`, `qp:curve`) and a version byte (1).

### Config

| Offset | Field |
|---|---|
| 9 / 10 / 11 | bumps: config, fees, migrator |
| 16 | admin identity `[32]` |
| 48 | ConfigParams `[110]` (below) |
| 160 | launches `u64` |
| 168 | migrations `u64` |

**ConfigParams** (110 bytes): `trade_fee_bps u16 · creator_fee_bps u16 · paused u8 · suffix_len u8 · suffix [8] · create_fee u64 · migrate_fee u64 · migrate_bounty u64 · virtual_sol u64 · virtual_token u64 · real_token u64 · supply u64 · max_open_delay i64 · amm_config [32]`.

Validation: each fee ≤ 500 bps; the suffix is base58 and at most 8 characters; `real_token < virtual_token` and `real_token < supply`; `0 ≤ max_open_delay ≤ 7 days`.

### Identity

| Offset | Field |
|---|---|
| 9 | PQX tree height (10) |
| 10 / 11 | bumps: identity, vault |
| 12 | `next_leaf u32`: every leaf below this one has signed already |
| 16 / 32 | PQX `PK.seed [16]` / `root [16]` |
| 48 | SLH-DSA public key `[32]` (`PK.seed ‖ PK.root`) |
| 80 | registrant `[32]` (display only) |
| 112 | created slot `u64` |
| 120 | launches `u32` |
| 124 | generation `u32` (PQX rotations) |

### Stage

| Offset | Field |
|---|---|
| 10 | state: 0 writing · 1 verifying · 2 verified · 3 sealed |
| 11 | hypertree layers done (0–7) |
| 12 | `idx_leaf u32` |
| 16 | owner `[32]` |
| 48 | key `[32]` (the mint, for a launch) |
| 80 | SLH-DSA public key `[32]` |
| 112 | message `[32]`, the statement being signed |
| 144 | current node `[16]` |
| 160 | `idx_tree u64` |
| 176 | signature `[7,856]` |

### Curve

| Offset | Field |
|---|---|
| 10 | status: 0 trading · 1 complete · 2 migrated |
| 11 | `open_now`: the creator signed `open_ts = 0` |
| 16 / 48 / 80 / 112 | mint · identity · creator vault · seal |
| 144 / 152 / 160 / 168 | virtual SOL · virtual tokens · real SOL · real tokens |
| 176 | supply |
| 184 | `open_ts i64` (effective) |
| 192 | created slot |
| 200 | statement `[32]` |
| 232 | quantum seed `[32]` |
| 264 | Raydium pool `[32]` (after migration) |
| 296 | complete slot |
| 304 | curve token account `[32]` |
| 336 | dev buy `u64` (lamports) |

## Instructions

`ws` = writable signer, `w` = writable, `r` = read-only.

| Tag | Instruction | Data after the tag | Accounts |
|---|---|---|---|
| 0 | `init_config` | `admin [32] ‖ params [110]` | upgrade authority `ws` · config `w` · ProgramData `r` · fees `w` · system |
| 1 | `stage_open` | `key [32] ‖ slh_pk [32] ‖ msg [32]` | owner `ws` · stage `w` · system |
| 2 | `stage_write` | `offset u16 ‖ bytes` | owner `rs` · stage `w` |
| 3 | `stage_verify` | `steps u8` | stage `w` |
| 4 | `stage_close` | – | owner `ws` · stage `w` |
| 5 | `register` | `pqx_seed [16] ‖ pqx_root [16]` | payer `ws` · stage `w` · identity `w` · vault `w` · system |
| 6 | `rotate` | `pqx_seed [16] ‖ pqx_root [16]` | payer `ws` · stage `w` · identity `w` |
| 7 | `create_coin` | `dev_buy u64 ‖ min_dev_tokens u64 ‖ open_ts i64 ‖ quantum_seed [32] ‖ name ‖ symbol ‖ uri` (each string `len u8 ‖ bytes`) | payer `ws` · config `w` · identity `w` · stage `w` · mint `ws` · curve `w` · curve ATA `w` · vault `w` · vault ATA `w` · fees `w` · Token-2022 · ATA program · system |
| 8 | `buy` | `sol_in u64 ‖ min_tokens u64` | buyer `ws` · config · curve `w` · mint · curve ATA `w` · buyer token account `w` · fees `w` · creator vault `w` · Token-2022 · system |
| 9 | `sell` | `tokens u64 ‖ min_sol u64` | same as buy, seller in place of buyer |
| 10 | `migrate` | – | 25 accounts: see `processor/migrate.rs` |
| 11 | `send_sol` | `leaf u32 ‖ R [16] ‖ lamports u64 ‖ sig [720]` | identity `w` · vault `w` · recipient `w` · system |
| 12 | `send_token` | `leaf u32 ‖ R [16] ‖ amount u64 ‖ sig [720]` | identity `w` · vault · vault token account `w` · mint · destination `w` · token program |
| 13 | `set_config` | `leaf ‖ R ‖ admin [32] ‖ params [110] ‖ sig` | config `w` · admin identity `w` |
| 14 | `withdraw_fees` | `leaf ‖ R ‖ lamports u64 ‖ sig` | config · admin identity `w` · fees `w` · recipient `w` · system |

## What gets signed

**Master key statements** are 32 bytes, signed with pure SLH-DSA and an empty context (`M' = 0x00 ‖ 0x00 ‖ statement`):

```
register = SHA-256("quantpad:register:v1" ‖ program ‖ slh_pk ‖ pqx_seed ‖ pqx_root ‖ payer)
rotate   = SHA-256("quantpad:rotate:v1"   ‖ program ‖ identity ‖ generation u32 ‖ pqx_seed ‖ pqx_root)
launch   = SHA-256("quantpad:launch:v1"   ‖ program ‖ mint ‖ identity ‖ dev_buy u64 ‖
                   open_ts i64 ‖ quantum_seed ‖ len‖name ‖ len‖symbol ‖ len‖uri)
```

**PQX digests** are 16 bytes:

```
Trunc16(SHA-256("quantpad:pqx:v1" ‖ program ‖ PK.seed ‖ root ‖ leaf u32 ‖ R ‖ tag ‖ payload))
```

| Tag | Payload |
|---|---|
| send_sol | `recipient ‖ lamports` |
| send_token | `mint ‖ destination ‖ amount` |
| set_config | `admin ‖ params` |
| withdraw_fees | `recipient ‖ lamports` |

Devnet builds (`--features devnet`) use `…:d1` in place of `…:v1`, so a devnet signature never verifies on mainnet.

## Errors

| Code | Name | | Code | Name |
|---|---|---|---|---|
| 0x5100 | BAD_SIGNATURE | | 0x510b | BAD_MESSAGE |
| 0x5101 | LEAF_USED | | 0x510c | BAD_SUFFIX |
| 0x5102 | LEAF_RANGE | | 0x510d | PAUSED |
| 0x5103 | BAD_VAULT | | 0x510e | NOT_OPEN |
| 0x5104 | BAD_PDA | | 0x510f | NOT_TRADING |
| 0x5105 | VAULT_MINIMUM | | 0x5110 | SLIPPAGE |
| 0x5106 | BAD_TOKEN_PROGRAM | | 0x5111 | NOT_COMPLETE |
| 0x5107 | BAD_DATA | | 0x5112 | BAD_RAYDIUM |
| 0x5108 | BAD_PARAMS | | 0x5113 | BAD_OPEN_TS |
| 0x5109 | BAD_STAGE | | 0x5114 | BAD_METADATA |
| 0x510a | STAGE_STATE | | 0x5115 | NOT_AUTHORITY |
| | | | 0x5116 | MATH |
