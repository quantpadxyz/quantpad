//! Instruction handlers, and what they share: account loading and PQX authorization.

pub mod admin;
pub mod coin;
pub mod identities;
pub mod migrate;
pub mod staging;
pub mod trade;

use crate::error::*;
use crate::state::*;
use crate::{custom, pqx};
use solana_account_info::AccountInfo;
use solana_program_error::{ProgramError, ProgramResult};
use solana_pubkey::Pubkey;

/// A program-owned account of the given layout, borrowed.
pub fn data_of<'a, 'b>(program_id: &Pubkey, acct: &'b AccountInfo<'a>, disc: &[u8; 8], size: usize) -> Result<core::cell::RefMut<'b, &'a mut [u8]>, ProgramError> {
    if acct.owner != program_id {
        return Err(ProgramError::InvalidAccountOwner);
    }
    let d = acct.try_borrow_mut_data()?;
    check(&d, disc, size)?;
    Ok(d)
}

/// The config, at its PDA.
pub fn config_of<'a, 'b>(program_id: &Pubkey, acct: &'b AccountInfo<'a>) -> Result<core::cell::RefMut<'b, &'a mut [u8]>, ProgramError> {
    let d = data_of(program_id, acct, config::DISC, config::SIZE)?;
    crate::check_pda(program_id, acct.key, &[SEED_CONFIG], d[config::BUMP])?;
    Ok(d)
}

pub fn params_of(cfg: &[u8]) -> Result<crate::curve::Params, ProgramError> {
    crate::curve::Params::parse(&cfg[config::PARAMS..config::PARAMS + crate::curve::PARAMS_BYTES])
}

/// The PQX part every PQX-signed instruction carries: leaf u32 ‖ R [16] ‖ body ‖ signature [720].
pub struct Signed<'d> {
    pub leaf: u32,
    pub r: [u8; 16],
    pub sig: &'d [u8; pqx::SIG_BYTES],
}

pub fn split(data: &[u8], body: usize) -> Result<(Signed<'_>, &[u8]), ProgramError> {
    if data.len() != 4 + 16 + body + pqx::SIG_BYTES {
        return Err(custom(BAD_DATA));
    }
    let leaf = rd_u32(data, 0);
    let r: [u8; 16] = rd(data, 4);
    let sig: &[u8; pqx::SIG_BYTES] = data[20 + body..].try_into().unwrap();
    Ok((Signed { leaf, r, sig }, &data[20..20 + body]))
}

/// Check a PQX signature over (action, payload) against the identity's current tree, and spend the leaf.
pub fn spend(program_id: &Pubkey, id: &mut [u8], s: &Signed, action: u8, payload: &[&[u8]]) -> ProgramResult {
    if s.leaf >= pqx::LEAVES {
        return Err(custom(LEAF_RANGE));
    }
    if s.leaf < rd_u32(id, identity::NEXT_LEAF) {
        return Err(custom(LEAF_USED));
    }
    let pk_seed: [u8; 16] = rd(id, identity::PQX_SEED);
    let root: [u8; 16] = rd(id, identity::PQX_ROOT);
    let m = pqx::digest(&program_id.to_bytes(), &pk_seed, &root, s.leaf, &s.r, action, payload);
    if !crate::hash::same(&pqx::root_from_sig(&pk_seed, s.leaf, s.sig, &m), &root) {
        return Err(custom(BAD_SIGNATURE));
    }
    wr(id, identity::NEXT_LEAF, &(s.leaf + 1).to_le_bytes());
    Ok(())
}

/// Check that `vault` is the identity's vault PDA.
pub fn check_vault(program_id: &Pubkey, identity: &Pubkey, id: &[u8], vault: &Pubkey) -> ProgramResult {
    crate::check_pda(program_id, vault, &[SEED_VAULT, identity.as_ref()], id[identity::VAULT_BUMP]).map_err(|_| custom(BAD_VAULT))
}

/// Take a verified stage for `purpose`: it must belong to `owner`, be verified, carry `slh_pk`, and sign `msg`.
pub fn take_stage(program_id: &Pubkey, stage_acct: &AccountInfo, owner: &Pubkey, slh_pk: &[u8; 32], msg: &[u8; 32]) -> Result<[u8; 32], ProgramError> {
    let d = data_of(program_id, stage_acct, stage::DISC, stage::SIZE)?;
    if rd::<32>(&d, stage::OWNER) != owner.to_bytes() {
        return Err(custom(BAD_STAGE));
    }
    if d[stage::STATE] != stage::VERIFIED {
        return Err(custom(STAGE_STATE));
    }
    if rd::<32>(&d, stage::SLH_PK) != *slh_pk {
        return Err(custom(BAD_STAGE));
    }
    if rd::<32>(&d, stage::MSG) != *msg {
        return Err(custom(BAD_MESSAGE));
    }
    Ok(rd(&d, stage::KEY))
}

/// Close a program-owned account: its lamports go to `to`, its data is zeroed.
pub fn close_account(acct: &AccountInfo, to: &AccountInfo) -> ProgramResult {
    {
        let mut d = acct.try_borrow_mut_data()?;
        d.fill(0);
    }
    let lamports = acct.lamports();
    crate::cpi::debit(acct, to, lamports)?;
    acct.resize(0)?;
    acct.assign(&crate::cpi::SYSTEM_PROGRAM);
    Ok(())
}
