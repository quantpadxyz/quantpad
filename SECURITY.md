# Security

quantpad has **not been audited**. Don't put funds you can't lose into it until an audit is published here.

## Reporting a vulnerability

Please don't open a public issue. Use GitHub's private reporting instead: **Security → Report a vulnerability** on this repository. Include:

- what an attacker gains, and what they need beforehand;
- a transaction, test or script that shows it (a failing case in `programs/quantpad/tests` is ideal);
- the commit you looked at.

You'll get an answer within 72 hours. Fixes ship with credit unless you'd rather stay anonymous.

## Scope

In scope: the on-chain program (`programs/quantpad`), the signature schemes and their verification, the SDK's key derivation and signing, and the verifiers in `sdk/src/verify.ts` and `tools/verify_coin.py`.

Read [docs/THREAT-MODEL.md](docs/THREAT-MODEL.md) first. It says what the post-quantum claims cover and what they don't (holders' Ed25519 wallets, Solana consensus, the upgrade authority).
