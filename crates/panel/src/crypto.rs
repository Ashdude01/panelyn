//! Password hashing, one-time codes, session tokens and encryption at rest.

use std::{
    fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce, aead::Aead};
use hmac::{Hmac, Mac};
use sha1::Sha1;
use sha2::{Digest, Sha256};

pub const TOTP_STEP: u64 = 30;
const BASE32: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| io::Error::other("no random source"))?;
    Ok(bytes)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Sessions are stored as hashes, so a copied database cannot be replayed.
pub fn token_hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// Letters and digits, evenly distributed.
pub fn password(length: usize) -> io::Result<String> {
    const SET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz23456789";
    let limit = u8::MAX - u8::MAX % SET.len() as u8;
    let mut out = String::with_capacity(length);
    while out.len() < length {
        for byte in random::<64>()? {
            if byte < limit && out.len() < length {
                out.push(char::from(SET[usize::from(byte) % SET.len()]));
            }
        }
    }
    Ok(out)
}

pub fn hash_password(password: &str) -> io::Result<String> {
    let salt = SaltString::encode_b64(&random::<16>()?).map_err(|_| io::Error::other("salt"))?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| io::Error::other("hash"))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|parsed| {
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    })
}

pub fn base32(bytes: &[u8]) -> String {
    let mut out = String::new();
    let (mut buffer, mut bits) = (0_u32, 0);
    for &byte in bytes {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(BASE32[(buffer >> bits) as usize & 31]));
        }
    }
    if bits > 0 {
        out.push(char::from(BASE32[(buffer << (5 - bits)) as usize & 31]));
    }
    out
}

/// RFC 6238 with SHA-1, six digits, as authenticator apps expect.
pub fn totp(secret: &[u8], time: u64) -> Option<String> {
    let mut mac = <Hmac<Sha1> as Mac>::new_from_slice(secret).ok()?;
    mac.update(&(time / TOTP_STEP).to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = usize::from(hash[19] & 0x0f);
    let value = u32::from_be_bytes([
        hash[offset] & 0x7f,
        hash[offset + 1],
        hash[offset + 2],
        hash[offset + 3],
    ]);
    Some(format!("{:06}", value % 1_000_000))
}

/// Returns the time step the code belongs to, allowing one step of clock drift.
pub fn matching_step(secret: &[u8], code: &str, now: u64) -> Option<u64> {
    [now.saturating_sub(TOTP_STEP), now, now + TOTP_STEP]
        .into_iter()
        .find(|&time| {
            totp(secret, time).is_some_and(|expected| {
                expected.len() == code.len()
                    && expected
                        .bytes()
                        .zip(code.bytes())
                        .fold(0, |diff, (a, b)| diff | (a ^ b))
                        == 0
            })
        })
        .map(|time| time / TOTP_STEP)
}

/// Encrypts small secrets with a key that lives outside the database.
pub struct Vault(ChaCha20Poly1305);

impl Vault {
    pub fn new(key: &[u8; 32]) -> Self {
        Self(ChaCha20Poly1305::new(key.into()))
    }

    /// Reads the key file, creating it on first use.
    pub fn open(path: &Path) -> io::Result<Self> {
        if !path.exists() {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path)?;
            file.write_all(&random::<32>()?)?;
            file.sync_all()?;
        }
        let key: [u8; 32] = fs::read(path)?
            .try_into()
            .map_err(|_| io::Error::other("key file has the wrong size"))?;
        Ok(Self::new(&key))
    }

    pub fn seal(&self, plain: &[u8]) -> io::Result<Vec<u8>> {
        let nonce = random::<12>()?;
        let mut out = nonce.to_vec();
        out.extend(
            self.0
                .encrypt(Nonce::from_slice(&nonce), plain)
                .map_err(|_| io::Error::other("encrypt"))?,
        );
        Ok(out)
    }

    pub fn unseal(&self, sealed: &[u8]) -> io::Result<Vec<u8>> {
        if sealed.len() < 12 {
            return Err(io::Error::other("decrypt"));
        }
        let (nonce, data) = sealed.split_at(12);
        self.0
            .decrypt(Nonce::from_slice(nonce), data)
            .map_err(|_| io::Error::other("decrypt"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totp_matches_the_published_vectors() {
        let secret = b"12345678901234567890";
        assert_eq!(totp(secret, 59).unwrap(), "287082");
        assert_eq!(totp(secret, 1_111_111_109).unwrap(), "081804");
        assert_eq!(totp(secret, 2_000_000_000).unwrap(), "279037");
        assert_eq!(matching_step(secret, "287082", 80), Some(1));
        assert_eq!(matching_step(secret, "287082", 200), None);
        assert_eq!(base32(b"foobar"), "MZXW6YTBOI");
    }

    #[test]
    fn passwords_and_vault() {
        let hash = hash_password("correct horse battery").unwrap();
        assert!(verify_password("correct horse battery", &hash));
        assert!(!verify_password("wrong", &hash));
        assert_eq!(password(24).unwrap().len(), 24);
        let vault = Vault::new(&[7; 32]);
        let sealed = vault.seal(b"secret").unwrap();
        assert_eq!(vault.unseal(&sealed).unwrap(), b"secret");
        assert!(Vault::new(&[8; 32]).unseal(&sealed).is_err());
    }
}
