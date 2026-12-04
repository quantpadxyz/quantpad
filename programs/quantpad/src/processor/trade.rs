//! Trading on the curve. Fees are charged on top of a buy and out of a sell's proceeds: the protocol's
//! share to the fees PDA, the creator's share to the creator's vault (where only PQX keys can reach it).
//! Buying stops while the launchpad is paused; selling never does.

use super::*;
use crate::cpi::{self, SYSTEM_PROGRAM, TOKEN_2022_PROGRAM};
use crate::curve::{self as math, Reserves, DECIMALS};
use solana_msg::msg;

pub struct Market<'a, 'b> {
    pub config: &'b AccountInfo<'a>,
    pub curve: &'b AccountInfo<'a>,
    pub mint: &'b AccountInfo<'a>,
    pub curve_ata: &'b AccountInfo<'a>,
    pub fees: &'b AccountInfo<'a>,
    pub vault: &'b AccountInfo<'a>,
    pub token_program: &'b AccountInfo<'a>,
    pub system: &'b AccountInfo<'a>,
}

struct View {
    bump: u8,
    open_ts: i64,
    reserves: Reserves,
    trade_bps: u16,
    creator_bps: u16,
    paused: bool,
}

impl<'a, 'b> Market<'a, 'b> {
    fn view(&self, program_id: &Pubkey) -> Result<View, ProgramError> {
        if *self.token_program.key != TOKEN_2022_PROGRAM {
            return Err(custom(BAD_TOKEN_PROGRAM));
        }
        if *self.system.key != SYSTEM_PROGRAM {
            return Err(ProgramError::IncorrectProgramId);
        }
        let cfg = config_of(program_id, self.config)?;
        let p = params_of(&cfg)?;
        crate::check_pda(program_id, self.fees.key, &[SEED_FEES], cfg[config::FEES_BUMP])?;
        let c = data_of(program_id, self.curve, curve::DISC, curve::SIZE)?;
        if rd::<32>(&c, curve::MINT) != self.mint.key.to_bytes() || rd::<32>(&c, curve::TOKEN_ACCOUNT) != self.curve_ata.key.to_bytes() {
            return Err(custom(BAD_PDA));
        }
        if rd::<32>(&c, curve::VAULT) != self.vault.key.to_bytes() {
            return Err(custom(BAD_VAULT));
        }
        if c[curve::STATUS] != curve::TRADING {
            return Err(custom(NOT_TRADING));
        }
        Ok(View {
            bump: c[curve::BUMP],
            open_ts: rd_i64(&c, curve::OPEN_TS),
            reserves: Reserves {
                virtual_sol: rd_u64(&c, curve::VIRTUAL_SOL),
                virtual_token: rd_u64(&c, curve::VIRTUAL_TOKEN),
                real_sol: rd_u64(&c, curve::REAL_SOL),
                real_token: rd_u64(&c, curve::REAL_TOKEN),
            },
            trade_bps: p.trade_fee_bps,
            creator_bps: p.creator_fee_bps,
            paused: p.paused,
        })
    }

    fn save(&self, program_id: &Pubkey, r: &Reserves) -> ProgramResult {
        let mut c = data_of(program_id, self.curve, curve::DISC, curve::SIZE)?;
        wr(&mut c, curve::VIRTUAL_SOL, &r.virtual_sol.to_le_bytes());
        wr(&mut c, curve::VIRTUAL_TOKEN, &r.virtual_token.to_le_bytes());
        wr(&mut c, curve::REAL_SOL, &r.real_sol.to_le_bytes());
        wr(&mut c, curve::REAL_TOKEN, &r.real_token.to_le_bytes());
        if r.real_token == 0 {
            c[curve::STATUS] = curve::COMPLETE;
            wr(&mut c, curve::COMPLETE_SLOT, &crate::clock().0.to_le_bytes());
            msg!("curve complete: {}", self.mint.key);
        }
        Ok(())
    }

    /// Spend up to `sol_in` (plus fees) from `buyer`; tokens go to `dest`. `launch` is the creator's dev
    /// buy inside create_coin, which may come before the coin opens.
    pub fn buy(&self, program_id: &Pubkey, buyer: &AccountInfo<'a>, dest: &AccountInfo<'a>, sol_in: u64, min_out: u64, launch: bool) -> ProgramResult {
        let v = self.view(program_id)?;
        if v.paused && !launch {
            return Err(custom(PAUSED));
        }
        if !launch && crate::clock().1 < v.open_ts {
            return Err(custom(NOT_OPEN));
        }
        let (out, used, r) = math::buy(v.reserves, sol_in).ok_or(custom(MATH))?;
        if out < min_out {
            return Err(custom(SLIPPAGE));
        }
        let (pf, cf) = (math::fee(used, v.trade_bps), math::fee(used, v.creator_bps));
        cpi::transfer(buyer, self.curve, self.system, used, &[])?;
        cpi::transfer(buyer, self.fees, self.system, pf, &[])?;
        cpi::transfer(buyer, self.vault, self.system, cf, &[])?;
        let mint = self.mint.key;
        cpi::transfer_checked(self.token_program, self.curve_ata, self.mint, dest, self.curve, out, DECIMALS, &[&[SEED_CURVE, mint.as_ref(), &[v.bump]]])?;
        self.save(program_id, &r)?;
        msg!("buy {} tokens for {} lamports (+{} +{} fees)", out, used, pf, cf);
        Ok(())
    }
}

/// 8 buy — data: sol_in u64 ‖ min_tokens_out u64
/// accounts: buyer (signer, writable) · config · curve (writable) · mint · curve token account (writable) ·
///           buyer's token account (writable) · fees (writable) · creator vault (writable) · Token-2022 ·
///           system program
pub fn buy(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [buyer, config, curve_acct, mint, curve_ata, dest, rest @ ..] = accounts else { return Err(ProgramError::NotEnoughAccountKeys) };
    if !buyer.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if data.len() != 16 {
        return Err(custom(BAD_DATA));
    }
    let [fees, vault, token_program, system, ..] = rest else { return Err(ProgramError::NotEnoughAccountKeys) };
    let m = Market { config, curve: curve_acct, mint, curve_ata, fees, vault, token_program, system };
    m.buy(program_id, buyer, dest, rd_u64(data, 0), rd_u64(data, 8), false)
}

/// 9 sell — data: tokens_in u64 ‖ min_sol_out u64 (after fees)
/// accounts: as buy, with the seller in place of the buyer
pub fn sell(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [seller, config, curve_acct, mint, curve_ata, source, rest @ ..] = accounts else { return Err(ProgramError::NotEnoughAccountKeys) };
    if !seller.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if data.len() != 16 {
        return Err(custom(BAD_DATA));
    }
    let [fees, vault, token_program, system, ..] = rest else { return Err(ProgramError::NotEnoughAccountKeys) };
    let m = Market { config, curve: curve_acct, mint, curve_ata, fees, vault, token_program, system };
    let v = m.view(program_id)?;
    if crate::clock().1 < v.open_ts {
        return Err(custom(NOT_OPEN));
    }
    let (tokens, min_sol) = (rd_u64(data, 0), rd_u64(data, 8));
    let (out, r) = math::sell(v.reserves, tokens).ok_or(custom(MATH))?;
    let (pf, cf) = (math::fee(out, v.trade_bps), math::fee(out, v.creator_bps));
    let net = out.checked_sub(pf + cf).ok_or(custom(MATH))?;
    if net < min_sol {
        return Err(custom(SLIPPAGE));
    }
    cpi::transfer_checked(token_program, source, mint, curve_ata, seller, tokens, DECIMALS, &[])?;
    cpi::debit(curve_acct, seller, net)?;
    cpi::debit(curve_acct, fees, pf)?;
    cpi::debit(curve_acct, vault, cf)?;
    m.save(program_id, &r)?;
    msg!("sell {} tokens for {} lamports (−{} −{} fees)", tokens, net, pf, cf);
    Ok(())
}
