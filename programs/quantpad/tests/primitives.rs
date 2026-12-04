//! The two signature schemes against vectors made elsewhere:
//! * SLH-DSA-SHA2-128s signatures by @noble/post-quantum (an independent FIPS 205 implementation);
//! * PQX signatures by the TypeScript SDK.
use quantpad::{hash, pqx, slh};

fn fixture(name: &str) -> serde_json::Value {
    let p = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}
fn h(v: &serde_json::Value) -> Vec<u8> {
    hex::decode(v.as_str().unwrap()).unwrap()
}

#[test]
fn slh_dsa_verifies_noble_signatures() {
    let f = fixture("slh_vectors.json");
    let pk: [u8; 32] = h(&f["pk"]).try_into().unwrap();
    for c in f["cases"].as_array().unwrap() {
        let (msg, sig) = (h(&c["msg"]), h(&c["sig"]));
        assert_eq!(sig.len(), slh::SIG_BYTES);
        assert!(slh::verify(&pk, &msg, &sig), "valid signature refused");

        // in steps, as the program runs it: same result
        let mut p = slh::begin(&pk, &msg, &sig);
        for _ in 0..slh::D {
            p = slh::layer(&pk, &sig, p);
        }
        assert!(slh::done(&pk, &p));

        let mut m2 = msg.clone();
        m2[0] ^= 1;
        assert!(!slh::verify(&pk, &m2, &sig), "other message accepted");
        for at in [0usize, 16, 2_000, 3_000, 5_000, 7_855] {
            let mut s2 = sig.clone();
            s2[at] ^= 0x20;
            assert!(!slh::verify(&pk, &msg, &s2), "tampered byte {at} accepted");
        }
        let mut pk2 = pk;
        pk2[31] ^= 1;
        assert!(!slh::verify(&pk2, &msg, &sig), "other key accepted");
    }
}

#[test]
fn pqx_verifies_sdk_signatures() {
    let f = fixture("pqx_vectors.json");
    let pk_seed: [u8; 16] = h(&f["pk_seed"]).try_into().unwrap();
    let root: [u8; 16] = h(&f["root"]).try_into().unwrap();
    let program: [u8; 32] = h(&f["program_id"]).try_into().unwrap();
    for c in f["cases"].as_array().unwrap() {
        let leaf = c["leaf"].as_u64().unwrap() as u32;
        let r: [u8; 16] = h(&c["r"]).try_into().unwrap();
        let payload = h(&c["payload"]);
        // the digest under this crate's domain is covered by the lifetime test; here, the vector's own digest
        let ours = pqx::digest(&program, &pk_seed, &root, leaf, &r, c["action"].as_u64().unwrap() as u8, &[&payload]);
        assert_ne!(hex::encode(ours), c["digest"].as_str().unwrap(), "domain separated from the v1 vectors");
        let m: [u8; 16] = h(&c["digest"]).try_into().unwrap();
        let sig: [u8; pqx::SIG_BYTES] = h(&c["sig"]).try_into().unwrap();
        assert!(hash::same(&pqx::root_from_sig(&pk_seed, leaf, &sig, &m), &root));
        let mut m2 = m;
        m2[3] ^= 1;
        assert!(!hash::same(&pqx::root_from_sig(&pk_seed, leaf, &sig, &m2), &root));
    }
}
