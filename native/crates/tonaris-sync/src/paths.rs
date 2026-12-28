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
