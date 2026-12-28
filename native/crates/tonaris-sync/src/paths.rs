use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};
use url::Url;

#[derive(Debug, Clone)]
pub struct Paths {
    pub(crate) data: PathBuf,
    pub(crate) cache: PathBuf,
    pub(crate) origin: String,
    pub(crate) account: String,
}

pub fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

pub fn private_directory(path: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(path)?;
    Ok(())
}

/// # Errors
/// Rejects non-HTTPS origins outside the loopback interface.
pub fn api_origin(origin: &str) -> Result<String> {
    let url = Url::parse(origin)?;
    ensure!(
        url.username().is_empty()
            && url.password().is_none()
            && url.host().is_some()
            && (url.scheme() == "https"
                || (url.scheme() == "http"
                    && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))),
        "An HTTPS API origin or local test server is required"
    );
    Ok(url.origin().ascii_serialization())
}

impl Paths {
    /// # Errors
    /// Fails for missing home directories or invalid account and server names.
    pub fn system(origin: &str, account: &str) -> Result<Self> {
        let home = PathBuf::from(env::var_os("HOME").context("missing home directory")?);
        #[cfg(target_os = "macos")]
        let (data, cache) = (
            home.join("Library/Application Support/dev.zunh.tonaris"),
            home.join("Library/Caches/dev.zunh.tonaris"),
        );
        #[cfg(not(target_os = "macos"))]
        let (data, cache) = {
            let xdg = |key: &str, fallback: &str| {
                env::var_os(key)
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .unwrap_or_else(|| home.join(fallback))
                    .join("tonaris")
            };
            (
                xdg("XDG_DATA_HOME", ".local/share"),
                xdg("XDG_CACHE_HOME", ".cache"),
            )
        };
        Self::at(&data, &cache, origin, account)
    }

    /// # Errors
    /// Fails if the account is empty or the server cannot be trusted with credentials.
    pub fn at(data: &Path, cache: &Path, origin: &str, account: &str) -> Result<Self> {
        let origin = api_origin(origin)?;
        ensure!(!account.is_empty(), "missing account");
        let key = digest(&format!("{origin}\n{account}"));
        Ok(Self {
            data: data.join(&key),
            cache: cache.join(&key).join("artwork"),
            origin,
            account: account.to_owned(),
        })
    }

    pub fn database(&self, share: Option<&str>) -> PathBuf {
        self.data.join(share.map_or_else(
            || "collection.sqlite".to_owned(),
            |id| format!("share-{}.sqlite", digest(id)),
        ))
    }
    /// Geometry is available before authentication and contains no account data.
    pub fn window_file(&self) -> Option<PathBuf> {
        Some(
            self.data
                .parent()?
                .join(format!("window-{}.json", digest(&self.origin))),
        )
    }

    /// Hold this handle for the life of a desktop instance. The lock is outside
    /// the account directories so a sign-out cannot free it while the app runs.
    /// # Errors
    /// Returns an error if another process owns the origin or local storage fails.
    pub fn lock_desktop(&self) -> Result<fs::File> {
        let dir = self
            .data
            .parent()
            .context("missing application directory")?;
        private_directory(dir)?;
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join(format!("desktop-{}.lock", digest(&self.origin))))?;
        file.try_lock()?;
        Ok(file)
    }

    /// Check the entire account, including closed share queues, before sign-out.
    /// # Errors
    /// If a copy cannot be read, the caller cannot assume it is safe to discard.
    pub fn outstanding(&self) -> Result<bool> {
        if !self.data.try_exists()? {
            return Ok(false);
        }
        for entry in fs::read_dir(&self.data)? {
            let path = entry?.path();
            if path.extension().is_none_or(|ext| ext != "sqlite") {
                continue;
            }
            let db = rusqlite::Connection::open_with_flags(
                &path,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            if db.prepare("SELECT 1 FROM saves WHERE dismissed=0 AND stage NOT IN ('confirmed','waiting','delayed') UNION ALL SELECT 1 FROM drafts LIMIT 1")?.exists([])?{return Ok(true);}
        }
        Ok(false)
    }

    /// Stop the owner's and share sessions before deleting this account's private directories.
    /// # Errors
    /// Returns any failure to remove local files.
    pub fn clear(&self) -> Result<()> {
        for dir in [&self.data, &self.cache] {
            match fs::remove_dir_all(dir) {
                Ok(()) => (),
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }
}
