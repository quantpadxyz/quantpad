//! The tweakable hash functions of FIPS 205 (SLH-DSA), SHA2 at security category 1 (n = 16), shared by
//! the SLH-DSA verifier (slh.rs) and PQX (pqx.rs). Every call goes through the `sol_sha256` syscall.
//!
//!   F, H, T_l, PRF = Trunc16(SHA-256(PK.seed ‖ toByte(0, 48) ‖ ADRSc ‖ M))        FIPS 205 §11.2.1

use solana_sha256_hasher::hashv;

pub const N: usize = 16;

pub const WOTS_HASH: u8 = 0;
pub const WOTS_PK: u8 = 1;
pub const TREE: u8 = 2;
pub const FORS_TREE: u8 = 3;
pub const FORS_ROOTS: u8 = 4;

/// ADRS in its compressed form (ADRSc, 22 bytes): layer ‖ tree address[8] ‖ type ‖ word1 ‖ word2 ‖ word3.
#[derive(Clone, Copy, Default)]
pub struct Adrs(pub [u8; 22]);

impl Adrs {
    #[inline(always)]
    pub fn set_layer(&mut self, l: u32) {
        self.0[0] = l as u8;
    }
    #[inline(always)]
    pub fn set_tree(&mut self, t: u64) {
        self.0[1..9].copy_from_slice(&t.to_be_bytes());
    }
    /// setTypeAndClear: the type, and the three words zeroed (layer and tree are kept)
    #[inline(always)]
    pub fn set_type(&mut self, t: u8) {
        self.0[9] = t;
        self.0[10..].fill(0);
    }
    #[inline(always)]
    fn put(&mut self, at: usize, v: u32) {
        self.0[at..at + 4].copy_from_slice(&v.to_be_bytes());
    }
    #[inline(always)]
    pub fn set_key_pair(&mut self, v: u32) {
        self.put(10, v)
    }
    #[inline(always)]
    pub fn key_pair(&self) -> u32 {
        u32::from_be_bytes([self.0[10], self.0[11], self.0[12], self.0[13]])
    }
    #[inline(always)]
    pub fn set_chain(&mut self, v: u32) {
        self.put(14, v)
    }
    #[inline(always)]
    pub fn set_hash(&mut self, v: u32) {
        self.put(18, v)
    }
    #[inline(always)]
    pub fn set_tree_height(&mut self, v: u32) {
        self.put(14, v)
    }
    #[inline(always)]
    pub fn set_tree_index(&mut self, v: u32) {
        self.put(18, v)
    }
    #[inline(always)]
    pub fn tree_index(&self) -> u32 {
        u32::from_be_bytes([self.0[18], self.0[19], self.0[20], self.0[21]])
    }
}

/// PK.seed ‖ toByte(0, 48): the first block of every tweakable hash.
#[inline(always)]
pub fn seed_block(pk_seed: &[u8; N]) -> [u8; 64] {
    let mut b = [0u8; 64];
    b[..N].copy_from_slice(pk_seed);
    b
}

#[inline(always)]
fn trunc(h: [u8; 32]) -> [u8; N] {
    let mut out = [0u8; N];
    out.copy_from_slice(&h[..N]);
    out
}

/// F / PRF / T_l over one message part
#[inline(always)]
pub fn f(block: &[u8; 64], a: &Adrs, m: &[u8]) -> [u8; N] {
    trunc(hashv(&[block, &a.0, m]).to_bytes())
}

/// H over two parts
#[inline(always)]
pub fn h(block: &[u8; 64], a: &Adrs, l: &[u8], r: &[u8]) -> [u8; N] {
    trunc(hashv(&[block, &a.0, l, r]).to_bytes())
}

/// base_2b(M, 4, 32) and the WOTS+ checksum: 35 base-16 digits (len1 = 32, len2 = 3, w = 16).
pub fn wots_digits(m: &[u8; N]) -> [u8; 35] {
    let mut d = [0u8; 35];
    let mut csum: u32 = 0;
    for i in 0..32 {
        let v = if i % 2 == 0 { m[i / 2] >> 4 } else { m[i / 2] & 15 };
        d[i] = v;
        csum += (15 - v) as u32;
    }
    csum <<= 4;
    d[32] = ((csum >> 12) & 15) as u8;
    d[33] = ((csum >> 8) & 15) as u8;
    d[34] = ((csum >> 4) & 15) as u8;
    d
}

/// wots_pkFromSig (FIPS 205 Alg. 8). `a` carries layer, tree and key pair; its type is set here.
pub fn wots_pk_from_sig(block: &[u8; 64], a: &mut Adrs, sig: &[u8], m: &[u8; N]) -> [u8; N] {
    let d = wots_digits(m);
    let kp = a.key_pair();
    a.set_type(WOTS_HASH);
    a.set_key_pair(kp);
    let mut ends = [0u8; 35 * N];
    for i in 0..35 {
        a.set_chain(i as u32);
        let mut tmp = [0u8; N];
        tmp.copy_from_slice(&sig[i * N..i * N + N]);
        for j in d[i]..15 {
            a.set_hash(j as u32);
            tmp = f(block, a, &tmp);
        }
        ends[i * N..i * N + N].copy_from_slice(&tmp);
    }
    let mut pk = *a;
    pk.set_type(WOTS_PK);
    pk.set_key_pair(kp);
    f(block, &pk, &ends)
}

/// xmss_pkFromSig (FIPS 205 Alg. 11): the root a WOTS+ signature and its authentication path lead to.
/// `sig` = 35 × 16 WOTS+ bytes ‖ height × 16 auth path; `a` carries layer and tree.
pub fn xmss_pk_from_sig(block: &[u8; 64], idx: u32, sig: &[u8], height: usize, m: &[u8; N], a: &mut Adrs) -> [u8; N] {
    a.set_type(WOTS_HASH);
    a.set_key_pair(idx);
    let mut node = wots_pk_from_sig(block, a, &sig[..35 * N], m);
    a.set_type(TREE);
    a.set_tree_index(idx);
    for k in 0..height {
        let auth = &sig[35 * N + k * N..35 * N + (k + 1) * N];
        a.set_tree_height(k as u32 + 1);
        let i = a.tree_index();
        a.set_tree_index(i >> 1);
        node = if (idx >> k) & 1 == 0 { h(block, a, &node, auth) } else { h(block, a, auth, &node) };
    }
    node
}

/// Constant-time equality.
pub fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut d = 0u8;
    for i in 0..a.len() {
        d |= a[i] ^ b[i];
    }
    d == 0
}
