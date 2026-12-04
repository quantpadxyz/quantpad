//! Stages: where a 7,856-byte SLH-DSA signature is written in pieces and verified in steps.
//!
//!   stage_open    create PDA ["stage", owner, key] for (slh_pk, msg)       1 transaction
//!   stage_write   copy signature bytes in at an offset                      ~8 transactions
//!   stage_verify  run verification steps: FORS first, then one hypertree    2–4 transactions
//!                 layer per step (7 layers)
//!   (consume)     register / rotate / create_coin check the verified stage
//!   stage_close   give the rent back (not for a launch's seal)

use super::*;
use crate::cpi::{self, SYSTEM_PROGRAM};
use crate::slh;
use solana_msg::msg;

/// 1 stage_open — data: key [32] ‖ slh_pk [32] ‖ msg [32]
/// accounts: owner (signer, writable) · stage PDA ["stage", owner, key] (writable) · system program
pub fn open(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [owner, stage_acct, system, ..] = accounts else { return Err(ProgramError::NotEnoughAccountKeys) };
    if !owner.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if *system.key != SYSTEM_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    if data.len() != 96 {
        return Err(custom(BAD_DATA));
    }
    let key = &data[0..32];
    let (addr, bump) = Pubkey::find_program_address(&[SEED_STAGE, owner.key.as_ref(), key], program_id);
    if addr != *stage_acct.key {
        return Err(custom(BAD_PDA));
    }
    let lamports = crate::rent()?.minimum_balance(stage::SIZE);
    cpi::create(owner, stage_acct, system, program_id, stage::SIZE, lamports, &[&[SEED_STAGE, owner.key.as_ref(), key, &[bump]]])?;
    let mut d = stage_acct.try_borrow_mut_data()?;
    start(&mut d, stage::DISC);
    d[stage::BUMP] = bump;
    wr(&mut d, stage::OWNER, owner.key.as_ref());
    wr(&mut d, stage::KEY, key);
    wr(&mut d, stage::SLH_PK, &data[32..64]);
    wr(&mut d, stage::MSG, &data[64..96]);
    Ok(())
}

/// 2 stage_write — data: offset u16 ‖ bytes
/// accounts: owner (signer) · stage (writable)
pub fn write(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [owner, stage_acct, ..] = accounts else { return Err(ProgramError::NotEnoughAccountKeys) };
    if !owner.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if data.len() < 3 {
        return Err(custom(BAD_DATA));
    }
    let offset = rd_u16(data, 0) as usize;
    let bytes = &data[2..];
    if offset + bytes.len() > slh::SIG_BYTES {
        return Err(custom(BAD_DATA));
    }
    let mut d = data_of(program_id, stage_acct, stage::DISC, stage::SIZE)?;
    if rd::<32>(&d, stage::OWNER) != owner.key.to_bytes() {
        return Err(custom(BAD_STAGE));
    }
    if d[stage::STATE] != stage::WRITING {
        return Err(custom(STAGE_STATE));
    }
    wr(&mut d, stage::SIG + offset, bytes);
    Ok(())
}

/// 3 stage_verify — data: steps u8 (the first step hashes the message and checks FORS; each later step
/// climbs one hypertree layer; 8 steps in all)
/// accounts: stage (writable)
pub fn verify(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [stage_acct, ..] = accounts else { return Err(ProgramError::NotEnoughAccountKeys) };
    let steps = *data.first().ok_or(custom(BAD_DATA))?;
    let mut d = data_of(program_id, stage_acct, stage::DISC, stage::SIZE)?;
    let pk: [u8; 32] = rd(&d, stage::SLH_PK);
    for _ in 0..steps {
        match d[stage::STATE] {
            stage::WRITING => {
                let m: [u8; 32] = rd(&d, stage::MSG);
                let p = slh::begin(&pk, &m, &d[stage::SIG..]);
                save(&mut d, &p);
                d[stage::STATE] = stage::VERIFYING;
            }
            stage::VERIFYING => {
                let p = slh::layer(&pk, &d[stage::SIG..], load(&d));
                save(&mut d, &p);
                if p.layer as usize == slh::D {
                    if !slh::done(&pk, &p) {
                        msg!("slh-dsa: signature does not lead to the public key's root");
                        return Err(custom(BAD_SIGNATURE));
                    }
                    d[stage::STATE] = stage::VERIFIED;
                    msg!("slh-dsa: verified");
                }
            }
            _ => break,
        }
    }
    Ok(())
}

fn save(d: &mut [u8], p: &slh::Progress) {
    wr(d, stage::NODE, &p.node);
    wr(d, stage::IDX_TREE, &p.idx_tree.to_le_bytes());
    wr(d, stage::IDX_LEAF, &p.idx_leaf.to_le_bytes());
    d[stage::LAYER] = p.layer;
}

fn load(d: &[u8]) -> slh::Progress {
    slh::Progress { node: rd(d, stage::NODE), idx_tree: rd_u64(d, stage::IDX_TREE), idx_leaf: rd_u32(d, stage::IDX_LEAF), layer: d[stage::LAYER] }
}

/// 4 stage_close — accounts: owner (signer, writable) · stage (writable). A launch's seal stays.
pub fn close(program_id: &Pubkey, accounts: &[AccountInfo], _data: &[u8]) -> ProgramResult {
    let [owner, stage_acct, ..] = accounts else { return Err(ProgramError::NotEnoughAccountKeys) };
    if !owner.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    {
        let d = data_of(program_id, stage_acct, stage::DISC, stage::SIZE)?;
        if rd::<32>(&d, stage::OWNER) != owner.key.to_bytes() {
            return Err(custom(BAD_STAGE));
        }
        if d[stage::STATE] == stage::SEALED {
            return Err(custom(STAGE_STATE));
        }
    }
    close_account(stage_acct, owner)
}
