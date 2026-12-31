//! Owner-restricted Linux key files. No key material in arguments or environment.
use super::secure::{key, Key};
use anyhow::{ensure, Context, Result};
use chacha20poly1305::{
    aead::{rand_core::RngCore, Aead, OsRng, Payload},
    ChaCha20Poly1305, KeyInit,
};
use std::{
    env,
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
};
use zeroize::Zeroizing;

pub const ENV: &str = "ACCORD6_KEY_FILE";
fn location() -> Result<PathBuf> {
    let path = PathBuf::from(env::var_os(ENV).context("set ACCORD6_KEY_FILE to an absolute path")?);
    ensure!(path.is_absolute(), "key path must be absolute");
    let parent = fs::symlink_metadata(path.parent().context("invalid path")?)?;
    // SAFETY: geteuid takes no arguments and has no failure mode.
    ensure!(
        parent.is_dir() && parent.uid() == unsafe { libc::geteuid() } && parent.mode() & 0o077 == 0,
        "key directory must be private and owned by this user (0700)"
    );
    Ok(path)
}
pub fn init() -> Result<()> {
    let path = location()?;
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(&key()[..])?;
    file.sync_all()?;
    Ok(())
}
pub fn master() -> Result<Key> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(location()?)
        .context("open key file")?;
    let meta = file.metadata()?;
    // SAFETY: geteuid takes no arguments and has no failure mode.
    ensure!(
        meta.is_file()
            && meta.nlink() == 1
            && meta.uid() == unsafe { libc::geteuid() }
            && meta.mode() & 0o077 == 0
            && meta.len() == 32,
        "expected private 32-byte key file (0600)"
    );
    let mut k = Zeroizing::new([0; 32]);
    file.read_exact(&mut *k)?;
    Ok(k)
}
pub fn protect(input: &[u8], encode: bool) -> Result<Zeroizing<Vec<u8>>> {
    let root = master()?;
    let cipher = ChaCha20Poly1305::new((&*root).into());
    let aad = b"accord6/linux/key-wrap/v1";
    if encode {
        let mut nonce = [0u8; 12];
        OsRng.fill_bytes(&mut nonce);
        let mut out = nonce.to_vec();
        out.extend(
            cipher
                .encrypt((&nonce).into(), Payload { msg: input, aad })
                .map_err(|_| anyhow::anyhow!("wrap failed"))?,
        );
        Ok(Zeroizing::new(out))
    } else {
        ensure!(input.len() == 60, "invalid Linux key envelope");
        let raw = cipher
            .decrypt(
                input[..12].into(),
                Payload {
                    msg: &input[12..],
                    aad,
                },
            )
            .map_err(|_| anyhow::anyhow!("key unavailable"))?;
        Ok(Zeroizing::new(raw))
    }
}
