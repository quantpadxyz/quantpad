//! Bonding-curve arithmetic (constant product over virtual reserves), the launch parameters, and the
//! vanity check on mint addresses. Pure functions, no accounts.
//!
//! A coin starts with virtual reserves (VS, VT) and sells `real_token` tokens along x·y = k. When the last
//! one is sold the curve is complete; the SOL it raised and the tokens it kept back go into a Raydium CPMM
//! pool at the curve's final price.

use solana_program_error::ProgramError;

/// ConfigParams, 110 bytes, stored verbatim in Config.
///   0 trade_fee_bps u16 · 2 creator_fee_bps u16 · 4 paused u8 · 5 suffix_len u8 · 6 suffix [8]
///  14 create_fee u64 · 22 migrate_fee u64 · 30 migrate_bounty u64
///  38 virtual_sol u64 · 46 virtual_token u64 · 54 real_token u64 · 62 supply u64
///  70 max_open_delay i64 · 78 amm_config [32]
pub const PARAMS_BYTES: usize = 110;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub trade_fee_bps: u16,
    pub creator_fee_bps: u16,
    pub paused: bool,
    pub suffix_len: u8,
    pub suffix: [u8; 8],
    pub create_fee: u64,
    pub migrate_fee: u64,
    /// paid to whoever cranks the migration
    pub migrate_bounty: u64,
    pub virtual_sol: u64,
    pub virtual_token: u64,
    pub real_token: u64,
    pub supply: u64,
    pub max_open_delay: i64,
    pub amm_config: [u8; 32],
}

pub const MAX_FEE_BPS: u16 = 500;
pub const MAX_OPEN_DELAY: i64 = 7 * 24 * 3600;
pub const DECIMALS: u8 = 6;

impl Params {
    pub fn parse(d: &[u8]) -> Result<Self, ProgramError> {
        use crate::state::*;
        if d.len() != PARAMS_BYTES {
            return Err(ProgramError::InvalidInstructionData);
        }
        let p = Params {
            trade_fee_bps: rd_u16(d, 0),
            creator_fee_bps: rd_u16(d, 2),
            paused: d[4] != 0,
            suffix_len: d[5],
            suffix: rd(d, 6),
            create_fee: rd_u64(d, 14),
            migrate_fee: rd_u64(d, 22),
            migrate_bounty: rd_u64(d, 30),
            virtual_sol: rd_u64(d, 38),
            virtual_token: rd_u64(d, 46),
            real_token: rd_u64(d, 54),
            supply: rd_u64(d, 62),
            max_open_delay: rd_i64(d, 70),
            amm_config: rd(d, 78),
        };
        p.validate()?;
        Ok(p)
    }

    pub fn validate(&self) -> Result<(), ProgramError> {
        let bad = |c: bool| if c { Err(ProgramError::Custom(crate::error::BAD_PARAMS)) } else { Ok(()) };
        bad(self.trade_fee_bps > MAX_FEE_BPS || self.creator_fee_bps > MAX_FEE_BPS)?;
        bad(self.suffix_len > 8)?;
        bad(!self.suffix[..self.suffix_len as usize].iter().all(|c| digit(*c).is_some()))?;
        bad(self.suffix[self.suffix_len as usize..].iter().any(|c| *c != 0))?;
        bad(self.virtual_sol == 0 || self.real_token == 0)?;
        bad(self.real_token >= self.virtual_token || self.real_token >= self.supply)?;
        bad(self.max_open_delay < 0 || self.max_open_delay > MAX_OPEN_DELAY)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reserves {
    pub virtual_sol: u64,
    pub virtual_token: u64,
    pub real_sol: u64,
    pub real_token: u64,
}

fn ceil_div(a: u128, b: u128) -> u128 {
    a.div_ceil(b)
}

/// A fee, rounded up.
pub fn fee(amount: u64, bps: u16) -> u64 {
    ceil_div(amount as u128 * bps as u128, 10_000) as u64
}

/// Spend up to `sol_in` lamports (fees excluded) on the curve. Returns (tokens out, lamports actually used,
/// reserves after). Near the end the curve sells what is left and charges only what that costs.
/// Rounding favors the curve.
pub fn buy(r: Reserves, sol_in: u64) -> Option<(u64, u64, Reserves)> {
    if sol_in == 0 || r.real_token == 0 {
        return None;
    }
    let k = r.virtual_sol as u128 * r.virtual_token as u128;
    let vs = r.virtual_sol as u128 + sol_in as u128;
    let vt = ceil_div(k, vs);
    let mut out = r.virtual_token as u128 - vt;
    let mut used = sol_in as u128;
    if out >= r.real_token as u128 {
        out = r.real_token as u128;
        let vt = r.virtual_token as u128 - out;
        used = ceil_div(k, vt) - r.virtual_sol as u128;
    }
    if out == 0 {
        return None;
    }
    let (out, used) = (out as u64, u64::try_from(used).ok()?);
    Some((
        out,
        used,
        Reserves { virtual_sol: r.virtual_sol.checked_add(used)?, virtual_token: r.virtual_token - out, real_sol: r.real_sol.checked_add(used)?, real_token: r.real_token - out },
    ))
}

/// Sell `tokens_in` back. Returns (lamports out before fees, reserves after).
pub fn sell(r: Reserves, tokens_in: u64) -> Option<(u64, Reserves)> {
    if tokens_in == 0 {
        return None;
    }
    let k = r.virtual_sol as u128 * r.virtual_token as u128;
    let vt = r.virtual_token as u128 + tokens_in as u128;
    let vs = ceil_div(k, vt);
    let out = (r.virtual_sol as u128).checked_sub(vs)? as u64;
    if out == 0 || out > r.real_sol {
        return None;
    }
    Some((out, Reserves { virtual_sol: r.virtual_sol - out, virtual_token: u64::try_from(vt).ok()?, real_sol: r.real_sol - out, real_token: r.real_token.checked_add(tokens_in)? }))
}

/// Tokens that, paired with `sol`, open the pool at the curve's last price (VS / VT).
pub fn pool_tokens(r: &Reserves, sol: u64) -> u64 {
    (sol as u128 * r.virtual_token as u128 / r.virtual_sol as u128) as u64
}

pub const ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

fn digit(c: u8) -> Option<u64> {
    ALPHABET.iter().position(|a| *a == c).map(|i| i as u64)
}

/// Does the base58 form of `key` end with `suffix`? The last L characters of a base58 string are the
/// number's L lowest base-58 digits: compare key mod 58^L with the suffix's value. (58^8 < 2^47, so
/// everything fits a u64.)
pub fn has_suffix(key: &[u8; 32], suffix: &[u8]) -> bool {
    if suffix.is_empty() {
        return true;
    }
    if suffix.len() > 8 {
        return false;
    }
    let mut modulus = 1u64;
    let mut want = 0u64;
    for c in suffix {
        let Some(d) = digit(*c) else { return false };
        want = want * 58 + d;
        modulus *= 58;
    }
    let got = key.iter().fold(0u64, |acc, b| (acc * 256 + *b as u64) % modulus);
    got == want
}

#[cfg(test)]
mod tests {
    use super::*;

    const R0: Reserves = Reserves { virtual_sol: 30_000_000_000, virtual_token: 1_073_000_000_000_000, real_sol: 0, real_token: 793_100_000_000_000 };

    #[test]
    fn buy_then_sell_never_profits() {
        for sol in [1u64, 1_000, 10_000_000, 1_000_000_000, 40_000_000_000] {
            let (out, used, r1) = buy(R0, sol).unwrap();
            assert_eq!(used, sol);
            // dust can round to nothing on the way back: that is a refusal, not a loss for the curve
            let Some((back, r2)) = sell(r1, out) else { continue };
            assert!(back <= sol, "sol {sol} back {back}");
            assert!(r2.virtual_sol as u128 * r2.virtual_token as u128 >= R0.virtual_sol as u128 * R0.virtual_token as u128);
        }
    }

    #[test]
    fn the_curve_completes_near_85_sol() {
        let (out, used, r) = buy(R0, 1_000_000_000_000).unwrap();
        assert_eq!(out, R0.real_token);
        assert_eq!(r.real_token, 0);
        assert!((85_000_000_000..85_010_000_000).contains(&used), "{used}");
        // the reserved 206.9M tokens price the pool where the curve stopped
        let t = pool_tokens(&r, r.real_sol);
        assert!(t <= 206_900_000_000_000 && t > 206_800_000_000_000, "{t}");
    }

    #[test]
    fn suffix() {
        // 32 bytes whose base58 form ends in "Qday"
        let mut v = [0u8; 32];
        let want: u64 = b"Qday".iter().fold(0, |a, c| a * 58 + digit(*c).unwrap());
        v[24..].copy_from_slice(&(want + 58u64.pow(4) * 77).to_be_bytes());
        assert!(has_suffix(&v, b"Qday"));
        assert!(has_suffix(&v, b"day"));
        assert!(!has_suffix(&v, b"QDay"));
        assert!(!has_suffix(&v, b"Qda0"));
        // the System program is 32 zero bytes: "11111111111111111111111111111111"
        assert!(has_suffix(&[0u8; 32], b"1111"));
    }
}
