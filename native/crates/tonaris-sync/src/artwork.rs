use crate::{
    Client, Paths,
    paths::{digest, private_directory},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
    time::SystemTime,
};
use tokio::{
    sync::{Mutex, OnceCell},
    task,
};

type Flight = OnceCell<Arc<Vec<u8>>>;
const MAX_BYTES: usize = 5 * 1024 * 1024;

/// Compressed bytes only. Decode at the requested size on a worker thread.
#[derive(Debug)]
pub struct Artwork {
    client: Client,
    directory: PathBuf,
    cap: u64,
    flights: Mutex<HashMap<String, Weak<Flight>>>,
    writes: Mutex<()>,
}
impl Artwork {
    /// # Errors
    /// The API must own the cache directory.
    pub fn new(client: Client, paths: &Paths, cap: u64) -> Result<Self> {
        ensure!(client.origin == paths.origin, "wrong artwork origin");
        Ok(Self {
            client,
            directory: paths.cache.clone(),
            cap,
            flights: Mutex::default(),
            writes: Mutex::new(()),
        })
    }

    /// # Errors
    /// Invalid signatures, refused images and storage errors are reported to the caller.
    pub async fn get(&self, signature: &str, url: &str) -> Result<Arc<Vec<u8>>> {
        ensure!(
            signature.len() == 22
                && signature
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')),
            "bad signature"
        );
        ensure!(self.client.active(), "signed out");
        let path = format!("/img/{signature}/{}", URL_SAFE_NO_PAD.encode(url));
        let key = digest(&path);
        let cell = {
            let mut flights = self.flights.lock().await;
            flights.retain(|_, entry| entry.strong_count() > 0);
            let slot = flights.entry(key.clone()).or_default();
            let flight = slot.upgrade().unwrap_or_else(|| {
                let cell = Arc::new(OnceCell::new());
                *slot = Arc::downgrade(&cell);
                cell
            });
            drop(flights);
            flight
        };
        cell.get_or_try_init(|| self.fetch(&key, &path))
            .await
            .cloned()
    }

    async fn fetch(&self, key: &str, path: &str) -> Result<Arc<Vec<u8>>> {
        let file = self.directory.join(key);
        let cached = file.clone();
        let hit = task::spawn_blocking(move || {
            let handle = fs::File::open(&cached).ok()?;
            if handle.metadata().ok()?.len() > MAX_BYTES as u64 {
                return None;
            }
            let _ = handle.set_modified(SystemTime::now());
            fs::read(cached).ok()
        })
        .await?;
        if let Some(bytes) = hit {
            return Ok(Arc::new(bytes));
        }
        let mut response = self
            .client
            .http
            .get(format!("{}{path}", self.client.origin))
            .send()
            .await?
            .error_for_status()?;
        ensure!(response.status().is_success(), "artwork redirect");
        let mime = response
            .headers()
            .get("content-type")
            .context("missing image type")?
            .to_str()?
            .split(';')
            .next();
        ensure!(
            matches!(
                mime,
                Some("image/webp" | "image/png" | "image/jpeg" | "image/gif" | "image/avif")
            ),
            "unsupported image"
        );
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(bytes.len() + chunk.len() <= MAX_BYTES, "image too large");
            bytes.extend_from_slice(&chunk);
        }
        ensure!(!bytes.is_empty(), "empty image");
        let bytes = Arc::new(bytes);
        let cap = self.cap;
        if bytes.len() as u64 <= cap {
            let _guard = self.writes.lock().await;
            let stored = bytes.clone();
            let client = self.client.clone();
            task::spawn_blocking(move || {
                let _guard = crate::locked(&client.cache_lock)?;
                ensure!(client.active(), "signed out");
                save(&file, &stored, cap)
            })
            .await??;
        }
        Ok(bytes)
    }
}
fn save(file: &Path, bytes: &[u8], cap: u64) -> Result<()> {
    let dir = file.parent().context("missing directory")?;
    private_directory(dir)?;
    let temp = file.with_extension("part");
    fs::write(&temp, bytes)?;
    fs::rename(&temp, file)?;
    let mut files = Vec::new();
    let mut used = 0;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.as_encoded_bytes();
        if name.len() != 64 || !name.iter().all(u8::is_ascii_hexdigit) {
            continue;
        }
        let meta = entry.metadata()?;
        if meta.is_file() {
            used += meta.len();
            files.push((meta.modified()?, entry.path(), meta.len()));
        }
    }
    files.sort_unstable();
    for (_, path, len) in files {
        if used <= cap {
            break;
        }
        // A hit uses the wall clock, but writes can get a coarser filesystem
        // timestamp. The incoming cover fits the cap and is always newest.
        if path == file {
            continue;
        }
        fs::remove_file(path)?;
        used -= len;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn new_cover_survives_a_clock_rollback() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let old = dir.path().join("a".repeat(64));
        let recent = dir.path().join("b".repeat(64));
        let new = dir.path().join("c".repeat(64));
        save(&old, b"a", 2)?;
        save(&recent, b"b", 2)?;
        // An explicit cache hit can land ahead of the next filesystem timestamp.
        let now = SystemTime::now();
        fs::File::open(&old)?.set_modified(now + Duration::from_secs(60))?;
        fs::File::open(&recent)?.set_modified(now + Duration::from_secs(120))?;
        save(&new, b"c", 2)?;
        assert!(!old.exists());
        assert_eq!(fs::read(&recent)?, b"b");
        assert_eq!(fs::read(&new)?, b"c");
        Ok(())
    }
}
