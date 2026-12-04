#!/usr/bin/env python3
"""quantpad — verify a coin with nothing of ours: Python's standard library and any Solana RPC.

Reads the coin's accounts (config, curve, mint, creator identity, seal), rebuilds the launch statement from
what is on-chain (the mint's own Token-2022 metadata, the curve's record of the dev buy, opening time and
quantum seed), and verifies the creator's 7,856-byte SLH-DSA-SHA2-128s signature over it: FIPS 205, written
out here from the standard, sharing no code with the Rust program or the TypeScript SDK.

  python3 tools/verify_coin.py <mint> --program <program id> [--rpc URL] [--cluster mainnet|devnet]
  python3 tools/verify_coin.py --snapshot programs/quantpad/tests/fixtures/snapshot.json

Exit code 0 = verified.
"""
import argparse, base64, hashlib, json, sys, urllib.request

N = 16
K, A, D, HP = 14, 12, 7, 9
WOTS_HASH, WOTS_PK, TREE, FORS_TREE, FORS_ROOTS = 0, 1, 2, 3, 4

B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
def b58encode(b: bytes) -> str:
    x = int.from_bytes(b, "big"); s = ""
    while x: x, r = divmod(x, 58); s = B58[r] + s
    return "1" * (len(b) - len(b.lstrip(b"\0"))) + s
def b58decode(s: str) -> bytes:
    x = 0
    for c in s: x = x * 58 + B58.index(c)
    out = x.to_bytes((x.bit_length() + 7) // 8, "big") if x else b""
    return b"\0" * (len(s) - len(s.lstrip("1"))) + out

# ---- program-derived addresses (the ed25519 on-curve test) ----
P = 2**255 - 19
DD = (-121665 * pow(121666, P - 2, P)) % P
def on_curve(b: bytes) -> bool:
    y = int.from_bytes(b, "little") & ((1 << 255) - 1)
    if y >= P: return False
    u, v = (y * y - 1) % P, (DD * y * y + 1) % P
    x2 = u * pow(v, P - 2, P) % P
    return x2 == 0 or pow(x2, (P - 1) // 2, P) == 1
def find_pda(seeds, program: bytes) -> bytes:
    for bump in range(255, -1, -1):
        h = hashlib.sha256(b"".join(seeds) + bytes([bump]) + program + b"ProgramDerivedAddress").digest()
        if not on_curve(h): return h
    raise ValueError("no PDA")

# ---- FIPS 205, SHA2, security category 1 ----
class Adrs:
    def __init__(s): s.b = bytearray(22)
    def copy(s): a = Adrs(); a.b = bytearray(s.b); return a
    def put(s, at, v): s.b[at:at + 4] = v.to_bytes(4, "big"); return s
    def layer(s, l): s.b[0] = l; return s
    def tree(s, t): s.b[1:9] = t.to_bytes(8, "big"); return s
    def type(s, t): s.b[9] = t; s.b[10:] = bytes(12); return s
    def keypair(s, v): return s.put(10, v)
    def chain(s, v): return s.put(14, v)
    def hash(s, v): return s.put(18, v)
    height = chain
    index = hash
    def get_index(s): return int.from_bytes(s.b[18:22], "big")

def th(seed, a, *m):  # F, H, T_l: Trunc_n(SHA-256(PK.seed ‖ toByte(0, 48) ‖ ADRSc ‖ M))
    return hashlib.sha256(seed + bytes(48) + bytes(a.b) + b"".join(m)).digest()[:N]

def wots_pk_from_sig(seed, a, sig, m):
    d = []
    for byte in m: d += [byte >> 4, byte & 15]
    csum = sum(15 - x for x in d) << 4
    d += [(csum >> 12) & 15, (csum >> 8) & 15, (csum >> 4) & 15]
    kp = int.from_bytes(a.b[10:14], "big")
    a.type(WOTS_HASH).keypair(kp)
    ends = []
    for i in range(35):
        a.chain(i)
        t = sig[i * N:(i + 1) * N]
        for j in range(d[i], 15): t = th(seed, a.hash(j), t)
        ends.append(t)
    return th(seed, a.copy().type(WOTS_PK).keypair(kp), *ends)

def xmss_pk_from_sig(seed, idx, sig, m, a):
    a.type(WOTS_HASH).keypair(idx)
    node = wots_pk_from_sig(seed, a, sig[:35 * N], m)
    a.type(TREE).index(idx)
    for k in range(HP):
        auth = sig[(35 + k) * N:(36 + k) * N]
        a.height(k + 1).index(a.get_index() >> 1)
        node = th(seed, a, node, auth) if (idx >> k) & 1 == 0 else th(seed, a, auth, node)
    return node

def slh_verify(pk: bytes, msg: bytes, sig: bytes, on_step=None) -> bool:
    """SLH-DSA-SHA2-128s verify, pure mode, empty context (FIPS 205 Alg. 19/24)."""
    if len(sig) != 7856 or len(pk) != 32: return False
    seed, root, r = pk[:N], pk[N:], sig[:N]
    inner = hashlib.sha256(r + seed + root + b"\0\0" + msg).digest()
    digest = hashlib.sha256(r + seed + inner + bytes(4)).digest()[:30]          # MGF1-SHA-256, one block
    md = int.from_bytes(digest[:21], "big")
    idx_tree = int.from_bytes(digest[21:28], "big") & ((1 << 54) - 1)
    idx_leaf = int.from_bytes(digest[28:30], "big") & ((1 << HP) - 1)
    indices = [(md >> (168 - A * (i + 1))) & ((1 << A) - 1) for i in range(K)]  # base_2b(md, 12, 14)
    fors = sig[N:N + K * (1 + A) * N]
    a = Adrs().tree(idx_tree).type(FORS_TREE).keypair(idx_leaf)
    roots = []
    for i in range(K):
        at = i * (1 + A) * N
        a.height(0).index(i * (1 << A) + indices[i])
        node = th(seed, a, fors[at:at + N])
        for j in range(A):
            auth = fors[at + N + j * N:at + N + (j + 1) * N]
            a.height(j + 1).index(a.get_index() >> 1)
            node = th(seed, a, node, auth) if (indices[i] >> j) & 1 == 0 else th(seed, a, auth, node)
        roots.append(node)
    node = th(seed, a.copy().type(FORS_ROOTS).keypair(idx_leaf), *roots)
    if on_step: on_step(0, node)
    ht = sig[N + len(fors):]
    for layer in range(D):
        x = Adrs().layer(layer).tree(idx_tree)
        node = xmss_pk_from_sig(seed, idx_leaf, ht[layer * 704:(layer + 1) * 704], node, x)
        idx_leaf, idx_tree = idx_tree & ((1 << HP) - 1), idx_tree >> HP
        if on_step: on_step(layer + 1, node)
    return node == root

# ---- accounts ----
def rpc(url, method, params):
    req = urllib.request.Request(url, json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode(), {"content-type": "application/json"})
    with urllib.request.urlopen(req, timeout=20) as r: j = json.loads(r.read())
    if "error" in j: raise RuntimeError(j["error"])
    return j["result"]

def token_metadata(data: bytes):
    o = 166
    while o + 4 <= len(data):
        t, ln = int.from_bytes(data[o:o + 2], "little"), int.from_bytes(data[o + 2:o + 4], "little")
        v = data[o + 4:o + 4 + ln]
        if t == 19:
            p = 64
            def s():
                nonlocal p
                n = int.from_bytes(v[p:p + 4], "little"); out = v[p + 4:p + 4 + n]; p += 4 + n; return out
            name, symbol, uri = s(), s(), s()
            count = int.from_bytes(v[p:p + 4], "little"); p += 4
            fields = {}
            for _ in range(count):
                k = s().decode(); fields[k] = s().decode()
            return {"update_authority": v[:32], "name": name, "symbol": symbol, "uri": uri, "fields": fields}
        if t == 0: break
        o += 4 + ln
    return None

def u64(b, at): return int.from_bytes(b[at:at + 8], "little")

def verify(get, program: bytes, mint: bytes, cluster: str) -> bool:
    ok = True
    def check(label, good):
        nonlocal ok
        ok &= bool(good)
        print(f"  {'✓' if good else '✗'} {label}")
    curve = get(find_pda([b"curve", mint], program))
    config = get(find_pda([b"config"], program))
    mint_acct = get(mint)
    identity = get(curve[48:80])
    seal = get(curve[112:144])
    md = token_metadata(mint_acct)
    slh_pk = identity[48:80]
    suffix = config[48 + 6:48 + 6 + config[48 + 5]].decode()

    check(f'mint address ends with "{suffix}"', b58encode(mint).endswith(suffix))
    check("mint authority and freeze authority: none", mint_acct[0:4] == bytes(4) and mint_acct[46:50] == bytes(4))
    check("metadata frozen (no update authority)", md is not None and md["update_authority"] == bytes(32))

    open_ts = 0 if curve[11] == 1 else u64(curve, 184)
    tail = open_ts.to_bytes(8, "little", signed=True) + curve[232:264]
    for f in ("name", "symbol", "uri"): tail += bytes([len(md[f])]) + md[f]
    domain = b"quantpad:launch:" + (b"v1" if cluster == "mainnet" else b"d1")
    statement = hashlib.sha256(domain + program + mint + curve[48:80] + curve[336:344] + tail).digest()
    check("statement rebuilt from chain data matches the curve's", statement == curve[200:232])
    check("seal: sealed, for this mint, over this statement", seal[10] == 3 and seal[48:80] == mint and seal[112:144] == statement)
    check("seal key = creator identity's master key", seal[80:112] == slh_pk and find_pda([b"id", slh_pk], program) == curve[48:80])
    check("metadata pq_scheme / pq_root / pq_seal", md["fields"].get("pq_scheme") == "SLH-DSA-SHA2-128s" and md["fields"].get("pq_root") == slh_pk[16:].hex() and md["fields"].get("pq_seal") == statement.hex())
    print("  SLH-DSA: ", end="", flush=True)
    good = slh_verify(slh_pk, statement, seal[176:176 + 7856], lambda i, n: print("FORS" if i == 0 else f"· {i}", end=" ", flush=True))
    print()
    check("SLH-DSA-SHA2-128s signature verifies (FIPS 205)", good)
    return ok

def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("mint", nargs="?")
    ap.add_argument("--program")
    ap.add_argument("--rpc", default="https://api.mainnet-beta.solana.com")
    ap.add_argument("--cluster", default="mainnet", choices=["mainnet", "devnet"])
    ap.add_argument("--snapshot", help="accounts saved by the program-test suite (QUANTPAD_SNAPSHOT=1)")
    a = ap.parse_args()
    if a.snapshot:
        snap = json.load(open(a.snapshot))
        accts = {b58decode(k): bytes.fromhex(v["data"]) for k, v in snap["accounts"].items()}
        get, program, mint = (lambda k: accts[k]), b58decode(snap["program_id"]), b58decode(snap["mint"])
    else:
        if not (a.mint and a.program): ap.error("mint and --program, or --snapshot")
        def get(k):
            v = rpc(a.rpc, "getAccountInfo", [b58encode(k), {"encoding": "base64", "commitment": "confirmed"}])["value"]
            if v is None: raise SystemExit(f"account {b58encode(k)} not found")
            return base64.b64decode(v["data"][0])
        program, mint = b58decode(a.program), b58decode(a.mint)
    ok = verify(get, program, mint, a.cluster)
    print(f"\n{b58encode(mint)}: {'verified' if ok else 'FAILED'}")
    sys.exit(0 if ok else 2)

if __name__ == "__main__":
    main()
