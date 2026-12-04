//! Account layouts: fixed offsets, little-endian, no serialization framework. Every account starts with an
//! 8-byte discriminator and a version byte.
//!
//! | account  | address                              | size  | owner     |
//! |----------|--------------------------------------|-------|-----------|
//! | Config   | PDA ["config"]                       | 256   | quantpad |
//! | Identity | PDA ["id", slh_pk]                   | 192   | quantpad |
//! | Vault    | PDA ["vault", identity]              | 0     | system    |
//! | Stage    | PDA ["stage", owner, key]            | 8,032 | quantpad |
//! | Curve    | PDA ["curve", mint]                  | 352   | quantpad |
//! | Fees     | PDA ["fees"]                         | 0     | system    |
//! | Migrator | PDA ["migrator"]                     | 0     | system    |

use solana_program_error::ProgramError;

pub const VERSION: u8 = 1;

pub const SEED_CONFIG: &[u8] = b"config";
pub const SEED_IDENTITY: &[u8] = b"id";
pub const SEED_VAULT: &[u8] = b"vault";
pub const SEED_STAGE: &[u8] = b"stage";
pub const SEED_CURVE: &[u8] = b"curve";
pub const SEED_FEES: &[u8] = b"fees";
pub const SEED_MIGRATOR: &[u8] = b"migrator";

#[inline(always)]
pub fn rd_u16(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}
#[inline(always)]
pub fn rd_u32(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}
#[inline(always)]
pub fn rd_u64(d: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(d[at..at + 8].try_into().unwrap())
}
#[inline(always)]
pub fn rd_i64(d: &[u8], at: usize) -> i64 {
    i64::from_le_bytes(d[at..at + 8].try_into().unwrap())
}
#[inline(always)]
pub fn rd<const L: usize>(d: &[u8], at: usize) -> [u8; L] {
    d[at..at + L].try_into().unwrap()
}
#[inline(always)]
pub fn wr(d: &mut [u8], at: usize, v: &[u8]) {
    d[at..at + v.len()].copy_from_slice(v);
}

/// Check an account's discriminator, version and size.
pub fn check(d: &[u8], disc: &[u8; 8], size: usize) -> Result<(), ProgramError> {
    if d.len() != size || &d[..8] != disc || d[8] != VERSION {
        return Err(ProgramError::InvalidAccountData);
    }
    Ok(())
}

/// Start a new account: zeroed, discriminator, version.
pub fn start(d: &mut [u8], disc: &[u8; 8]) {
    d.fill(0);
    d[..8].copy_from_slice(disc);
    d[8] = VERSION;
}

/// Config: the launchpad's parameters, one per deployment.
pub mod config {
    pub const DISC: &[u8; 8] = b"qp:confg";
    pub const SIZE: usize = 256;
    pub const BUMP: usize = 9;
    pub const FEES_BUMP: usize = 10;
    pub const MIGRATOR_BUMP: usize = 11;
    /// the identity whose PQX keys sign set_config and withdraw_fees
    pub const ADMIN: usize = 16;
    /// ConfigParams, verbatim (see params.rs)
    pub const PARAMS: usize = 48;
    pub const LAUNCHES: usize = 160;
    pub const MIGRATIONS: usize = 168;
}

/// Identity: a post-quantum signer. Its SLH-DSA master key (FIPS 205) signs registration, key rotation and
/// every launch; its current PQX tree (1,024 one-time leaves) signs vault spending and admin actions.
pub mod identity {
    pub const DISC: &[u8; 8] = b"qp:ident";
    pub const SIZE: usize = 192;
    pub const HEIGHT: usize = 9;
    pub const BUMP: usize = 10;
    pub const VAULT_BUMP: usize = 11;
    /// every PQX leaf below this one has signed already and is refused
    pub const NEXT_LEAF: usize = 12;
    pub const PQX_SEED: usize = 16;
    pub const PQX_ROOT: usize = 32;
    /// SLH-DSA-SHA2-128s public key: PK.seed ‖ PK.root
    pub const SLH_PK: usize = 48;
    /// the wallet that paid for registration (for display; it has no power over anything)
    pub const REGISTRANT: usize = 80;
    pub const CREATED_SLOT: usize = 112;
    pub const LAUNCHES: usize = 120;
    /// how many times the PQX tree has been rotated
    pub const GENERATION: usize = 124;
}

/// Stage: an SLH-DSA signature (7,856 bytes) being written and verified, in steps.
/// A stage used for a launch becomes that coin's permanent seal; any other stage is closed after use.
pub mod stage {
    pub const DISC: &[u8; 8] = b"qp:stage";
    pub const HEADER: usize = 176;
    pub const SIZE: usize = HEADER + crate::slh::SIG_BYTES; // 8,032
    pub const BUMP: usize = 9;
    pub const STATE: usize = 10;
    pub const LAYER: usize = 11;
    pub const IDX_LEAF: usize = 12;
    pub const OWNER: usize = 16;
    /// what the stage is for (a launch's mint, or any 32 bytes the owner picks)
    pub const KEY: usize = 48;
    pub const SLH_PK: usize = 80;
    /// the 32-byte message the signature signs (pure SLH-DSA, empty context)
    pub const MSG: usize = 112;
    pub const NODE: usize = 144;
    pub const IDX_TREE: usize = 160;
    pub const SIG: usize = HEADER;

    pub const WRITING: u8 = 0;
    pub const VERIFYING: u8 = 1;
    pub const VERIFIED: u8 = 2;
    /// verified and bound to a coin, for good
    pub const SEALED: u8 = 3;
}

/// Curve: one coin's bonding curve. It holds the SOL reserve as its own lamports.
pub mod curve {
    pub const DISC: &[u8; 8] = b"qp:curve";
    pub const SIZE: usize = 352;
    pub const BUMP: usize = 9;
    pub const STATUS: usize = 10;
    /// 1 if the creator signed open_ts = 0 ("open at launch"); OPEN_TS then holds the launch time
    pub const OPEN_NOW: usize = 11;
    pub const MINT: usize = 16;
    pub const IDENTITY: usize = 48;
    /// the creator's vault (PDA ["vault", identity]): creator fees and the dev buy go here
    pub const VAULT: usize = 80;
    /// the stage holding the launch signature
    pub const SEAL: usize = 112;
    pub const VIRTUAL_SOL: usize = 144;
    pub const VIRTUAL_TOKEN: usize = 152;
    pub const REAL_SOL: usize = 160;
    pub const REAL_TOKEN: usize = 168;
    pub const SUPPLY: usize = 176;
    pub const OPEN_TS: usize = 184;
    pub const CREATED_SLOT: usize = 192;
    pub const STATEMENT: usize = 200;
    pub const QUANTUM_SEED: usize = 232;
    /// the Raydium CPMM pool, once migrated
    pub const POOL: usize = 264;
    pub const COMPLETE_SLOT: usize = 296;
    /// the curve's own token account (its associated token account), where unsold supply sits
    pub const TOKEN_ACCOUNT: usize = 304;
    /// lamports the creator spent at launch (signed in the statement)
    pub const DEV_BUY: usize = 336;

    pub const TRADING: u8 = 0;
    pub const COMPLETE: u8 = 1;
    pub const MIGRATED: u8 = 2;
}
