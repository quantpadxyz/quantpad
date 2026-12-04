# @quantpad/sdk

TypeScript SDK and command line for [quantpad](../README.md), the post-quantum launchpad on Solana.

```sh
npm ci && npm run build && npm test
node dist/cli.js --help
```

## What's inside

| Module | |
|---|---|
| `keys` | a 24-word phrase → SLH-DSA master key + PQX tree per generation (HKDF, per cluster) |
| `slh` | SLH-DSA-SHA2-128s sign (via @noble/post-quantum) and verify (own step-by-step verifier, cross-checked with noble) |
| `fips205` | the FIPS 205 pieces at n = 16: ADRS, F/H/T, WOTS+, XMSS, and `slhSteps()`, the program's eight verification steps |
| `pqx` | 1,024-leaf one-time trees: keygen, sign, verify, digest |
| `instructions` | every instruction, byte for byte, and the statements the master key signs |
| `flows` | transaction plans for register, rotate and launch: open, 8 writes, verifications, action |
| `accounts` · `params` · `metadata` | PDAs, account layouts, Token-2022 metadata |
| `curve` | buy/sell quotes in bigint, identical to the program's rounding |
| `verify` | `verifyCoin()`: re-verify a coin from chain data alone |
| `shield` | `shield()`: a coin's Q-Vault share |

## Launch a coin from code

```ts
import { Keys, launchPlan, LAMPORTS } from '@quantpad/sdk';

const keys = Keys.fromPhrase(phrase, 'devnet');
const plan = launchPlan('devnet', programId, payer.publicKey, keys.master(), mint.publicKey, {
  name: 'Q-Day', symbol: 'QDAY', uri: 'https://…/qday.json',
  devBuy: LAMPORTS / 2n, openTs: 0n, quantumSeed,
}, 0n);
for (const step of plan.steps) {
  // one transaction per step; the last one is also signed by the mint keypair
}
```

`plan.sig` is the 7,856-byte signature that becomes the coin's seal. `plan.msg` is the statement it signs.

## Tests

`npm test` covers the following:

- SLH-DSA against noble and the shared vectors;
- PQX trees and signatures, byte for byte against the previous implementation;
- key derivation, curve parity, the params round trip;
- every transaction of a launch staying under 1,232 bytes;
- `verifyCoin` on accounts produced by the program-test suite.

`npm run fixtures` rebuilds `programs/quantpad/tests/fixtures/flow.json`, which the program's tests replay.
