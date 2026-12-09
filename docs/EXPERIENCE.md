# Experience: ideas for the site

There is no site in this repository yet. These are the screens it should have, each built on data the program already exposes and the SDK already reads. Nothing here needs a backend that holds keys.

### 1. The seal as the coin's cover

A coin's 7,856-byte signature drawn as a matrix, one square per byte, banded by FORS and the seven hypertree layers (`assets/bytes.png`). Every coin's seal is unique and comes straight from its seal account (`decodeStage(…).signature`). `fig_bytes()` in `assets/render.py` is the reference drawing.

### 2. The verify ritual

Press "Verify" and watch the real check happen. The 35 hash chains of each layer climb to that layer's root, layer after layer, and the seal lights up when the last node equals `PK.root`. `slhSteps(pk, statement, signature)` yields the eight real intermediate nodes. Slow the animation down for effect, but never fake it, and let impatient people skip.

### 3. Q-Vault share

"37% of supply in Q-Vaults · 63% open for Q-Day", live from `shield()`, plus a leaderboard of coins by vaulted share. Creators who keep their dev buy in the vault rank higher, and this is the first number a holder should read.

### 4. Quantum start

Before trading opens (`open_ts`), show the creator's quantum seed: the bits from a quantum processor run and the job id. The seed's hash is the `quantum_seed` metadata field, so anyone can check it against the job's published output. A countdown to `open_ts` follows.

### 5. The creator's key tree

The identity's 1,024 one-time PQX leaves as a tree. Leaves below `next_leaf` are dimmed, and the current generation is shown, along with how many leaves are left before a rotation.

### 6. 64 bytes vs 7,856 bytes

A wallet's Ed25519 signature next to this coin's SLH-DSA signature, to scale, one square per byte (`assets/bytes.png`), with one line on why: *security from SHA-256 alone, not from a curve a quantum computer can solve.*

### Visual language

The repository sets it: black, white and one signal colour (#8EF0CF), no gradients and no boxes. Headlines are dot matrix sampled from Geist; numbers use the 5×7 dot-matrix font in `assets/pixfont.py`; labels are Geist Mono. The double-slit field (waves, a barrier with two slits, single hits building the fringes) is the brand's moving picture. Tokens are at the top of `assets/render.py`.

### Ground rules

- Every number comes from chain data. Anything simulated is labelled.
- The browser never holds a phrase longer than it takes to sign. The SDK signs locally and nothing is sent anywhere but the RPC.
- Mobile first: most visitors arrive from a link on X.
