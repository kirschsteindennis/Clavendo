use super::*;

/// Very weak KDF-Params, so the tests run faster
/// They will be written into a ile, so loading works
fn fast_kdf() -> KdfParams {
    KdfParams { m_cost_kib: 8, t_cost: 1, p_cost: 1 }
}

#[test]
fn roundtrip_works() {
    let mut vault = Vault::create_with_params("geheim", fast_kdf()).unwrap();
    vault.add_entry(Entry::new("GitHub", "max", "pw123"));

    let bytes = vault.to_bytes().unwrap();
    let loaded = Vault::from_bytes(&bytes, "geheim").unwrap();

    assert_eq!(loaded.entries().len(), 1);
    assert_eq!(loaded.entries()[0].title, "GitHub");
    assert_eq!(loaded.entries()[0].password, "pw123");
}

#[test]
fn wrong_password_is_rejected() {
    let vault = Vault::create_with_params("geheim", fast_kdf()).unwrap();
    let bytes = vault.to_bytes().unwrap();

    let result = Vault::from_bytes(&bytes, "falsch");
    assert!(matches!(result, Err(VaultError::DecryptionFailed)));
}

#[test]
fn tampering_is_detected() {
    let vault = Vault::create_with_params("geheim", fast_kdf()).unwrap();
    let mut bytes = vault.to_bytes().unwrap();

    // Ein Bit im verschlüsselten Teil kippen
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    assert!(Vault::from_bytes(&bytes, "geheim").is_err());
}

#[test]
fn each_save_uses_fresh_nonce() {
    let vault = Vault::create_with_params("geheim", fast_kdf()).unwrap();
    let a = vault.to_bytes().unwrap();
    let b = vault.to_bytes().unwrap();
    assert_ne!(a, b);
}

#[test]
fn search_finds_entries() {
    let mut vault = Vault::create_with_params("x", fast_kdf()).unwrap();
    let mut e = Entry::new("Steam", "gamer42", "pw");
    e.urls.push("store.steampowered.com".into());
    vault.add_entry(e);
    vault.add_entry(Entry::new("Mail", "max", "pw"));

    assert_eq!(vault.search("steam").len(), 1);
    assert_eq!(vault.search("MAX").len(), 1);
    assert_eq!(vault.search("nichts").len(), 0);
}

#[test]
fn generator_respects_options() {
    let opts = PasswordOptions { length: 32, ..Default::default() };
    let pw = generate(&opts).unwrap();
    assert_eq!(pw.chars().count(), 32);
    assert!(pw.chars().any(|c| c.is_ascii_lowercase()));
    assert!(pw.chars().any(|c| c.is_ascii_uppercase()));
    assert!(pw.chars().any(|c| c.is_ascii_digit()));

    let none = PasswordOptions {
        lowercase: false, uppercase: false, digits: false, symbols: false,
        ..Default::default()
    };
    assert!(generate(&none).is_err());
}