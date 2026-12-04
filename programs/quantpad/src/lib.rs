//! quantpad — a post-quantum launchpad on Solana.
//!
//! Coins are launched on a bonding curve and migrate to a Raydium CPMM pool when the curve completes. What
//! makes it post-quantum is who may act: every identity is a pair of hash-based keys, and no Ed25519 key
//! can launch for it, rotate it, or move what its vault holds.
//!
//! * The **master key** is SLH-DSA-SHA2-128s (FIPS 205). It signs registration, rotation and every launch.
//!   Its 7,856-byte signatures are written to a stage account and verified on-chain in steps (slh.rs).
//!   A launch's stage stays on-chain for good as the coin's seal.
//! * The **PQX tree** (pqx.rs) is 1,024 one-time WOTS+ keys under one root. A leaf signs one vault payout
//!   or admin action, in a single transaction.
//!
//! The wallet that pays for a transaction only pays: it has no power over an identity, its vault, or a coin.
//!
//! | tag | instruction    | authorized by                   |
//! |-----|----------------|---------------------------------|
//! | 0   | init_config    | the program's upgrade authority |
//! | 1   | stage_open     | anyone (the stage's owner pays) |
//! | 2   | stage_write    | the stage's owner               |
//! | 3   | stage_verify   | anyone                          |
//! | 4   | stage_close    | the stage's owner               |
//! | 5   | register       | SLH-DSA master key (stage)      |
//! | 6   | rotate         | SLH-DSA master key (stage)      |
//! | 7   | create_coin    | SLH-DSA master key (stage)      |
//! | 8   | buy            | anyone                          |
//! | 9   | sell           | anyone                          |
//! | 10  | migrate        | anyone, once the curve is done  |
//! | 11  | send_sol       | PQX leaf                        |
//! | 12  | send_token     | PQX leaf                        |
//! | 13  | set_config     | PQX leaf of the admin identity  |
//! | 14  | withdraw_fees  | PQX leaf of the admin identity  |

pub mod cpi;
pub mod curve;
pub mod hash;
pub mod pqx;
pub mod processor;
pub mod raydium;
pub mod slh;
pub mod state;

use solana_account_info::AccountInfo;
use solana_program_error::{ProgramError, ProgramResult};
use solana_pubkey::Pubkey;
use solana_sha256_hasher::hashv;
use solana_sysvar::rent::Rent;

#[cfg(not(feature = "no-entrypoint"))]
solana_program_entrypoint::entrypoint!(process_instruction);

pub mod ix {
    pub const INIT_CONFIG: u8 = 0;
    pub const STAGE_OPEN: u8 = 1;
    pub const STAGE_WRITE: u8 = 2;
    pub const STAGE_VERIFY: u8 = 3;
    pub const STAGE_CLOSE: u8 = 4;
    pub const REGISTER: u8 = 5;
    pub const ROTATE: u8 = 6;
    pub const CREATE_COIN: u8 = 7;
    pub const BUY: u8 = 8;
    pub const SELL: u8 = 9;
    pub const MIGRATE: u8 = 10;
    pub const SEND_SOL: u8 = 11;
    pub const SEND_TOKEN: u8 = 12;
    pub const SET_CONFIG: u8 = 13;
    pub const WITHDRAW_FEES: u8 = 14;
}

/// Custom errors (ProgramError::Custom)
pub mod error {
    pub const BAD_SIGNATURE: u32 = 0x5100;
    pub const LEAF_USED: u32 = 0x5101;
    pub const LEAF_RANGE: u32 = 0x5102;
    pub const BAD_VAULT: u32 = 0x5103;
    pub const BAD_PDA: u32 = 0x5104;
    pub const VAULT_MINIMUM: u32 = 0x5105;
    pub const BAD_TOKEN_PROGRAM: u32 = 0x5106;
    pub const BAD_DATA: u32 = 0x5107;
    pub const BAD_PARAMS: u32 = 0x5108;
    pub const BAD_STAGE: u32 = 0x5109;
    pub const STAGE_STATE: u32 = 0x510a;
    pub const BAD_MESSAGE: u32 = 0x510b;
    pub const BAD_SUFFIX: u32 = 0x510c;
    pub const PAUSED: u32 = 0x510d;
    pub const NOT_OPEN: u32 = 0x510e;
    pub const NOT_TRADING: u32 = 0x510f;
    pub const SLIPPAGE: u32 = 0x5110;
    pub const NOT_COMPLETE: u32 = 0x5111;
    pub const BAD_RAYDIUM: u32 = 0x5112;
    pub const BAD_OPEN_TS: u32 = 0x5113;
    pub const BAD_METADATA: u32 = 0x5114;
    pub const NOT_AUTHORITY: u32 = 0x5115;
    pub const MATH: u32 = 0x5116;
}

pub const fn custom(e: u32) -> ProgramError {
    ProgramError::Custom(e)
}

/// What the SLH-DSA master key signs: 32-byte statements under these domains.
pub mod domain {
    #[cfg(not(feature = "devnet"))]
    pub const REGISTER: &[u8] = b"quantpad:register:v1";
    #[cfg(not(feature = "devnet"))]
    pub const ROTATE: &[u8] = b"quantpad:rotate:v1";
    #[cfg(not(feature = "devnet"))]
    pub const LAUNCH: &[u8] = b"quantpad:launch:v1";
    #[cfg(feature = "devnet")]
    pub const REGISTER: &[u8] = b"quantpad:register:d1";
    #[cfg(feature = "devnet")]
    pub const ROTATE: &[u8] = b"quantpad:rotate:d1";
    #[cfg(feature = "devnet")]
    pub const LAUNCH: &[u8] = b"quantpad:launch:d1";
}

/// SHA-256 of a domain and its parts.
pub fn statement(domain: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut v: [&[u8]; 12] = [&[]; 12];
    v[0] = domain;
    let n = parts.len().min(11);
    v[1..1 + n].copy_from_slice(&parts[..n]);
    hashv(&v[..1 + n]).to_bytes()
}

pub fn rent() -> Result<Rent, ProgramError> {
    #[cfg(target_os = "solana")]
    {
        <Rent as solana_sysvar::Sysvar>::get()
    }
    // native tests: the runtime applies its own rent to what we create; the default is never lower
    #[cfg(not(target_os = "solana"))]
    {
        Ok(Rent::default())
    }
}

/// (slot, unix timestamp)
pub fn clock() -> (u64, i64) {
    match <solana_sysvar::clock::Clock as solana_sysvar::Sysvar>::get() {
        Ok(c) => (c.slot, c.unix_timestamp),
        Err(_) => (0, 0),
    }
}

/// Check that `acct` is the PDA of `seeds` + `bump`.
pub fn check_pda(program_id: &Pubkey, acct: &Pubkey, seeds: &[&[u8]], bump: u8) -> ProgramResult {
    let mut all: [&[u8]; 4] = [&[]; 4];
    all[..seeds.len()].copy_from_slice(seeds);
    let b = [bump];
    all[seeds.len()] = &b;
    match Pubkey::create_program_address(&all[..seeds.len() + 1], program_id) {
        Ok(k) if k == *acct => Ok(()),
        _ => Err(custom(error::BAD_PDA)),
    }
}

pub fn process_instruction(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    use processor::*;
    let (&tag, rest) = data.split_first().ok_or(custom(error::BAD_DATA))?;
    match tag {
        ix::INIT_CONFIG => admin::init_config(program_id, accounts, rest),
        ix::STAGE_OPEN => staging::open(program_id, accounts, rest),
        ix::STAGE_WRITE => staging::write(program_id, accounts, rest),
        ix::STAGE_VERIFY => staging::verify(program_id, accounts, rest),
        ix::STAGE_CLOSE => staging::close(program_id, accounts, rest),
        ix::REGISTER => identities::register(program_id, accounts, rest),
        ix::ROTATE => identities::rotate(program_id, accounts, rest),
        ix::CREATE_COIN => coin::create_coin(program_id, accounts, rest),
        ix::BUY => trade::buy(program_id, accounts, rest),
        ix::SELL => trade::sell(program_id, accounts, rest),
        ix::MIGRATE => migrate::migrate(program_id, accounts, rest),
        ix::SEND_SOL => identities::send_sol(program_id, accounts, rest),
        ix::SEND_TOKEN => identities::send_token(program_id, accounts, rest),
        ix::SET_CONFIG => admin::set_config(program_id, accounts, rest),
        ix::WITHDRAW_FEES => admin::withdraw_fees(program_id, accounts, rest),
        _ => Err(ProgramError::InvalidInstructionData),
    }
}
