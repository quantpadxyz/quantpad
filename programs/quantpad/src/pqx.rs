//! PQX: the one-time signatures an identity spends day to day (vault payouts, admin actions).
//!
//! One XMSS tree of height 10 (1,024 leaves) of WOTS+ keys, built from FIPS 205's own algorithms and
//! tweakable hash at n = 16 (hash.rs): it is exactly one layer of SLH-DSA's hypertree, used without FORS.
//! A signature is 35 chains + 10 auth nodes = 720 bytes and fits a transaction with room to spare.
//! Each leaf signs once; the program refuses a leaf below the identity's `next_leaf`.
//!
//! What a leaf signs:  Trunc16(SHA-256(domain ‖ program ‖ PK.seed ‖ root ‖ leaf u32 LE ‖ R ‖ action ‖ payload))

use crate::hash::{self, Adrs, N};
use solana_sha256_hasher::hashv;

pub const HEIGHT: usize = 10;
pub const LEAVES: u32 = 1 << HEIGHT;
pub const SIG_BYTES: usize = (35 + HEIGHT) * N; // 720

#[cfg(not(feature = "devnet"))]
pub const DOMAIN: &[u8] = b"quantpad:pqx:v1";
#[cfg(feature = "devnet")]
pub const DOMAIN: &[u8] = b"quantpad:pqx:d1";

/// The root a signature leads to (layer 0, tree 0).
pub fn root_from_sig(pk_seed: &[u8; N], leaf: u32, sig: &[u8; SIG_BYTES], m: &[u8; N]) -> [u8; N] {
    let block = hash::seed_block(pk_seed);
    let mut a = Adrs::default();
    hash::xmss_pk_from_sig(&block, leaf, sig, HEIGHT, m, &mut a)
}

/// The 16-byte message a leaf signs for one action.
pub fn digest(program_id: &[u8; 32], pk_seed: &[u8; N], root: &[u8; N], leaf: u32, r: &[u8; N], action: u8, payload: &[&[u8]]) -> [u8; N] {
    let leaf_le = leaf.to_le_bytes();
    let act = [action];
    let mut parts: [&[u8]; 11] = [DOMAIN, program_id, pk_seed, root, &leaf_le, r, &act, &[], &[], &[], &[]];
    let n = payload.len().min(4);
    parts[7..7 + n].copy_from_slice(&payload[..n]);
    let mut out = [0u8; N];
    out.copy_from_slice(&hashv(&parts[..7 + n]).to_bytes()[..N]);
    out
}
