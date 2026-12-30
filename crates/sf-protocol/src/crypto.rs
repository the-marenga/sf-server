use std::fmt::Write;

use base64::Engine;

pub const HASH_CONST: &str = "ahHoj2woo1eeChiech6ohphoB7Aithoh";
const CRYPTO_IV: &str = "jXT#/vz]3]5X7Jl\\";

/// Hashes a value with SHA-1, as required by the game servers.
pub fn sha1_hash(val: &str) -> String {
    let hash = ring::digest::digest(
        &ring::digest::SHA1_FOR_LEGACY_USE_ONLY,
        val.as_bytes(),
    );
    let mut result = String::with_capacity(hash.as_ref().len() * 2);
    for byte in hash.as_ref() {
        let _ = write!(result, "{byte:02x}");
    }
    result
}

/// Decrypts an encrypted command sent by the web client.
pub fn decrypt_server_request(
    to_decrypt: &str,
    key: &str,
) -> Result<String, &'static str> {
    let text = base64::engine::general_purpose::URL_SAFE
        .decode(to_decrypt)
        .map_err(|_| "Value to decode is not base64")?;
    let mut my_key = [0u8; 16];
    my_key.copy_from_slice(
        key.as_bytes().get(..16).ok_or("Key is not 16 bytes long")?,
    );
    let mut cipher = libaes::Cipher::new_128(&my_key);
    cipher.set_auto_padding(false);
    let decrypted = cipher.cbc_decrypt(CRYPTO_IV.as_bytes(), &text);
    String::from_utf8(decrypted).map_err(|_| "Decrypted value is not UTF8")
}

/// Encrypts a command for tests and local debugging.
pub fn encrypt_server_request(
    to_encrypt: &str,
    key: &str,
) -> Result<String, &'static str> {
    let mut my_key = [0u8; 16];
    my_key.copy_from_slice(
        key.as_bytes().get(..16).ok_or("Key is not 16 bytes long")?,
    );
    let mut cipher = libaes::Cipher::new_128(&my_key);
    cipher.set_auto_padding(false);
    let mut bytes = to_encrypt.as_bytes().to_vec();
    while !bytes.len().is_multiple_of(16) {
        bytes.push(0);
    }
    let encrypted = cipher.cbc_encrypt(CRYPTO_IV.as_bytes(), &bytes);
    Ok(base64::engine::general_purpose::URL_SAFE.encode(encrypted))
}
