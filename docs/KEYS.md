# Keys

An identity holds two kinds of hash-based keys, both derived from one 24-word phrase. Both use the tweakable hash functions FIPS 205 defines for SHA2 at security category 1 (n = 16):

```
F, H, T_l, PRF = Trunc16(SHA-256(PK.seed ‖ toByte(0, 48) ‖ ADRSc ‖ M))
ADRSc (22 bytes) = layer ‖ tree address [8] ‖ type ‖ word1 ‖ word2 ‖ word3
```

On-chain, every call goes through the `sol_sha256` syscall. No elliptic curve and no lattice is involved anywhere.

## Derivation

```
seed     = BIP-39(phrase, passphrase)                               PBKDF2-HMAC-SHA512, 2,048 rounds
master   = HKDF-SHA256(seed, "quantpad", "slh/v1/<cluster>", 48)   SK.seed ‖ SK.prf ‖ PK.seed
PQX n    = HKDF-SHA256(seed, "quantpad", "pqx/v1/<cluster>/<n>/sk", 16)
           HKDF-SHA256(seed, "quantpad", "pqx/v1/<cluster>/<n>/pk", 16)
```

Nothing is derived from a Solana wallet. A wallet key broken by a quantum computer gives away nothing here. The cluster is part of every label, so devnet and mainnet keys never coincide.

## The master key: SLH-DSA-SHA2-128s

Parameters (FIPS 205 Table 2): n = 16, h = 63, d = 7, h′ = 9, a = 12, k = 14, lg w = 4, m = 30. The public key is 32 bytes and a signature is 7,856 bytes:

| Part | Bytes | Content |
|---|---|---|
| R | 16 | randomizer |
| FORS | 2,912 | 14 trees × (1 secret + 12 auth nodes) × 16 |
| Hypertree | 4,928 | 7 layers × (35 WOTS+ chains + 9 auth nodes) × 16 |

Signing happens off-chain with [@noble/post-quantum](https://github.com/paulmillr/noble-post-quantum), hedged with fresh randomness. It takes about a second.

### Verification in steps

A signature this size doesn't fit in a transaction, and verifying it at once would be heavy, so the program splits FIPS 205's own algorithm along its natural seams:

| Step | Work (FIPS 205) | SHA-256 calls |
|---|---|---|
| `stage_open` | record the public key and the 32-byte statement | – |
| `stage_write` × 8 | copy the signature in, 1,000 bytes at a time | – |
| 1 | `H_msg` → md, idx_tree, idx_leaf; 14 FORS trees → FORS public key (Alg. 17) | ≈ 185 |
| 2–8 | `xmss_pkFromSig` at layer 0…6 (Alg. 11), indices move up by 9 bits | ≤ 545 each |
| end of 8 | node == `PK.root`, or `BAD_SIGNATURE` | – |

The state between steps (current node, idx_tree, idx_leaf, layer) lives in the stage account, so anyone can crank `stage_verify`. The consuming instruction (`register`, `rotate`, `create_coin`) then checks four things: the stage is verified, it belongs to the payer, it carries the identity's public key, and it signs exactly the statement the instruction recomputes.

The SDK's `slhSteps()` yields the same intermediate nodes the program computes. A site can animate a real verification with it (see [EXPERIENCE.md](EXPERIENCE.md)).

## PQX: one-time keys for the vault

PQX is one XMSS tree of height 10 over 1,024 WOTS+ key pairs (w = 16, 35 chains). It is exactly one layer of SLH-DSA's hypertree, at layer 0 and tree 0, used without FORS.

- **Signature:** 35 × 16 WOTS+ bytes + 10 × 16 auth path = 720 bytes, enough to fit an instruction.
- **One leaf, one signature.** The identity stores `next_leaf` and the program refuses any lower leaf. Leaves may be skipped, never reused, so signing the same leaf twice can't help anyone.
- **Statelessness where it matters.** The leaf counter lives on-chain, not on the signer's device. The SDK reads `next_leaf` before signing.
- **Rotation.** When a tree is spent, or might be compromised, the master key signs a new root (`rotate`). The new tree starts at leaf 0 and the old one is dead.

## Why two schemes

SLH-DSA is stateless, so the master key can sign any number of launches without a counter to keep. It is the standardized scheme people will recognize in the coin's metadata. Its 7,856 bytes, though, cost a stage account and about 12 transactions per signature: fine for launching a coin, too much for sending 0.1 SOL. PQX costs one transaction and keeps its state on-chain, where it can't be lost or forked.
