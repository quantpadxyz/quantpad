//! SLH-DSA-SHA2-128s verification (FIPS 205, "pure" mode with an empty context), in steps.
//!
//! The signature is 7,856 bytes: too big for one transaction, so it is written into a stage account first
//! (stage.rs) and verified there: `begin` hashes the message and checks the 14 FORS trees, then `layer`
//! climbs one of the 7 hypertree layers per call (each ≤ 545 SHA-256 calls). After layer 6 the node must
//! equal PK.root.
//!
//! Parameters (FIPS 205 Table 2): n = 16, h = 63, d = 7, h' = 9, a = 12, k = 14, lg w = 4, m = 30.

use crate::hash::{self, Adrs, FORS_ROOTS, FORS_TREE, N};
use solana_sha256_hasher::hashv;

pub const SIG_BYTES: usize = 7856;
pub const PK_BYTES: usize = 32;
pub const D: usize = 7;
pub const HP: usize = 9;
pub const A: usize = 12;
pub const K: usize = 14;
pub const M: usize = 30;
const FORS_BYTES: usize = K * (1 + A) * N; // 2,912
const XMSS_BYTES: usize = (35 + HP) * N; // 704

/// Where a verification stands between steps.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Progress {
    pub node: [u8; N],
    pub idx_tree: u64,
    pub idx_leaf: u32,
    /// hypertree layers done (0..=7)
    pub layer: u8,
}

/// MGF1-SHA-256(seed, 30)
fn mgf1_30(parts: &[&[u8]]) -> [u8; M] {
    let mut out = [0u8; M];
    let ctr = [0u8; 4];
    let mut v: [&[u8]; 6] = [&[]; 6];
    let n = parts.len().min(5);
    v[..n].copy_from_slice(&parts[..n]);
    v[n] = &ctr;
    let blk = hashv(&v[..n + 1]).to_bytes();
    out.copy_from_slice(&blk[..M]);
    out
}

/// H_msg (SHA2, category 1): MGF1-SHA-256(R ‖ PK.seed ‖ SHA-256(R ‖ PK.seed ‖ PK.root ‖ M'), 30),
/// with M' = 0x00 ‖ 0x00 ‖ msg (pure SLH-DSA, empty context).
pub fn h_msg(r: &[u8], pk: &[u8; PK_BYTES], msg: &[u8]) -> [u8; M] {
    let prefix = [0u8, 0u8];
    let inner = hashv(&[r, &pk[..N], &pk[N..], &prefix, msg]).to_bytes();
    mgf1_30(&[r, &pk[..N], &inner])
}

fn be(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0u64, |acc, b| (acc << 8) | *b as u64)
}

/// FORS indices: base_2b(md, 12, 14)
fn fors_indices(md: &[u8]) -> [u32; K] {
    let mut out = [0u32; K];
    let (mut inp, mut bits, mut total) = (0usize, 0u32, 0u32);
    for o in out.iter_mut() {
        while bits < A as u32 {
            total = (total << 8) | md[inp] as u32;
            inp += 1;
            bits += 8;
        }
        bits -= A as u32;
        *o = (total >> bits) & ((1 << A) - 1);
        total &= (1 << bits) - 1;
    }
    out
}

/// Step 1: the message digest, the tree/leaf indices, and the 14 FORS trees → the FORS public key.
pub fn begin(pk: &[u8; PK_BYTES], msg: &[u8], sig: &[u8]) -> Progress {
    let pk_seed: [u8; N] = pk[..N].try_into().unwrap();
    let block = hash::seed_block(&pk_seed);
    let r = &sig[..N];
    let digest = h_msg(r, pk, msg);
    let md = &digest[..21];
    let idx_tree = be(&digest[21..28]) & ((1u64 << 54) - 1);
    let idx_leaf = (be(&digest[28..30]) & ((1 << HP) - 1)) as u32;

    let fors = &sig[N..N + FORS_BYTES];
    let indices = fors_indices(md);
    let mut a = Adrs::default();
    a.set_tree(idx_tree);
    a.set_type(FORS_TREE);
    a.set_key_pair(idx_leaf);
    let mut roots = [0u8; K * N];
    for i in 0..K {
        let at = i * (1 + A) * N;
        a.set_tree_height(0);
        a.set_tree_index((i as u32) * (1 << A) + indices[i]);
        let mut node = hash::f(&block, &a, &fors[at..at + N]);
        for j in 0..A {
            let auth = &fors[at + N + j * N..at + N + (j + 1) * N];
            a.set_tree_height(j as u32 + 1);
            let ti = a.tree_index();
            a.set_tree_index(ti >> 1);
            node = if (indices[i] >> j) & 1 == 0 { hash::h(&block, &a, &node, auth) } else { hash::h(&block, &a, auth, &node) };
        }
        roots[i * N..(i + 1) * N].copy_from_slice(&node);
    }
    let mut ra = a;
    ra.set_type(FORS_ROOTS);
    ra.set_key_pair(idx_leaf);
    Progress { node: hash::f(&block, &ra, &roots), idx_tree, idx_leaf, layer: 0 }
}

/// Step 2..8: one hypertree layer (xmss_pkFromSig at layer `p.layer`), then the indices move up.
pub fn layer(pk: &[u8; PK_BYTES], sig: &[u8], p: Progress) -> Progress {
    let pk_seed: [u8; N] = pk[..N].try_into().unwrap();
    let block = hash::seed_block(&pk_seed);
    let j = p.layer as usize;
    let at = N + FORS_BYTES + j * XMSS_BYTES;
    let mut a = Adrs::default();
    a.set_layer(j as u32);
    a.set_tree(p.idx_tree);
    let node = hash::xmss_pk_from_sig(&block, p.idx_leaf, &sig[at..at + XMSS_BYTES], HP, &p.node, &mut a);
    Progress { node, idx_leaf: (p.idx_tree & ((1 << HP) - 1)) as u32, idx_tree: p.idx_tree >> HP, layer: p.layer + 1 }
}

/// Is a finished verification the public key's root?
pub fn done(pk: &[u8; PK_BYTES], p: &Progress) -> bool {
    p.layer as usize == D && hash::same(&p.node, &pk[N..])
}

/// The whole verification in one go (tests and off-chain use).
pub fn verify(pk: &[u8; PK_BYTES], msg: &[u8], sig: &[u8]) -> bool {
    if sig.len() != SIG_BYTES {
        return false;
    }
    let mut p = begin(pk, msg, sig);
    for _ in 0..D {
        p = layer(pk, sig, p);
    }
    done(pk, &p)
}
