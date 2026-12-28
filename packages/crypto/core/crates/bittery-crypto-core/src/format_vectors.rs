//! What people have stored already, as fixed bytes. A change of the code that makes one of these fail would lock
//! somebody out, so never write them anew to make it pass.
use crate::{
    decrypt_vault_key_for_member, decrypt_with_aad, public_key_fingerprint,
    public_key_from_private, AadContext, EncryptedData, SrpClient, SrpServer, VaultKeyWrapContext,
};
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};

fn context() -> AadContext {
    AadContext {
        vault_id: "vault-1".into(),
        entity_id: "item-7".into(),
        entity_type: "item".into(),
        version: 3,
        user_id: "user-9".into(),
    }
}

/// The value of a name in a file of vectors.
fn named<'a>(vectors: &'a str, name: &str) -> &'a str {
    let mut lines = vectors.lines();
    let value = lines.find_map(|line| line.strip_prefix(name)?.strip_prefix(' '));
    value.unwrap()
}

/// Made with `crypto/hpke` of Go 1.26 out of ADR 0019 alone. The seed is 0x40, 0x41 and so on, the Vault key 0, 1
/// and so on, for version 3 of the key of `vault-1` and for `user-9`.
#[test]
fn a_fixed_key_pair_opens_a_fixed_wrapped_key() {
    let vector = |name| named(include_str!("vectors/sharing_key.txt"), name);
    let public_key = public_key_from_private(vector("private")).unwrap();
    assert_eq!(public_key, vector("public"));
    assert_eq!(
        public_key_fingerprint(&public_key).unwrap(),
        "BVK2-FDF02668E69458E2E2ABE4BB96C81756B56C82824914A36C373F170DF8510106"
    );
    let context = VaultKeyWrapContext::new("vault-1", "user-9", 3);
    let opened =
        decrypt_vault_key_for_member(vector("wrapped"), vector("private"), &context).unwrap();
    assert_eq!(opened.to_vec(), (0..32).collect::<Vec<u8>>());
}

#[test]
fn a_fixed_item_is_sealed_and_opens_as_ever() {
    let key: Vec<u8> = (0..32).collect();
    let iv: Vec<u8> = (16..28).collect();
    let aad = b"vault-1\0item-7\0item\x003\0user-9";
    let ciphertext = Aes256Gcm::new_from_slice(&key)
        .unwrap()
        .encrypt(
            &Nonce::try_from(iv.as_slice()).unwrap(),
            Payload {
                msg: b"persisted format vector",
                aad,
            },
        )
        .unwrap();

    assert_eq!(
        BASE64.encode(&ciphertext),
        "DZvqZSC6TtauVW5yfRQIJ/cmK21vrSX/QBfIh9B4aryoGz+dVRQ6"
    );
    assert_eq!(BASE64.encode(&iv), "EBESExQVFhcYGRob");

    let data = EncryptedData {
        ciphertext: BASE64.encode(ciphertext),
        iv: BASE64.encode(iv),
        algorithm: "AES-GCM-AAD-V1".into(),
    };
    assert_eq!(
        decrypt_with_aad(&data, &key, &context()).unwrap(),
        "persisted format vector"
    );
}

/// The Server keeps a verifier for as long as somebody has an Account. RFC 5054 publishes no case for the group
/// and the hash of Bittery, so this one was calculated in Python out of the RFC and `SECURITY.md` alone.
#[test]
fn a_fixed_verifier_lets_somebody_in_with_the_group_and_the_hash_of_bittery() {
    let vector = |name| named(include_str!("vectors/srp_4096_sha256.txt"), name);
    let (client, server) = (SrpClient::default(), SrpServer::default());
    let auth_key: [u8; 32] = hex::decode(vector("auth_key")).unwrap().try_into().unwrap();
    let (salt, name) = (vector("salt"), vector("server"));
    let private_key = client.private_key_of(salt, &auth_key).unwrap();
    assert_eq!(*private_key, vector("x"));
    let verifier = client.derive_verifier(&private_key).unwrap();
    assert_eq!(verifier, vector("verifier"));

    // Each side makes its own public number out of its secret one, and both stand in the proofs.
    let ours = client
        .derive_session(vector("a"), vector("B"), salt, name, &private_key)
        .unwrap();
    assert_eq!((&*ours.key, &*ours.proof), (vector("K"), vector("M1")));
    let theirs = server
        .derive_session(
            vector("b"),
            vector("A"),
            salt,
            name,
            &verifier,
            vector("M1"),
        )
        .unwrap();
    assert_eq!((&*theirs.key, &*theirs.proof), (vector("K"), vector("M2")));
}
