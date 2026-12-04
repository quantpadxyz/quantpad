//! A stand-in for Raydium CP-Swap's `initialize`, for tests only: same program id, same 20 accounts in the
//! same order, same PDAs, same effects that quantpad depends on (vaults funded from the creator, LP minted to
//! the creator's associated account minus 100 locked, create-pool fee charged from the creator). It is not
//! Raydium: the real program is exercised on devnet (docs/DEPLOY.md).
#![allow(dead_code)]
use quantpad::cpi::{self, Meta};
use quantpad::raydium::{AUTH_SEED, INITIALIZE, OBSERVATION_SEED, POOL_LP_MINT_SEED, POOL_VAULT_SEED};
use solana_account_info::AccountInfo;
use solana_program_error::{ProgramError, ProgramResult};
use solana_pubkey::Pubkey;

fn isqrt(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = (n as f64).sqrt() as u128;
    while x * x > n {
        x -= 1;
    }
    while (x + 1) * (x + 1) <= n {
        x += 1;
    }
    x
}

fn init_account3<'a>(tp: &AccountInfo<'a>, acct: &AccountInfo<'a>, mint: &AccountInfo<'a>, owner: &Pubkey) -> ProgramResult {
    let mut d = vec![18u8];
    d.extend_from_slice(owner.as_ref());
    cpi::invoke_signed(tp.key, &[Meta::w(acct), Meta::r(mint)], d, &[acct.clone(), mint.clone(), tp.clone()], &[])
}

pub fn process(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    if data.len() != 32 || data[..8] != INITIALIZE {
        return Err(ProgramError::InvalidInstructionData);
    }
    let a0 = u64::from_le_bytes(data[8..16].try_into().unwrap());
    let a1 = u64::from_le_bytes(data[16..24].try_into().unwrap());
    let [creator, amm_config, authority, pool_state, mint0, mint1, lp_mint, ct0, ct1, clp, v0, v1, fee_rx, observation, token_program, tp0, tp1, ata_program, system, _rent, ..] =
        accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };
    assert!(creator.is_signer && pool_state.is_signer, "creator and pool state sign");
    assert!(mint0.key < mint1.key, "token_0 < token_1");
    let rent = solana_sysvar::rent::Rent::default();
    let (auth, auth_bump) = Pubkey::find_program_address(&[AUTH_SEED], program_id);
    assert_eq!(auth, *authority.key);
    let pool = pool_state.key.to_bytes();

    cpi::create(creator, pool_state, system, program_id, 96, rent.minimum_balance(96), &[])?;
    {
        let mut d = pool_state.try_borrow_mut_data()?;
        d[..32].copy_from_slice(mint0.key.as_ref());
        d[32..64].copy_from_slice(mint1.key.as_ref());
        d[64..96].copy_from_slice(lp_mint.key.as_ref());
    }
    let (lp, lp_bump) = Pubkey::find_program_address(&[POOL_LP_MINT_SEED, &pool], program_id);
    assert_eq!(lp, *lp_mint.key);
    cpi::create(creator, lp_mint, system, token_program.key, 82, rent.minimum_balance(82), &[&[POOL_LP_MINT_SEED, &pool, &[lp_bump]]])?;
    cpi::initialize_mint2(token_program, lp_mint, &auth, 9)?;

    for (vault, mint, tp) in [(v0, mint0, tp0), (v1, mint1, tp1)] {
        let (k, b) = Pubkey::find_program_address(&[POOL_VAULT_SEED, &pool, mint.key.as_ref()], program_id);
        assert_eq!(k, *vault.key);
        cpi::create(creator, vault, system, tp.key, 165, rent.minimum_balance(165), &[&[POOL_VAULT_SEED, &pool, mint.key.as_ref(), &[b]]])?;
        init_account3(tp, vault, mint, &auth)?;
    }
    let (obs, ob) = Pubkey::find_program_address(&[OBSERVATION_SEED, &pool], program_id);
    assert_eq!(obs, *observation.key);
    cpi::create(creator, observation, system, program_id, 64, rent.minimum_balance(64), &[&[OBSERVATION_SEED, &pool, &[ob]]])?;

    // creator_lp_token: `init, associated_token` — it must not exist yet
    assert_eq!(clp.lamports(), 0, "creator LP account must not exist");
    cpi::create_ata(creator, clp, creator, lp_mint, system, token_program, ata_program, &[])?;

    let dec = |m: &AccountInfo| m.try_borrow_data().unwrap()[44];
    cpi::transfer_checked(tp0, ct0, mint0, v0, creator, a0, dec(mint0), &[])?;
    cpi::transfer_checked(tp1, ct1, mint1, v1, creator, a1, dec(mint1), &[])?;
    let liquidity = isqrt(a0 as u128 * a1 as u128) as u64;
    cpi::mint_to(token_program, lp_mint, clp, authority, liquidity - 100, &[&[AUTH_SEED, &[auth_bump]]])?;

    let fee = u64::from_le_bytes(amm_config.try_borrow_data()?[36..44].try_into().unwrap());
    cpi::transfer(creator, fee_rx, system, fee, &[])?;
    Ok(())
}
