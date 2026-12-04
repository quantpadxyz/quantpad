# Contributing

## Ground rules

- **Byte layouts are a contract.** If you change an account layout, an instruction's data or a signed statement, change the program, the SDK, the Python verifier and [docs/SPEC.md](docs/SPEC.md) in the same pull request.
- **Every change keeps all three implementations in step.** Run the whole loop:

  ```sh
  cd sdk && npm ci && npm run fixtures      # rebuild the lifetime fixture with the SDK
  cd .. && QUANTPAD_SNAPSHOT=1 cargo test  # replay it, refresh the snapshot
  cd sdk && npm test                        # SDK tests, including the verifier on the snapshot
  python3 tools/verify_coin.py --snapshot programs/quantpad/tests/fixtures/snapshot.json
  python3 assets/render.py                  # the images are drawn from the snapshot
  ```

- **No new dependencies in the program** without a reason in the pull request. The program has nine small Solana crates and should stay that way.
- `cargo fmt`, `cargo clippy --all-targets` and `npm run build` must stay clean.

## Commits

Small, focused and written in the imperative ("Verify FORS in its own step"). Explain *why* in the body when it isn't obvious.
