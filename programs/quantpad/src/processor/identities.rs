//! Identities and their vaults.

use super::*;
use crate::cpi::{self, SYSTEM_PROGRAM, TOKEN_2022_PROGRAM, TOKEN_PROGRAM};
use crate::{domain, ix, statement};
use solana_msg::msg;

/// The statement an SLH-DSA master key signs to register: it binds the first PQX tree and the payer.
pub fn register_message(program_id: &Pubkey, slh_pk: &[u8; 32], pqx_seed: &[u8], pqx_root: &[u8], payer: &Pubkey) -> [u8; 32] {
    statement(domain::REGISTER, &[program_id.as_ref(), slh_pk, pqx_seed, pqx_root, payer.as_ref()])
}

/// The statement an SLH-DSA master key signs to replace its PQX tree.
pub fn rotate_message(program_id: &Pubkey, identity: &Pubkey, generation: u32, pqx_seed: &[u8], pqx_root: &[u8]) -> [u8; 32] {
    statement(domain::ROTATE, &[program_id.as_ref(), identity.as_ref(), &generation.to_le_bytes(), pqx_seed, pqx_root])
}

/// 5 register — data: pqx_seed [16] ‖ pqx_root [16]
/// accounts: payer (signer, writable) · stage (writable; verified, owned by payer) · identity PDA
///           ["id", slh_pk] (writable) · vault PDA ["vault", identity] (writable) · system program
pub fn register(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [payer, stage_acct, identity_acct, vault, system, ..] = accounts else { return Err(ProgramError::NotEnoughAccountKeys) };
    if !payer.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if *system.key != SYSTEM_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    if data.len() != 32 {
        return Err(custom(BAD_DATA));
    }
    let slh_pk: [u8; 32] = {
        let d = data_of(program_id, stage_acct, stage::DISC, stage::SIZE)?;
        rd(&d, stage::SLH_PK)
    };
    let m = register_message(program_id, &slh_pk, &data[..16], &data[16..], payer.key);
    take_stage(program_id, stage_acct, payer.key, &slh_pk, &m)?;

    let (id_key, id_bump) = Pubkey::find_program_address(&[SEED_IDENTITY, &slh_pk], program_id);
    if id_key != *identity_acct.key {
        return Err(custom(BAD_PDA));
    }
    let (vault_key, vault_bump) = Pubkey::find_program_address(&[SEED_VAULT, id_key.as_ref()], program_id);
    if vault_key != *vault.key {
        return Err(custom(BAD_VAULT));
    }
    let rent = crate::rent()?;
    cpi::create(payer, identity_acct, system, program_id, identity::SIZE, rent.minimum_balance(identity::SIZE), &[&[SEED_IDENTITY, &slh_pk, &[id_bump]]])?;
    // the vault must exist (hold its rent-exempt minimum) before fees and payouts can land in it
    let min = rent.minimum_balance(0);
    if vault.lamports() < min {
        cpi::transfer(payer, vault, system, min - vault.lamports(), &[])?;
    }
    {
        let mut d = identity_acct.try_borrow_mut_data()?;
        start(&mut d, identity::DISC);
        d[identity::HEIGHT] = crate::pqx::HEIGHT as u8;
        d[identity::BUMP] = id_bump;
        d[identity::VAULT_BUMP] = vault_bump;
        wr(&mut d, identity::PQX_SEED, &data[..16]);
        wr(&mut d, identity::PQX_ROOT, &data[16..]);
        wr(&mut d, identity::SLH_PK, &slh_pk);
        wr(&mut d, identity::REGISTRANT, payer.key.as_ref());
        wr(&mut d, identity::CREATED_SLOT, &crate::clock().0.to_le_bytes());
    }
    close_account(stage_acct, payer)?;
    msg!("register {} vault {}", identity_acct.key, vault.key);
    Ok(())
}

/// 6 rotate — data: pqx_seed [16] ‖ pqx_root [16]
/// accounts: payer (signer, writable) · stage (writable; verified, owned by payer) · identity (writable)
/// The new tree starts at leaf 0; the old one is retired, whatever leaves it had left.
pub fn rotate(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [payer, stage_acct, identity_acct, ..] = accounts else { return Err(ProgramError::NotEnoughAccountKeys) };
    if !payer.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if data.len() != 32 {
        return Err(custom(BAD_DATA));
    }
    let mut d = data_of(program_id, identity_acct, identity::DISC, identity::SIZE)?;
    let slh_pk: [u8; 32] = rd(&d, identity::SLH_PK);
    let generation = rd_u32(&d, identity::GENERATION).checked_add(1).ok_or(custom(MATH))?;
    let m = rotate_message(program_id, identity_acct.key, generation, &data[..16], &data[16..]);
    take_stage(program_id, stage_acct, payer.key, &slh_pk, &m)?;
    wr(&mut d, identity::PQX_SEED, &data[..16]);
    wr(&mut d, identity::PQX_ROOT, &data[16..]);
    wr(&mut d, identity::NEXT_LEAF, &0u32.to_le_bytes());
    wr(&mut d, identity::GENERATION, &generation.to_le_bytes());
    drop(d);
    close_account(stage_acct, payer)?;
    msg!("rotate {} generation {}", identity_acct.key, generation);
    Ok(())
}

/// 11 send_sol — data: leaf u32 ‖ R [16] ‖ lamports u64 ‖ signature [720]
/// accounts: identity (writable) · vault (writable) · recipient (writable) · system program
/// The leaf signs recipient ‖ lamports. The vault keeps its rent-exempt minimum.
pub fn send_sol(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [identity_acct, vault, to, system, ..] = accounts else { return Err(ProgramError::NotEnoughAccountKeys) };
    if *system.key != SYSTEM_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    let (s, body) = split(data, 8)?;
    let lamports = rd_u64(body, 0);
    let bump = {
        let mut d = data_of(program_id, identity_acct, identity::DISC, identity::SIZE)?;
        check_vault(program_id, identity_acct.key, &d, vault.key)?;
        spend(program_id, &mut d, &s, ix::SEND_SOL, &[to.key.as_ref(), &lamports.to_le_bytes()])?;
        d[identity::VAULT_BUMP]
    };
    let min = crate::rent()?.minimum_balance(0);
    if vault.lamports().saturating_sub(lamports) < min {
        return Err(custom(VAULT_MINIMUM));
    }
    cpi::transfer(vault, to, system, lamports, &[&[SEED_VAULT, identity_acct.key.as_ref(), &[bump]]])?;
    msg!("send_sol {} -> {} leaf {}", lamports, to.key, s.leaf);
    Ok(())
}

/// 12 send_token — data: leaf u32 ‖ R [16] ‖ amount u64 ‖ signature [720]
/// accounts: identity (writable) · vault · vault's token account (writable) · mint · destination token
///           account (writable) · token program (SPL Token or Token-2022)
/// The leaf signs mint ‖ destination ‖ amount. The token program checks the rest.
pub fn send_token(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [identity_acct, vault, source, mint, destination, token_program, ..] = accounts else { return Err(ProgramError::NotEnoughAccountKeys) };
    if (*token_program.key != TOKEN_PROGRAM && *token_program.key != TOKEN_2022_PROGRAM) || mint.owner != token_program.key {
        return Err(custom(BAD_TOKEN_PROGRAM));
    }
    let decimals = {
        let m = mint.try_borrow_data()?;
        *m.get(44).ok_or(ProgramError::InvalidAccountData)?
    };
    let (s, body) = split(data, 8)?;
    let amount = rd_u64(body, 0);
    let bump = {
        let mut d = data_of(program_id, identity_acct, identity::DISC, identity::SIZE)?;
        check_vault(program_id, identity_acct.key, &d, vault.key)?;
        spend(program_id, &mut d, &s, ix::SEND_TOKEN, &[mint.key.as_ref(), destination.key.as_ref(), &amount.to_le_bytes()])?;
        d[identity::VAULT_BUMP]
    };
    cpi::transfer_checked(token_program, source, mint, destination, vault, amount, decimals, &[&[SEED_VAULT, identity_acct.key.as_ref(), &[bump]]])?;
    msg!("send_token {} of {} -> {} leaf {}", amount, mint.key, destination.key, s.leaf);
    Ok(())
}
