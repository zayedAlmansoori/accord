#[cfg(target_os = "linux")]
use super::linux::protect;
use anyhow::{anyhow, ensure, Result};
use chacha20poly1305::{
    aead::{rand_core::RngCore, Aead, OsRng, Payload},
    ChaCha20Poly1305, KeyInit,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
#[cfg(windows)]
use std::ptr::{null, null_mut};
use std::{fs, io::Write, path::Path, time::Instant};
#[cfg(windows)]
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
#[cfg(windows)]
use zeroize::Zeroize;
use zeroize::Zeroizing;

pub type Key = Zeroizing<[u8; 32]>;
pub fn key() -> Key {
    let mut k = Zeroizing::new([0; 32]);
    OsRng.fill_bytes(&mut *k);
    k
}
pub fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
#[cfg(windows)]
fn protect(input: &[u8], encode: bool) -> Result<Zeroizing<Vec<u8>>> {
    let src = CRYPT_INTEGER_BLOB {
        cbData: input.len().try_into()?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut dst = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    // SAFETY: DPAPI borrows src only during this call. Its output belongs to
    // LocalAlloc, stays live until copied and is wiped before LocalFree.
    unsafe {
        let ok = if encode {
            CryptProtectData(
                &src,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut dst,
            )
        } else {
            CryptUnprotectData(
                &src,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut dst,
            )
        };
        ensure!(ok != 0 && !dst.pbData.is_null(), "key unavailable");
        let bytes = std::slice::from_raw_parts_mut(dst.pbData, dst.cbData as usize);
        let result = Zeroizing::new(bytes.to_vec());
        bytes.zeroize();
        LocalFree(dst.pbData.cast());
        Ok(result)
    }
}
pub fn wrap(k: &Key) -> Result<String> {
    Ok(hex::encode(&*protect(&k[..], true)?))
}
pub fn unwrap(w: &str) -> Result<Key> {
    ensure!(w.len() <= 8192, "bad key");
    let raw = protect(&hex::decode(w)?, false)?;
    ensure!(raw.len() == 32, "bad key length");
    let mut k = Zeroizing::new([0; 32]);
    k.copy_from_slice(&raw);
    Ok(k)
}
pub fn seal(k: &Key, context: &str, obj: &Value) -> Result<String> {
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let data = Zeroizing::new(serde_json::to_vec(obj)?);
    ensure!(data.len() <= 4_000_000, "payload limit");
    let cipher = ChaCha20Poly1305::new((&**k).into());
    let ciphertext = cipher
        .encrypt(
            (&nonce).into(),
            Payload {
                msg: &data,
                aad: context.as_bytes(),
            },
        )
        .map_err(|_| anyhow!("seal"))?;
    Ok(format!(
        "A6.{}{}",
        hex::encode(nonce),
        hex::encode(ciphertext)
    ))
}
fn read(k: &Key, context: &str, frame: &str) -> Result<Value> {
    ensure!(
        frame.starts_with("A6.") && (59..=8_388_608).contains(&frame.len()),
        "frame rejected"
    );
    let bytes = hex::decode(&frame[3..])?;
    let (nonce, ciphertext) = bytes.split_at(12);
    let data = Zeroizing::new(
        ChaCha20Poly1305::new((&**k).into())
            .decrypt(
                nonce.into(),
                Payload {
                    msg: ciphertext,
                    aad: context.as_bytes(),
                },
            )
            .map_err(|_| anyhow!("authentication failed"))?,
    );
    Ok(serde_json::from_slice(&data)?)
}
pub struct Once(pub Option<Key>, pub String, pub Instant);
impl Once {
    pub fn receive(&mut self, frame: &str) -> Result<Value> {
        let k = self.0.take().ok_or_else(|| anyhow!("closed"))?;
        ensure!(Instant::now() < self.2, "expired");
        read(&k, &self.1, frame)
    }
}
pub struct Vault<'a> {
    folder: &'a Path,
    pub id: String,
    k: Key,
    prev: String,
    records: Vec<String>,
}
impl<'a> Vault<'a> {
    pub fn create(folder: &'a Path) -> Result<Self> {
        fs::create_dir(folder)?;
        Ok(Self {
            folder,
            id: hex::encode(&key()[..16]),
            k: key(),
            prev: "0".repeat(64),
            records: vec![],
        })
    }
    pub fn append(&mut self, event: Value) -> Result<()> {
        let head = format!(
            "v6/{}/journal/{}/{}",
            self.id,
            self.records.len(),
            self.prev
        );
        let frame = seal(&self.k, &head, &event)?;
        self.prev = digest(frame.as_bytes());
        self.records.push(frame);
        let end = seal(
            &self.k,
            &format!("v6/{}/end", self.id),
            &json!([self.records.len(), self.prev]),
        )?;
        let packet = json!({"version":6,"room":self.id,"key":wrap(&self.k)?,"records":self.records,"end":end});
        let mut scratch = tempfile::NamedTempFile::new_in(self.folder)?;
        let bytes = serde_json::to_vec(&packet)?;
        ensure!(bytes.len() <= 64 * 1024 * 1024, "vault limit");
        scratch.write_all(&bytes)?;
        scratch.as_file().sync_all()?;
        scratch.persist(self.folder.join("room.a6"))?;
        Ok(())
    }
}
pub fn history(file: &Path) -> Result<Vec<Value>> {
    ensure!(fs::metadata(file)?.len() <= 64 * 1024 * 1024, "vault limit");
    let data: Value = serde_json::from_slice(&fs::read(file)?)?;
    ensure!(data["version"] == 6, "version");
    let k = unwrap(data["key"].as_str().unwrap_or_default())?;
    let room = data["room"].as_str().unwrap_or_default();
    ensure!(room.len() == 32 && hex::decode(room).is_ok(), "room");
    let mut prev = "0".repeat(64);
    let mut log = vec![];
    for frame in data["records"]
        .as_array()
        .ok_or_else(|| anyhow!("invalid log"))?
    {
        let raw = frame.as_str().unwrap_or_default();
        log.push(read(
            &k,
            &format!("v6/{room}/journal/{}/{prev}", log.len()),
            raw,
        )?);
        prev = digest(raw.as_bytes());
    }
    ensure!(
        read(
            &k,
            &format!("v6/{room}/end"),
            data["end"].as_str().unwrap_or_default()
        )? == json!([log.len(), prev]),
        "incomplete journal"
    );
    Ok(log)
}
