//! create_coin: a Token-2022 mint with its metadata inside, attested by the creator's SLH-DSA master key.
//!
//! What anyone sees in a wallet or an explorer, and can check without trusting us:
//! * the mint address ends with the launchpad's suffix ("…Qday" on mainnet), checked here, not by a UI;
//! * mint authority and freeze authority: none. The whole supply is minted once, to the curve;
//! * metadata update authority: none. Name, symbol, uri and the fields below never change;
//! * metadata fields `pq_scheme`, `pq_root` (the creator's SLH-DSA PK.root), `pq_seal` (the statement the
//!   master key signed) and `quantum_seed` (the creator's published randomness, e.g. an IBM Quantum job's
//!   output hash);
//! * the 7,856-byte signature itself, kept for good in the stage account the curve points to.

use super::trade::Market;
use super::*;
use crate::cpi::{self, ATA_PROGRAM, SYSTEM_PROGRAM, TOKEN_2022_PROGRAM};
use crate::curve::{self as math, DECIMALS};
use crate::{domain, statement};
use solana_msg::msg;

pub const PQ_SCHEME: &[u8] = b"SLH-DSA-SHA2-128s";
pub const MAX_NAME: usize = 32;
pub const MAX_SYMBOL: usize = 10;
pub const MAX_URI: usize = 200;

/// Mint size before the metadata: base mint (82) + padding (83) + account type (1) + metadata pointer (68).
pub const MINT_BASE_SIZE: usize = 234;

/// Mint size once the metadata is in: + TLV header (4) + update authority and mint (64) + three strings
/// (4 + len each) + the additional fields (4 + Σ (4 + key + 4 + value)).
pub fn mint_final_size(name: usize, symbol: usize, uri: usize) -> usize {
    let fields = (4 + 9 + 4 + PQ_SCHEME.len()) + (4 + 7 + 4 + 32) + (4 + 7 + 4 + 64) + (4 + 12 + 4 + 64);
    MINT_BASE_SIZE + 4 + 64 + 12 + name + symbol + uri + 4 + fields
}

/// What the master key signs for a launch: the mint, the identity, the dev buy, the opening time, the
/// quantum seed and the metadata strings exactly as they are in the instruction.
pub fn launch_message(program_id: &Pubkey, mint: &Pubkey, identity: &Pubkey, dev_buy: u64, tail: &[u8]) -> [u8; 32] {
    statement(domain::LAUNCH, &[program_id.as_ref(), mint.as_ref(), identity.as_ref(), &dev_buy.to_le_bytes(), tail])
}

struct Strings<'d> {
    name: &'d [u8],
    symbol: &'d [u8],
    uri: &'d [u8],
}

fn strings(d: &[u8]) -> Result<Strings<'_>, ProgramError> {
    let bad = || custom(BAD_METADATA);
    let mut at = 0usize;
    let mut take = |max: usize, min: usize| -> Result<&[u8], ProgramError> {
        let n = *d.get(at).ok_or_else(bad)? as usize;
        let s = d.get(at + 1..at + 1 + n).ok_or_else(bad)?;
        if n < min || n > max || s.iter().any(|c| *c < 0x20 || *c == 0x7f) || core::str::from_utf8(s).is_err() {
            return Err(bad());
        }
        at += 1 + n;
        Ok(s)
    };
    let name = take(MAX_NAME, 1)?;
    let symbol = take(MAX_SYMBOL, 1)?;
    let uri = take(MAX_URI, 0)?;
    if at != d.len() {
        return Err(bad());
    }
    Ok(Strings { name, symbol, uri })
}

/// 7 create_coin — data: dev_buy u64 ‖ min_dev_tokens u64 ‖ open_ts i64 ‖ quantum_seed [32] ‖
///                       name_len u8 ‖ name ‖ symbol_len u8 ‖ symbol ‖ uri_len u8 ‖ uri
/// accounts: payer (signer, writable) · config (writable) · identity (writable) · stage (writable; verified,
///           owned by payer, key = mint) · mint (signer, writable) · curve PDA ["curve", mint] (writable) ·
///           curve's token account (writable) · creator vault (writable) · vault's token account (writable) ·
///           fees (writable) · Token-2022 · associated token program · system program
/// open_ts 0 opens trading now; otherwise trading opens at open_ts (within max_open_delay).
pub fn create_coin(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [payer, config_acct, identity_acct, stage_acct, mint, curve_acct, curve_ata, vault, vault_ata, fees, token_program, ata_program, system, ..] = accounts else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };
    if !payer.is_signer || !mint.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if *token_program.key != TOKEN_2022_PROGRAM || *ata_program.key != ATA_PROGRAM || *system.key != SYSTEM_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    if data.len() < 56 {
        return Err(custom(BAD_DATA));
    }
    let dev_buy = rd_u64(data, 0);
    let min_dev = rd_u64(data, 8);
    let signed_open_ts = rd_i64(data, 16);
    let mut open_ts = signed_open_ts;
    let quantum_seed: [u8; 32] = rd(data, 24);
    let s = strings(&data[56..])?;
    let (slot, now) = crate::clock();

    // the launchpad
    let (p, fees_bump) = {
        let cfg = config_of(program_id, config_acct)?;
        (params_of(&cfg)?, cfg[config::FEES_BUMP])
    };
    if p.paused {
        return Err(custom(PAUSED));
    }
    crate::check_pda(program_id, fees.key, &[SEED_FEES], fees_bump)?;
    if !math::has_suffix(&mint.key.to_bytes(), &p.suffix[..p.suffix_len as usize]) {
        return Err(custom(BAD_SUFFIX));
    }
    if open_ts == 0 {
        open_ts = now;
    }
    if open_ts < now || open_ts > now + p.max_open_delay {
        return Err(custom(BAD_OPEN_TS));
    }

    // the creator: its master key signed this exact launch
    let slh_pk: [u8; 32] = {
        let id = data_of(program_id, identity_acct, identity::DISC, identity::SIZE)?;
        check_vault(program_id, identity_acct.key, &id, vault.key)?;
        rd(&id, identity::SLH_PK)
    };
    let st = launch_message(program_id, mint.key, identity_acct.key, dev_buy, &data[16..]);
    let key = take_stage(program_id, stage_acct, payer.key, &slh_pk, &st)?;
    if key != mint.key.to_bytes() {
        return Err(custom(BAD_STAGE));
    }

    // the curve
    let (curve_key, bump) = Pubkey::find_program_address(&[SEED_CURVE, mint.key.as_ref()], program_id);
    if curve_key != *curve_acct.key {
        return Err(custom(BAD_PDA));
    }
    let seeds: &[&[u8]] = &[SEED_CURVE, mint.key.as_ref(), &[bump]];
    let rent = crate::rent()?;
    cpi::transfer(payer, fees, system, p.create_fee, &[])?;
    cpi::create(payer, curve_acct, system, program_id, curve::SIZE, rent.minimum_balance(curve::SIZE), &[seeds])?;

    // the mint: metadata pointer → mint → metadata → fields → frozen metadata
    let final_size = mint_final_size(s.name.len(), s.symbol.len(), s.uri.len());
    cpi::create(payer, mint, system, &TOKEN_2022_PROGRAM, MINT_BASE_SIZE, rent.minimum_balance(final_size), &[])?;
    cpi::metadata_pointer(token_program, mint)?;
    cpi::initialize_mint2(token_program, mint, curve_acct.key, DECIMALS)?;
    cpi::metadata_initialize(token_program, mint, curve_acct, s.name, s.symbol, s.uri, &[seeds])?;
    cpi::metadata_field(token_program, mint, curve_acct, b"pq_scheme", PQ_SCHEME, &[seeds])?;
    cpi::metadata_field(token_program, mint, curve_acct, b"pq_root", &cpi::hex(&slh_pk[16..]), &[seeds])?;
    cpi::metadata_field(token_program, mint, curve_acct, b"pq_seal", &cpi::hex(&st), &[seeds])?;
    cpi::metadata_field(token_program, mint, curve_acct, b"quantum_seed", &cpi::hex(&quantum_seed), &[seeds])?;
    cpi::metadata_freeze(token_program, mint, curve_acct, &[seeds])?;

    // the supply, once, to the curve; then no one can mint again
    cpi::create_ata(payer, curve_ata, curve_acct, mint, system, token_program, ata_program, &[])?;
    cpi::mint_to(token_program, mint, curve_ata, curve_acct, p.supply, &[seeds])?;
    cpi::revoke(token_program, mint, curve_acct, 0, &[seeds])?;

    {
        let mut c = curve_acct.try_borrow_mut_data()?;
        start(&mut c, curve::DISC);
        c[curve::BUMP] = bump;
        c[curve::STATUS] = curve::TRADING;
        wr(&mut c, curve::MINT, mint.key.as_ref());
        wr(&mut c, curve::IDENTITY, identity_acct.key.as_ref());
        wr(&mut c, curve::VAULT, vault.key.as_ref());
        wr(&mut c, curve::SEAL, stage_acct.key.as_ref());
        wr(&mut c, curve::VIRTUAL_SOL, &p.virtual_sol.to_le_bytes());
        wr(&mut c, curve::VIRTUAL_TOKEN, &p.virtual_token.to_le_bytes());
        wr(&mut c, curve::REAL_TOKEN, &p.real_token.to_le_bytes());
        wr(&mut c, curve::SUPPLY, &p.supply.to_le_bytes());
        wr(&mut c, curve::OPEN_TS, &open_ts.to_le_bytes());
        wr(&mut c, curve::CREATED_SLOT, &slot.to_le_bytes());
        wr(&mut c, curve::STATEMENT, &st);
        wr(&mut c, curve::QUANTUM_SEED, &quantum_seed);
        wr(&mut c, curve::TOKEN_ACCOUNT, curve_ata.key.as_ref());
        wr(&mut c, curve::DEV_BUY, &dev_buy.to_le_bytes());
        c[curve::OPEN_NOW] = (signed_open_ts == 0) as u8;
    }
    {
        let mut d = stage_acct.try_borrow_mut_data()?;
        d[stage::STATE] = stage::SEALED;
    }
    {
        let mut id = identity_acct.try_borrow_mut_data()?;
        let n = rd_u32(&id, identity::LAUNCHES).saturating_add(1);
        wr(&mut id, identity::LAUNCHES, &n.to_le_bytes());
        let mut cfg = config_acct.try_borrow_mut_data()?;
        let n = rd_u64(&cfg, config::LAUNCHES).saturating_add(1);
        wr(&mut cfg, config::LAUNCHES, &n.to_le_bytes());
    }

    // the dev buy lands in the creator's vault: held under post-quantum keys from block one
    if dev_buy > 0 {
        cpi::create_ata(payer, vault_ata, vault, mint, system, token_program, ata_program, &[])?;
        let m = Market { config: config_acct, curve: curve_acct, mint, curve_ata, fees, vault, token_program, system };
        m.buy(program_id, payer, vault_ata, dev_buy, min_dev, true)?;
    }
    msg!("create_coin {} curve {} by {} opens {}", mint.key, curve_acct.key, identity_acct.key, open_ts);
    Ok(())
}
