//! A whole launchpad lifetime, built by the TypeScript SDK (sdk/scripts/fixtures.mjs) and replayed here
//! transaction by transaction against the program, the real Token-2022 / SPL Token / ATA programs, and a
//! stand-in for Raydium CPMM (tests/common). Every master-key signature in it is a real SLH-DSA-SHA2-128s
//! signature by @noble/post-quantum, verified on-chain in steps.
mod common;

use quantpad::{cpi, raydium, state};
use solana_account::Account;
use solana_instruction::{AccountMeta, Instruction};
use solana_keypair::Keypair;
use solana_program_test::{processor, BanksClient, ProgramTest, ProgramTestContext};
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use solana_transaction::Transaction;
use std::collections::HashMap;
use std::str::FromStr;

type J = serde_json::Value;

fn pk(v: &J) -> Pubkey {
    Pubkey::from_str(v.as_str().unwrap()).unwrap()
}
fn num(v: &J) -> u64 {
    v.as_str().unwrap().parse().unwrap()
}
fn ix(v: &J) -> Instruction {
    let accounts = v["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| AccountMeta { pubkey: pk(&a["pubkey"]), is_signer: a["is_signer"].as_bool().unwrap(), is_writable: a["is_writable"].as_bool().unwrap() })
        .collect();
    Instruction { program_id: pk(&v["program_id"]), accounts, data: hex::decode(v["data"].as_str().unwrap()).unwrap() }
}
fn custom_code(e: &str) -> Option<u32> {
    let i = e.find("Custom(")? + 7;
    e[i..].split(')').next()?.parse().ok()
}
fn sys_account(lamports: u64) -> Account {
    Account { lamports, data: vec![], owner: Pubkey::default(), executable: false, rent_epoch: 0 }
}
async fn account(b: &mut BanksClient, k: Pubkey) -> Option<Account> {
    b.get_account(k).await.unwrap()
}
async fn token_amount(b: &mut BanksClient, k: Pubkey) -> u64 {
    let a = account(b, k).await.expect("token account");
    u64::from_le_bytes(a.data[64..72].try_into().unwrap())
}

struct Run {
    ctx: ProgramTestContext,
    slot: u64,
    keys: HashMap<String, Keypair>,
}

impl Run {
    async fn step(&mut self, s: &J) {
        let label = s["label"].as_str().unwrap();
        let ixs: Vec<Instruction> = s["ixs"].as_array().unwrap().iter().map(ix).collect();
        let signers: Vec<&Keypair> = s["signers"].as_array().unwrap().iter().map(|n| &self.keys[n.as_str().unwrap()]).collect();
        self.slot += 1;
        self.ctx.warp_to_slot(self.slot).unwrap();
        let bh = self.ctx.banks_client.get_latest_blockhash().await.unwrap();
        let tx = Transaction::new_signed_with_payer(&ixs, Some(&signers[0].pubkey()), &signers, bh);
        let size = 1 + 64 * tx.signatures.len() + tx.message_data().len();
        assert!(size <= 1232, "{label}: {size} bytes");
        let res = self.ctx.banks_client.process_transaction(tx).await;
        match (&s["expect"], res) {
            (J::String(ok), Ok(())) if ok == "ok" => {}
            (J::String(_), Err(e)) => panic!("{label}: {e:?}"),
            (J::Number(code), Err(e)) => assert_eq!(custom_code(&format!("{e:?}")), Some(code.as_u64().unwrap() as u32), "{label}: {e:?}"),
            (J::Number(code), Ok(())) => panic!("{label}: expected error {code}, it went through"),
            (other, _) => panic!("{label}: bad expectation {other}"),
        }
    }
}

#[tokio::test]
async fn a_coin_from_registration_to_raydium() {
    let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/flow.json")).expect("cd sdk && npm run fixtures");
    let f: J = serde_json::from_str(&raw).unwrap();
    let pid = pk(&f["program_id"]);
    let keys: HashMap<String, Keypair> =
        f["secrets"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), Keypair::try_from(hex::decode(v.as_str().unwrap()).unwrap().as_slice()).unwrap())).collect();
    let sol = 1_000_000_000u64;

    let mut pt = ProgramTest::new("quantpad", pid, processor!(quantpad::process_instruction));
    pt.prefer_bpf(false);
    pt.add_program("raydium_cpmm_stand_in", raydium::CPMM, processor!(common::process));
    for n in ["authority", "payer", "trader"] {
        pt.add_account(keys[n].pubkey(), sys_account(1_000 * sol));
    }
    // the program's ProgramData, naming the upgrade authority (init_config checks it)
    let (program_data, _) = Pubkey::find_program_address(&[pid.as_ref()], &cpi::LOADER_UPGRADEABLE);
    let mut pd = vec![3, 0, 0, 0];
    pd.extend_from_slice(&[0u8; 8]);
    pd.push(1);
    pd.extend_from_slice(keys["authority"].pubkey().as_ref());
    pt.add_account(program_data, Account { lamports: sol, data: pd, owner: cpi::LOADER_UPGRADEABLE, executable: false, rent_epoch: 0 });
    // Raydium's AMM config: create-pool fee at offset 36
    let mut amm = vec![0u8; 64];
    amm[36..44].copy_from_slice(&num(&f["create_pool_fee"]).to_le_bytes());
    pt.add_account(pk(&f["amm_config"]), Account { lamports: sol, data: amm, owner: raydium::CPMM, executable: false, rent_epoch: 0 });
    // the native mint, if the test genesis lacks it
    let mut wsol = vec![0u8; 82];
    wsol[44] = 9;
    wsol[45] = 1;
    pt.add_account(cpi::WSOL_MINT, Account { lamports: sol, data: wsol, owner: cpi::TOKEN_PROGRAM, executable: false, rent_epoch: 0 });

    let ctx = pt.start_with_context().await;
    let mut run = Run { ctx, slot: 1, keys };
    let mint = pk(&f["mint"]);
    let curve = pk(&f["curve"]);
    let vault = pk(&f["vault"]);
    let identity = pk(&f["identity"]);
    let trader = run.keys["trader"].pubkey();
    let authority = run.keys["authority"].pubkey();
    let e = &f["expect"];
    let mut authority_before = 0;

    for s in f["steps"].as_array().unwrap() {
        let label = s["label"].as_str().unwrap();
        if label.starts_with("admin: withdraw") {
            authority_before = run.ctx.banks_client.get_balance(authority).await.unwrap();
        }
        run.step(s).await;
        let b = &mut run.ctx.banks_client;
        match label {
            "register" => {
                let id = account(b, identity).await.expect("identity");
                assert_eq!(id.data.len(), state::identity::SIZE);
                assert_eq!(hex::encode(&id.data[48..80]), f["slh_pk"].as_str().unwrap());
                assert!(account(b, vault).await.is_some(), "vault funded");
            }
            "create coin" => {
                assert!(mint.to_string().ends_with("Qd"));
                let m = account(b, mint).await.expect("mint");
                assert_eq!(m.owner, cpi::TOKEN_2022_PROGRAM);
                assert_eq!(&m.data[0..4], &[0, 0, 0, 0], "mint authority revoked");
                assert_eq!(&m.data[46..50], &[0, 0, 0, 0], "no freeze authority");
                let text = String::from_utf8_lossy(&m.data);
                for needle in ["Q-Day", "QDAY", "pq_scheme", "SLH-DSA-SHA2-128s", "pq_root", "pq_seal", "quantum_seed"] {
                    assert!(text.contains(needle), "metadata has {needle}");
                }
                let c = account(b, curve).await.expect("curve");
                assert_eq!(c.data[state::curve::STATUS], state::curve::TRADING);
                let seal = Pubkey::new_from_array(c.data[112..144].try_into().unwrap());
                let st = account(b, seal).await.expect("seal");
                assert_eq!(st.data[state::stage::STATE], state::stage::SEALED);
                let vault_ata = cpi::ata_address(&vault, &mint, &cpi::TOKEN_2022_PROGRAM);
                assert_eq!(token_amount(b, vault_ata).await, num(&e["dev_tokens"]), "dev buy in the vault");
                // QUANTPAD_SNAPSHOT=1: save the coin's accounts for the SDK's verifier test (sdk/test)
                if std::env::var("QUANTPAD_SNAPSHOT").is_ok() {
                    let config = Pubkey::find_program_address(&[state::SEED_CONFIG], &pid).0;
                    let mut snap = serde_json::Map::new();
                    for k in [config, curve, mint, identity, seal] {
                        let a = account(b, k).await.unwrap();
                        snap.insert(k.to_string(), serde_json::json!({ "owner": a.owner.to_string(), "data": hex::encode(&a.data) }));
                    }
                    let out = serde_json::json!({ "program_id": pid.to_string(), "mint": mint.to_string(), "accounts": snap });
                    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/snapshot.json"), serde_json::to_string_pretty(&out).unwrap()).unwrap();
                }
            }
            "trader: sell half" => {
                let a = cpi::ata_address(&trader, &mint, &cpi::TOKEN_2022_PROGRAM);
                assert_eq!(token_amount(b, a).await, num(&e["trader_tokens_after_sell"]));
            }
            "trader: buy the rest" => {
                let c = account(b, curve).await.unwrap();
                assert_eq!(c.data[state::curve::STATUS], state::curve::COMPLETE);
                assert_eq!(u64::from_le_bytes(c.data[160..168].try_into().unwrap()), num(&e["real_sol_complete"]));
            }
            "migrate to Raydium CPMM" => {
                let c = account(b, curve).await.unwrap();
                assert_eq!(c.data[state::curve::STATUS], state::curve::MIGRATED);
                let pool = run.keys["pool"].pubkey();
                assert_eq!(&c.data[264..296], pool.as_ref());
                let coin_first = mint.to_bytes() < cpi::WSOL_MINT.to_bytes();
                let vault_of = |m: &Pubkey| raydium::pda(&[raydium::POOL_VAULT_SEED, pool.as_ref(), m.as_ref()]);
                assert_eq!(token_amount(b, vault_of(&mint)).await, num(&e["pool_tokens"]));
                assert_eq!(token_amount(b, vault_of(&cpi::WSOL_MINT)).await, num(&e["pool_sol"]));
                let migrator = Pubkey::find_program_address(&[state::SEED_MIGRATOR], &pid).0;
                assert!(account(b, migrator).await.is_none(), "migrator swept");
                let lp_mint = raydium::pda(&[raydium::POOL_LP_MINT_SEED, pool.as_ref()]);
                let lp = account(b, lp_mint).await.unwrap();
                assert_eq!(u64::from_le_bytes(lp.data[36..44].try_into().unwrap()), 0, "every LP token burned");
                let curve_ata = cpi::ata_address(&curve, &mint, &cpi::TOKEN_2022_PROGRAM);
                assert_eq!(token_amount(b, curve_ata).await, 0, "leftover burned");
                let _ = coin_first;
            }
            l if l.starts_with("admin: withdraw") => {
                assert_eq!(b.get_balance(authority).await.unwrap(), authority_before + sol);
            }
            _ => {}
        }
    }
    let id = account(&mut run.ctx.banks_client, identity).await.unwrap();
    assert_eq!(u32::from_le_bytes(id.data[124..128].try_into().unwrap()), 1, "generation 1");
    assert_eq!(u32::from_le_bytes(id.data[12..16].try_into().unwrap()), 1, "one leaf spent on the new tree");
}
