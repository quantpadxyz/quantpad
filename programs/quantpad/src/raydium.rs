//! Raydium CP-Swap (CPMM): where a completed curve's liquidity goes. Only `initialize` is used.
//!
//! Source: github.com/raydium-io/raydium-cp-swap, programs/cp-swap/src/instructions/initialize.rs.
//! The pool creator pays the pool's rent and the create-pool fee (a system transfer, so it must be a
//! system-owned account: here the program's migrator PDA). The pool address is a fresh keypair, not the
//! canonical PDA, so nobody can create the coin's pool ahead of the migration.

use crate::cpi::{invoke_signed, Meta};
use solana_account_info::AccountInfo;
use solana_program_error::ProgramResult;
use solana_pubkey::Pubkey;

#[cfg(not(feature = "devnet"))]
pub const CPMM: Pubkey = Pubkey::from_str_const("CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C");
#[cfg(feature = "devnet")]
pub const CPMM: Pubkey = Pubkey::from_str_const("DRaycpLY18LhpbydsBWbVJtxpNv9oXPgjRSfpF2bWpYb");

#[cfg(not(feature = "devnet"))]
pub const CREATE_POOL_FEE_RECEIVER: Pubkey = Pubkey::from_str_const("DNXgeM9EiiaAbaWvwjHj9fQQLAX5ZsfHyvmYUNRAdNC8");
#[cfg(feature = "devnet")]
pub const CREATE_POOL_FEE_RECEIVER: Pubkey = Pubkey::from_str_const("3oE58BKVt8KuYkGxx8zBojugnymWmBiyafWgMrnb6eYy");

pub const AUTH_SEED: &[u8] = b"vault_and_lp_mint_auth_seed";
pub const POOL_LP_MINT_SEED: &[u8] = b"pool_lp_mint";
pub const POOL_VAULT_SEED: &[u8] = b"pool_vault";
pub const OBSERVATION_SEED: &[u8] = b"observation";

/// sha256("global:initialize")[..8]
pub const INITIALIZE: [u8; 8] = [175, 175, 109, 31, 13, 152, 155, 237];

/// AmmConfig: 8 discriminator, bump u8, disable_create_pool bool, index u16, trade/protocol/fund fee rates
/// (u64 × 3), then create_pool_fee u64.
pub const AMM_CONFIG_DISABLED: usize = 9;
pub const AMM_CONFIG_CREATE_POOL_FEE: usize = 36;

/// Lamports the creator needs on top of the create-pool fee: rent for the pool state, the observation
/// account, the LP mint, two vaults and the creator's LP account (≈ 0.04 SOL), with headroom.
pub const POOL_RENT_BUDGET: u64 = 60_000_000;

/// The 20 accounts of `initialize`, in order.
pub struct Initialize<'a, 'b> {
    pub creator: &'b AccountInfo<'a>,
    pub amm_config: &'b AccountInfo<'a>,
    pub authority: &'b AccountInfo<'a>,
    pub pool_state: &'b AccountInfo<'a>,
    pub token_0_mint: &'b AccountInfo<'a>,
    pub token_1_mint: &'b AccountInfo<'a>,
    pub lp_mint: &'b AccountInfo<'a>,
    pub creator_token_0: &'b AccountInfo<'a>,
    pub creator_token_1: &'b AccountInfo<'a>,
    pub creator_lp_token: &'b AccountInfo<'a>,
    pub token_0_vault: &'b AccountInfo<'a>,
    pub token_1_vault: &'b AccountInfo<'a>,
    pub create_pool_fee: &'b AccountInfo<'a>,
    pub observation_state: &'b AccountInfo<'a>,
    pub token_program: &'b AccountInfo<'a>,
    pub token_0_program: &'b AccountInfo<'a>,
    pub token_1_program: &'b AccountInfo<'a>,
    pub associated_token_program: &'b AccountInfo<'a>,
    pub system_program: &'b AccountInfo<'a>,
    pub rent: &'b AccountInfo<'a>,
}

impl<'a, 'b> Initialize<'a, 'b> {
    pub fn invoke(&self, cpmm: &AccountInfo<'a>, amount_0: u64, amount_1: u64, open_time: u64, creator_seeds: &[&[u8]]) -> ProgramResult {
        let mut data = INITIALIZE.to_vec();
        data.extend_from_slice(&amount_0.to_le_bytes());
        data.extend_from_slice(&amount_1.to_le_bytes());
        data.extend_from_slice(&open_time.to_le_bytes());
        let metas = [
            Meta::ws(self.creator),
            Meta::r(self.amm_config),
            Meta::r(self.authority),
            Meta::ws(self.pool_state),
            Meta::r(self.token_0_mint),
            Meta::r(self.token_1_mint),
            Meta::w(self.lp_mint),
            Meta::w(self.creator_token_0),
            Meta::w(self.creator_token_1),
            Meta::w(self.creator_lp_token),
            Meta::w(self.token_0_vault),
            Meta::w(self.token_1_vault),
            Meta::w(self.create_pool_fee),
            Meta::w(self.observation_state),
            Meta::r(self.token_program),
            Meta::r(self.token_0_program),
            Meta::r(self.token_1_program),
            Meta::r(self.associated_token_program),
            Meta::r(self.system_program),
            Meta::r(self.rent),
        ];
        let infos = [
            self.creator.clone(),
            self.amm_config.clone(),
            self.authority.clone(),
            self.pool_state.clone(),
            self.token_0_mint.clone(),
            self.token_1_mint.clone(),
            self.lp_mint.clone(),
            self.creator_token_0.clone(),
            self.creator_token_1.clone(),
            self.creator_lp_token.clone(),
            self.token_0_vault.clone(),
            self.token_1_vault.clone(),
            self.create_pool_fee.clone(),
            self.observation_state.clone(),
            self.token_program.clone(),
            self.token_0_program.clone(),
            self.token_1_program.clone(),
            self.associated_token_program.clone(),
            self.system_program.clone(),
            self.rent.clone(),
            cpmm.clone(),
        ];
        invoke_signed(&CPMM, &metas, data, &infos, &[creator_seeds])
    }
}

pub fn pda(seeds: &[&[u8]]) -> Pubkey {
    Pubkey::find_program_address(seeds, &CPMM).0
}
