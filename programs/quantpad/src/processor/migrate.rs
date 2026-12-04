//! migrate: a completed curve becomes a Raydium CPMM pool, permissionlessly.
//!
//!  1. the migrator PDA takes the tokens that price the pool where the curve stopped
//!     (pool tokens = pool SOL × VT / VS); the curve burns the tokens left over;
//!  2. the curve's SOL, minus the protocol fee and the cranker's bounty, goes to the migrator, which wraps the
//!     pool's share and keeps Raydium's create-pool fee and rent;
//!  3. Raydium `initialize` with the migrator as creator, at a fresh pool address (the canonical pool PDA
//!     stays unused, so nobody can pre-create the coin's pool at a price of their choosing);
//!  4. every LP token is burned: the liquidity is locked for good. The migrator's accounts are closed and
//!     what it did not spend goes to the fees PDA;
//!  5. the protocol fee to the fees PDA, the bounty to the cranker.

use super::*;
use crate::cpi::{self, ATA_PROGRAM, RENT_SYSVAR, SYSTEM_PROGRAM, TOKEN_2022_PROGRAM, TOKEN_PROGRAM, WSOL_MINT};
use crate::curve::{self as math, Reserves, DECIMALS};
use crate::raydium::{self, CPMM, CREATE_POOL_FEE_RECEIVER};
use solana_msg::msg;

/// 10 migrate — data: none
/// accounts:  0 cranker (signer, writable)     1 config (writable)            2 curve (writable)
///            3 mint (writable)                4 curve token account (w)      5 migrator PDA (writable)
///            6 migrator's token account (w)   7 migrator's WSOL account (w)  8 migrator's LP account (w)
///            9 fees (writable)               10 WSOL mint                   11 Raydium CPMM program
///           12 Raydium AMM config            13 Raydium authority           14 pool state (signer, w)
///           15 LP mint (writable)            16 pool vault 0 (writable)     17 pool vault 1 (writable)
///           18 create-pool fee receiver (w)  19 observation (writable)      20 SPL Token
///           21 Token-2022                    22 associated token program    23 system program
///           24 rent sysvar
pub fn migrate(program_id: &Pubkey, accounts: &[AccountInfo], _data: &[u8]) -> ProgramResult {
    let [cranker, config_acct, curve_acct, mint, curve_ata, migrator, mig_token, mig_wsol, mig_lp, fees, wsol_mint, cpmm, amm_config, ray_authority, pool_state, lp_mint, vault_0, vault_1, pool_fee, observation, token_program, token_2022, ata_program, system, rent_sysvar, ..] =
        accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };
    if !cranker.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if *token_program.key != TOKEN_PROGRAM
        || *token_2022.key != TOKEN_2022_PROGRAM
        || *ata_program.key != ATA_PROGRAM
        || *system.key != SYSTEM_PROGRAM
        || *rent_sysvar.key != RENT_SYSVAR
    {
        return Err(ProgramError::IncorrectProgramId);
    }
    if *cpmm.key != CPMM || *pool_fee.key != CREATE_POOL_FEE_RECEIVER || *wsol_mint.key != WSOL_MINT {
        return Err(custom(BAD_RAYDIUM));
    }

    let (p, fees_bump, mig_bump) = {
        let cfg = config_of(program_id, config_acct)?;
        (params_of(&cfg)?, cfg[config::FEES_BUMP], cfg[config::MIGRATOR_BUMP])
    };
    crate::check_pda(program_id, fees.key, &[SEED_FEES], fees_bump)?;
    crate::check_pda(program_id, migrator.key, &[SEED_MIGRATOR], mig_bump)?;
    if amm_config.key.to_bytes() != p.amm_config || amm_config.owner != &CPMM {
        return Err(custom(BAD_RAYDIUM));
    }
    let create_pool_fee = {
        let d = amm_config.try_borrow_data()?;
        if d.len() < raydium::AMM_CONFIG_CREATE_POOL_FEE + 8 || d[raydium::AMM_CONFIG_DISABLED] != 0 {
            return Err(custom(BAD_RAYDIUM));
        }
        rd_u64(&d, raydium::AMM_CONFIG_CREATE_POOL_FEE)
    };

    let (bump, r) = {
        let c = data_of(program_id, curve_acct, curve::DISC, curve::SIZE)?;
        if c[curve::STATUS] != curve::COMPLETE {
            return Err(custom(NOT_COMPLETE));
        }
        if rd::<32>(&c, curve::MINT) != mint.key.to_bytes() || rd::<32>(&c, curve::TOKEN_ACCOUNT) != curve_ata.key.to_bytes() {
            return Err(custom(BAD_PDA));
        }
        (
            c[curve::BUMP],
            Reserves { virtual_sol: rd_u64(&c, curve::VIRTUAL_SOL), virtual_token: rd_u64(&c, curve::VIRTUAL_TOKEN), real_sol: rd_u64(&c, curve::REAL_SOL), real_token: 0 },
        )
    };
    let curve_seeds: &[&[u8]] = &[SEED_CURVE, mint.key.as_ref(), &[bump]];
    let mig_seeds: &[&[u8]] = &[SEED_MIGRATOR, &[mig_bump]];

    let budget = create_pool_fee.checked_add(raydium::POOL_RENT_BUDGET).ok_or(custom(MATH))?;
    let fee = p.migrate_fee.min(r.real_sol);
    let pool_sol = r.real_sol.checked_sub(fee).and_then(|x| x.checked_sub(budget)).and_then(|x| x.checked_sub(p.migrate_bounty)).filter(|x| *x > 0).ok_or(custom(MATH))?;
    let held = cpi::token_amount(curve_ata)?;
    let pool_tokens = math::pool_tokens(&r, pool_sol).min(held);

    // 1. the tokens: the migrator's two accounts (the cranker fronts their rent and gets it back in step 4),
    //    the pool's share out of the curve, the rest burned
    cpi::create_ata(cranker, mig_token, migrator, mint, system, token_2022, ata_program, &[])?;
    cpi::create_ata(cranker, mig_wsol, migrator, wsol_mint, system, token_program, ata_program, &[])?;
    cpi::transfer_checked(token_2022, curve_ata, mint, mig_token, curve_acct, pool_tokens, DECIMALS, &[curve_seeds])?;
    cpi::burn(token_2022, curve_ata, mint, curve_acct, held - pool_tokens, &[curve_seeds])?;

    // 2. the SOL: the pool's share and Raydium's fee and rent go to the migrator; the pool's share is wrapped
    cpi::debit(curve_acct, migrator, pool_sol + budget)?;
    cpi::transfer_noting(migrator, mig_wsol, system, pool_sol, &[mig_seeds], curve_acct)?;
    cpi::sync_native(token_program, mig_wsol)?;

    // 3. the pool (Raydium wants token_0 < token_1)
    let coin_first = mint.key.to_bytes() < WSOL_MINT.to_bytes();
    let (m0, m1, a0, a1, t0, t1, p0, p1) = if coin_first {
        (mint, wsol_mint, mig_token, mig_wsol, pool_tokens, pool_sol, token_2022, token_program)
    } else {
        (wsol_mint, mint, mig_wsol, mig_token, pool_sol, pool_tokens, token_program, token_2022)
    };
    raydium::Initialize {
        creator: migrator,
        amm_config,
        authority: ray_authority,
        pool_state,
        token_0_mint: m0,
        token_1_mint: m1,
        lp_mint,
        creator_token_0: a0,
        creator_token_1: a1,
        creator_lp_token: mig_lp,
        token_0_vault: vault_0,
        token_1_vault: vault_1,
        create_pool_fee: pool_fee,
        observation_state: observation,
        token_program,
        token_0_program: p0,
        token_1_program: p1,
        associated_token_program: ata_program,
        system_program: system,
        rent: rent_sysvar,
    }
    .invoke(cpmm, t0, t1, 0, mig_seeds)?;

    // 4. burn every LP token, close the migrator's accounts, sweep what Raydium did not spend
    let (lp_mint_of, lp_owner) = cpi::token_mint_owner(mig_lp)?;
    if lp_mint_of != *lp_mint.key || lp_owner != *migrator.key {
        return Err(custom(BAD_RAYDIUM));
    }
    let lp = cpi::token_amount(mig_lp)?;
    cpi::burn(token_program, mig_lp, lp_mint, migrator, lp, &[mig_seeds])?;
    cpi::close_account(token_program, mig_lp, migrator, migrator, &[mig_seeds])?;
    cpi::close_account(token_program, mig_wsol, cranker, migrator, &[mig_seeds])?;
    cpi::close_account(token_2022, mig_token, cranker, migrator, &[mig_seeds])?;
    cpi::transfer(migrator, fees, system, migrator.lamports(), &[mig_seeds])?;

    // 5. the protocol fee and the bounty, last: no CPI follows these direct moves
    cpi::debit(curve_acct, fees, fee)?;
    cpi::debit(curve_acct, cranker, p.migrate_bounty)?;

    {
        let mut c = curve_acct.try_borrow_mut_data()?;
        c[curve::STATUS] = curve::MIGRATED;
        wr(&mut c, curve::REAL_SOL, &0u64.to_le_bytes());
        wr(&mut c, curve::POOL, pool_state.key.as_ref());
        let mut cfg = config_acct.try_borrow_mut_data()?;
        let n = rd_u64(&cfg, config::MIGRATIONS).saturating_add(1);
        wr(&mut cfg, config::MIGRATIONS, &n.to_le_bytes());
    }
    msg!("migrate {} -> pool {}: {} lamports + {} tokens, {} LP burned", mint.key, pool_state.key, pool_sol, pool_tokens, lp);
    Ok(())
}
