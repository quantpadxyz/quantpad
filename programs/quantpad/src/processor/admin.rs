//! The launchpad's configuration and its fees.
//!
//! init_config can only be called by the program's upgrade authority (checked against ProgramData), so
//! nobody can front-run the deployment and install their own admin. After that the admin is an identity:
//! set_config and withdraw_fees are signed with its PQX leaves, never with an Ed25519 key.

use super::*;
use crate::cpi::{self, LOADER_UPGRADEABLE, SYSTEM_PROGRAM};
use crate::curve::{Params, PARAMS_BYTES};
use crate::ix;
use solana_msg::msg;

/// 0 init_config — data: admin identity [32] ‖ params [110]
/// accounts: upgrade authority (signer, writable) · config PDA ["config"] (writable) · program data ·
///           fees PDA ["fees"] (writable) · system program
pub fn init_config(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [authority, config_acct, program_data, fees, system, ..] = accounts else { return Err(ProgramError::NotEnoughAccountKeys) };
    if !authority.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if *system.key != SYSTEM_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    if data.len() != 32 + PARAMS_BYTES {
        return Err(custom(BAD_DATA));
    }
    Params::parse(&data[32..])?;

    // ProgramData: u32 tag (3) ‖ slot u64 ‖ Option<upgrade authority>: u8 ‖ [32]
    let (pd_key, _) = Pubkey::find_program_address(&[program_id.as_ref()], &LOADER_UPGRADEABLE);
    if pd_key != *program_data.key || program_data.owner != &LOADER_UPGRADEABLE {
        return Err(custom(NOT_AUTHORITY));
    }
    {
        let pd = program_data.try_borrow_data()?;
        if pd.len() < 45 || rd_u32(&pd, 0) != 3 || pd[12] != 1 || pd[13..45] != authority.key.to_bytes() {
            return Err(custom(NOT_AUTHORITY));
        }
    }

    let (cfg_key, bump) = Pubkey::find_program_address(&[SEED_CONFIG], program_id);
    let (fees_key, fees_bump) = Pubkey::find_program_address(&[SEED_FEES], program_id);
    let (_, mig_bump) = Pubkey::find_program_address(&[SEED_MIGRATOR], program_id);
    if cfg_key != *config_acct.key || fees_key != *fees.key {
        return Err(custom(BAD_PDA));
    }
    let rent = crate::rent()?;
    cpi::create(authority, config_acct, system, program_id, config::SIZE, rent.minimum_balance(config::SIZE), &[&[SEED_CONFIG, &[bump]]])?;
    let min = rent.minimum_balance(0);
    if fees.lamports() < min {
        cpi::transfer(authority, fees, system, min - fees.lamports(), &[])?;
    }
    let mut d = config_acct.try_borrow_mut_data()?;
    start(&mut d, config::DISC);
    d[config::BUMP] = bump;
    d[config::FEES_BUMP] = fees_bump;
    d[config::MIGRATOR_BUMP] = mig_bump;
    wr(&mut d, config::ADMIN, &data[..32]);
    wr(&mut d, config::PARAMS, &data[32..]);
    msg!("init_config admin {}", Pubkey::new_from_array(rd(data, 0)));
    Ok(())
}

fn admin_identity(program_id: &Pubkey, cfg: &[u8], identity_acct: &AccountInfo) -> ProgramResult {
    if rd::<32>(cfg, config::ADMIN) != identity_acct.key.to_bytes() || identity_acct.owner != program_id {
        return Err(custom(NOT_AUTHORITY));
    }
    Ok(())
}

/// 13 set_config — data: leaf u32 ‖ R [16] ‖ admin [32] ‖ params [110] ‖ signature [720]
/// accounts: config (writable) · admin identity (writable)
/// The leaf signs the new admin and the new params. Handing over to another identity is one call.
pub fn set_config(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [config_acct, identity_acct, ..] = accounts else { return Err(ProgramError::NotEnoughAccountKeys) };
    let (s, body) = split(data, 32 + PARAMS_BYTES)?;
    Params::parse(&body[32..])?;
    let mut cfg = config_of(program_id, config_acct)?;
    admin_identity(program_id, &cfg, identity_acct)?;
    {
        let mut id = data_of(program_id, identity_acct, identity::DISC, identity::SIZE)?;
        spend(program_id, &mut id, &s, ix::SET_CONFIG, &[&body[..32], &body[32..]])?;
    }
    wr(&mut cfg, config::ADMIN, &body[..32]);
    wr(&mut cfg, config::PARAMS, &body[32..]);
    msg!("set_config leaf {}", s.leaf);
    Ok(())
}

/// 14 withdraw_fees — data: leaf u32 ‖ R [16] ‖ lamports u64 ‖ signature [720]
/// accounts: config · admin identity (writable) · fees (writable) · recipient (writable) · system program
/// The leaf signs recipient ‖ lamports. The fees PDA keeps its rent-exempt minimum.
pub fn withdraw_fees(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [config_acct, identity_acct, fees, to, system, ..] = accounts else { return Err(ProgramError::NotEnoughAccountKeys) };
    if *system.key != SYSTEM_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    let (s, body) = split(data, 8)?;
    let lamports = rd_u64(body, 0);
    let fees_bump = {
        let cfg = config_of(program_id, config_acct)?;
        admin_identity(program_id, &cfg, identity_acct)?;
        crate::check_pda(program_id, fees.key, &[SEED_FEES], cfg[config::FEES_BUMP])?;
        cfg[config::FEES_BUMP]
    };
    {
        let mut id = data_of(program_id, identity_acct, identity::DISC, identity::SIZE)?;
        spend(program_id, &mut id, &s, ix::WITHDRAW_FEES, &[to.key.as_ref(), &lamports.to_le_bytes()])?;
    }
    let min = crate::rent()?.minimum_balance(0);
    if fees.lamports().saturating_sub(lamports) < min {
        return Err(custom(VAULT_MINIMUM));
    }
    cpi::transfer(fees, to, system, lamports, &[&[SEED_FEES, &[fees_bump]]])?;
    msg!("withdraw_fees {} -> {} leaf {}", lamports, to.key, s.leaf);
    Ok(())
}
