//! Cross-program calls, hand-encoded: System, SPL Token / Token-2022, the Associated Token Account program
//! and the Token-2022 metadata interface. On-chain they go through `solana-cpi`; in native tests through
//! the runtime's syscall stubs (program-test).

use solana_account_info::AccountInfo;
use solana_program_error::{ProgramError, ProgramResult};
use solana_pubkey::Pubkey;

pub const SYSTEM_PROGRAM: Pubkey = Pubkey::new_from_array([0u8; 32]);
pub const TOKEN_PROGRAM: Pubkey = Pubkey::from_str_const("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
pub const TOKEN_2022_PROGRAM: Pubkey = Pubkey::from_str_const("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");
pub const ATA_PROGRAM: Pubkey = Pubkey::from_str_const("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL");
pub const WSOL_MINT: Pubkey = Pubkey::from_str_const("So11111111111111111111111111111111111111112");
pub const RENT_SYSVAR: Pubkey = Pubkey::from_str_const("SysvarRent111111111111111111111111111111111");
pub const LOADER_UPGRADEABLE: Pubkey = Pubkey::from_str_const("BPFLoaderUpgradeab1e11111111111111111111111");

pub struct Meta {
    pub key: Pubkey,
    pub signer: bool,
    pub writable: bool,
}
impl Meta {
    pub fn w(a: &AccountInfo) -> Self {
        Meta { key: *a.key, signer: false, writable: true }
    }
    pub fn r(a: &AccountInfo) -> Self {
        Meta { key: *a.key, signer: false, writable: false }
    }
    pub fn ws(a: &AccountInfo) -> Self {
        Meta { key: *a.key, signer: true, writable: true }
    }
    pub fn rs(a: &AccountInfo) -> Self {
        Meta { key: *a.key, signer: true, writable: false }
    }
}

pub fn invoke_signed(program: &Pubkey, metas: &[Meta], data: Vec<u8>, infos: &[AccountInfo], seeds: &[&[&[u8]]]) -> ProgramResult {
    let ix = solana_instruction::Instruction {
        program_id: *program,
        accounts: metas.iter().map(|m| solana_instruction::AccountMeta { pubkey: m.key, is_signer: m.signer, is_writable: m.writable }).collect(),
        data,
    };
    #[cfg(target_os = "solana")]
    {
        solana_cpi::invoke_signed(&ix, infos, seeds)
    }
    #[cfg(not(target_os = "solana"))]
    {
        solana_sysvar::program_stubs::sol_invoke_signed(&ix, infos, seeds)
    }
}

fn sys(tag: u32, rest: &[u8]) -> Vec<u8> {
    let mut d = Vec::with_capacity(4 + rest.len());
    d.extend_from_slice(&tag.to_le_bytes());
    d.extend_from_slice(rest);
    d
}

/// SOL from `from` (a wallet, or a system-owned PDA signing through `seeds`) to `to`.
pub fn transfer<'a>(from: &AccountInfo<'a>, to: &AccountInfo<'a>, system: &AccountInfo<'a>, lamports: u64, seeds: &[&[&[u8]]]) -> ProgramResult {
    if lamports == 0 {
        return Ok(());
    }
    invoke_signed(&SYSTEM_PROGRAM, &[Meta::ws(from), Meta::w(to)], sys(2, &lamports.to_le_bytes()), &[from.clone(), to.clone(), system.clone()], seeds)
}

/// A SOL transfer whose instruction also lists `also` (read-only, unused by the System program). The runtime
/// only learns about lamports this program moved directly (`debit`) when the account appears in a CPI; listing
/// it here keeps every later CPI balanced.
pub fn transfer_noting<'a>(from: &AccountInfo<'a>, to: &AccountInfo<'a>, system: &AccountInfo<'a>, lamports: u64, seeds: &[&[&[u8]]], also: &AccountInfo<'a>) -> ProgramResult {
    invoke_signed(&SYSTEM_PROGRAM, &[Meta::ws(from), Meta::w(to), Meta::r(also)], sys(2, &lamports.to_le_bytes()), &[from.clone(), to.clone(), also.clone(), system.clone()], seeds)
}

/// Lamports out of an account this program owns (no CPI: the runtime lets an owner debit its accounts).
pub fn debit(from: &AccountInfo, to: &AccountInfo, lamports: u64) -> ProgramResult {
    if lamports == 0 {
        return Ok(());
    }
    let mut f = from.try_borrow_mut_lamports()?;
    let mut t = to.try_borrow_mut_lamports()?;
    **f = f.checked_sub(lamports).ok_or(ProgramError::InsufficientFunds)?;
    **t = t.checked_add(lamports).ok_or(ProgramError::ArithmeticOverflow)?;
    Ok(())
}

/// A new account at `acct`, owned by `owner`, paid by `payer`. `acct` signs either as a keypair in the
/// transaction or as a PDA through `seeds`. Works even if someone sent lamports to the address first
/// (create_account would refuse it): top up, allocate, assign.
pub fn create<'a>(payer: &AccountInfo<'a>, acct: &AccountInfo<'a>, system: &AccountInfo<'a>, owner: &Pubkey, space: usize, lamports: u64, seeds: &[&[&[u8]]]) -> ProgramResult {
    if acct.data_len() != 0 || *acct.owner != SYSTEM_PROGRAM {
        return Err(ProgramError::AccountAlreadyInitialized);
    }
    if acct.lamports() == 0 {
        let mut rest = Vec::with_capacity(48);
        rest.extend_from_slice(&lamports.to_le_bytes());
        rest.extend_from_slice(&(space as u64).to_le_bytes());
        rest.extend_from_slice(owner.as_ref());
        return invoke_signed(&SYSTEM_PROGRAM, &[Meta::ws(payer), Meta::ws(acct)], sys(0, &rest), &[payer.clone(), acct.clone(), system.clone()], seeds);
    }
    transfer(payer, acct, system, lamports.saturating_sub(acct.lamports()), &[])?;
    invoke_signed(&SYSTEM_PROGRAM, &[Meta::ws(acct)], sys(8, &(space as u64).to_le_bytes()), &[acct.clone(), system.clone()], seeds)?;
    invoke_signed(&SYSTEM_PROGRAM, &[Meta::ws(acct)], sys(1, owner.as_ref()), &[acct.clone(), system.clone()], seeds)
}

// ---- SPL Token / Token-2022 ------------------------------------------------------------------------

fn token_ix<'a>(program: &AccountInfo<'a>, metas: &[Meta], data: Vec<u8>, infos: &[AccountInfo<'a>], seeds: &[&[&[u8]]]) -> ProgramResult {
    let mut all = infos.to_vec();
    all.push(program.clone());
    invoke_signed(program.key, metas, data, &all, seeds)
}

fn tag_u64(tag: u8, v: u64) -> Vec<u8> {
    let mut d = vec![tag];
    d.extend_from_slice(&v.to_le_bytes());
    d
}

/// transfer_checked (12)
pub fn transfer_checked<'a>(
    tp: &AccountInfo<'a>,
    source: &AccountInfo<'a>,
    mint: &AccountInfo<'a>,
    dest: &AccountInfo<'a>,
    authority: &AccountInfo<'a>,
    amount: u64,
    decimals: u8,
    seeds: &[&[&[u8]]],
) -> ProgramResult {
    let mut d = tag_u64(12, amount);
    d.push(decimals);
    token_ix(tp, &[Meta::w(source), Meta::r(mint), Meta::w(dest), Meta::rs(authority)], d, &[source.clone(), mint.clone(), dest.clone(), authority.clone()], seeds)
}

/// mint_to (7)
pub fn mint_to<'a>(tp: &AccountInfo<'a>, mint: &AccountInfo<'a>, dest: &AccountInfo<'a>, authority: &AccountInfo<'a>, amount: u64, seeds: &[&[&[u8]]]) -> ProgramResult {
    token_ix(tp, &[Meta::w(mint), Meta::w(dest), Meta::rs(authority)], tag_u64(7, amount), &[mint.clone(), dest.clone(), authority.clone()], seeds)
}

/// burn (8)
pub fn burn<'a>(tp: &AccountInfo<'a>, account: &AccountInfo<'a>, mint: &AccountInfo<'a>, authority: &AccountInfo<'a>, amount: u64, seeds: &[&[&[u8]]]) -> ProgramResult {
    if amount == 0 {
        return Ok(());
    }
    token_ix(tp, &[Meta::w(account), Meta::w(mint), Meta::rs(authority)], tag_u64(8, amount), &[account.clone(), mint.clone(), authority.clone()], seeds)
}

/// close_account (9): the rent goes to `dest`
pub fn close_account<'a>(tp: &AccountInfo<'a>, account: &AccountInfo<'a>, dest: &AccountInfo<'a>, owner: &AccountInfo<'a>, seeds: &[&[&[u8]]]) -> ProgramResult {
    token_ix(tp, &[Meta::w(account), Meta::w(dest), Meta::rs(owner)], vec![9], &[account.clone(), dest.clone(), owner.clone()], seeds)
}

/// set_authority (6) to None. kind 0 = mint tokens, 1 = freeze account
pub fn revoke<'a>(tp: &AccountInfo<'a>, mint: &AccountInfo<'a>, authority: &AccountInfo<'a>, kind: u8, seeds: &[&[&[u8]]]) -> ProgramResult {
    token_ix(tp, &[Meta::w(mint), Meta::rs(authority)], vec![6, kind, 0], &[mint.clone(), authority.clone()], seeds)
}

/// sync_native (17)
pub fn sync_native<'a>(tp: &AccountInfo<'a>, account: &AccountInfo<'a>) -> ProgramResult {
    token_ix(tp, &[Meta::w(account)], vec![17], core::slice::from_ref(account), &[])
}

/// initialize_mint2 (20) with no freeze authority
pub fn initialize_mint2<'a>(tp: &AccountInfo<'a>, mint: &AccountInfo<'a>, authority: &Pubkey, decimals: u8) -> ProgramResult {
    let mut d = vec![20, decimals];
    d.extend_from_slice(authority.as_ref());
    d.push(0);
    token_ix(tp, &[Meta::w(mint)], d, core::slice::from_ref(mint), &[])
}

/// Token-2022 metadata pointer: initialize (39, 0), no authority, pointing at the mint itself
pub fn metadata_pointer<'a>(tp: &AccountInfo<'a>, mint: &AccountInfo<'a>) -> ProgramResult {
    let mut d = vec![39, 0];
    d.extend_from_slice(&[0u8; 32]);
    d.extend_from_slice(mint.key.as_ref());
    token_ix(tp, &[Meta::w(mint)], d, core::slice::from_ref(mint), &[])
}

fn borsh_str(d: &mut Vec<u8>, s: &[u8]) {
    d.extend_from_slice(&(s.len() as u32).to_le_bytes());
    d.extend_from_slice(s);
}

const MD_INITIALIZE: [u8; 8] = [210, 225, 30, 162, 88, 184, 77, 141];
const MD_UPDATE_FIELD: [u8; 8] = [221, 233, 49, 45, 181, 202, 220, 200];
const MD_UPDATE_AUTHORITY: [u8; 8] = [215, 228, 166, 228, 84, 100, 86, 123];

/// Token metadata, stored in the mint: name, symbol, uri; `authority` is both mint and update authority.
pub fn metadata_initialize<'a>(
    tp: &AccountInfo<'a>,
    mint: &AccountInfo<'a>,
    authority: &AccountInfo<'a>,
    name: &[u8],
    symbol: &[u8],
    uri: &[u8],
    seeds: &[&[&[u8]]],
) -> ProgramResult {
    let mut d = MD_INITIALIZE.to_vec();
    borsh_str(&mut d, name);
    borsh_str(&mut d, symbol);
    borsh_str(&mut d, uri);
    token_ix(tp, &[Meta::w(mint), Meta::r(authority), Meta::r(mint), Meta::rs(authority)], d, &[mint.clone(), authority.clone()], seeds)
}

/// One additional metadata field (key → value).
pub fn metadata_field<'a>(tp: &AccountInfo<'a>, mint: &AccountInfo<'a>, authority: &AccountInfo<'a>, key: &[u8], value: &[u8], seeds: &[&[&[u8]]]) -> ProgramResult {
    let mut d = MD_UPDATE_FIELD.to_vec();
    d.push(3); // Field::Key
    borsh_str(&mut d, key);
    borsh_str(&mut d, value);
    token_ix(tp, &[Meta::w(mint), Meta::rs(authority)], d, &[mint.clone(), authority.clone()], seeds)
}

/// Freeze the metadata: update authority → None.
pub fn metadata_freeze<'a>(tp: &AccountInfo<'a>, mint: &AccountInfo<'a>, authority: &AccountInfo<'a>, seeds: &[&[&[u8]]]) -> ProgramResult {
    let mut d = MD_UPDATE_AUTHORITY.to_vec();
    d.extend_from_slice(&[0u8; 32]);
    token_ix(tp, &[Meta::w(mint), Meta::rs(authority)], d, &[mint.clone(), authority.clone()], seeds)
}

/// The associated token account of (owner, mint) under `tp`.
pub fn ata_address(owner: &Pubkey, mint: &Pubkey, tp: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[owner.as_ref(), tp.as_ref(), mint.as_ref()], &ATA_PROGRAM).0
}

/// Create the associated token account if it does not exist (CreateIdempotent).
#[allow(clippy::too_many_arguments)]
pub fn create_ata<'a>(
    payer: &AccountInfo<'a>,
    ata: &AccountInfo<'a>,
    owner: &AccountInfo<'a>,
    mint: &AccountInfo<'a>,
    system: &AccountInfo<'a>,
    tp: &AccountInfo<'a>,
    ata_program: &AccountInfo<'a>,
    seeds: &[&[&[u8]]],
) -> ProgramResult {
    invoke_signed(
        &ATA_PROGRAM,
        &[Meta::ws(payer), Meta::w(ata), Meta::r(owner), Meta::r(mint), Meta::r(system), Meta::r(tp)],
        vec![1],
        &[payer.clone(), ata.clone(), owner.clone(), mint.clone(), system.clone(), tp.clone(), ata_program.clone()],
        seeds,
    )
}

/// Amount held by a token account (SPL Token and Token-2022 share the first 165 bytes).
pub fn token_amount(acct: &AccountInfo) -> Result<u64, ProgramError> {
    let d = acct.try_borrow_data()?;
    if d.len() < 165 {
        return Err(ProgramError::InvalidAccountData);
    }
    Ok(u64::from_le_bytes(d[64..72].try_into().unwrap()))
}

/// Mint and owner of a token account.
pub fn token_mint_owner(acct: &AccountInfo) -> Result<(Pubkey, Pubkey), ProgramError> {
    let d = acct.try_borrow_data()?;
    if d.len() < 165 {
        return Err(ProgramError::InvalidAccountData);
    }
    Ok((Pubkey::new_from_array(d[0..32].try_into().unwrap()), Pubkey::new_from_array(d[32..64].try_into().unwrap())))
}

/// Hex, for metadata values.
pub fn hex(bytes: &[u8]) -> Vec<u8> {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut out = Vec::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(H[(b >> 4) as usize]);
        out.push(H[(b & 15) as usize]);
    }
    out
}
