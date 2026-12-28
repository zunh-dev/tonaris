use crate::auth::{Fault, Grant, Result};
use zeroize::Zeroizing;

type Secret = Zeroizing<Vec<u8>>;

#[derive(Clone)]
pub enum Vault {
    System(String),
    #[cfg(test)]
    Test(std::sync::Arc<tokio::sync::Mutex<Option<Secret>>>),
    #[cfg(test)]
    Locked(std::sync::Arc<std::sync::atomic::AtomicBool>),
}

enum Operation {
    Read,
    Write(Secret),
    Remove,
}

impl Vault {
    #[cfg(test)]
    pub fn test() -> Self {
        Self::Test(std::sync::Arc::default())
    }

    async fn run(&self, op: Operation) -> Result<Option<Secret>> {
        match self {
            Self::System(origin) => system(origin, op).await,
            #[cfg(test)]
            Self::Locked(locked) => {
                if locked.load(std::sync::atomic::Ordering::SeqCst) {
                    Err(Fault::Keyring)
                } else {
                    Ok(None)
                }
            }
            #[cfg(test)]
            Self::Test(cell) => {
                let mut current = cell.lock().await;
                match op {
                    Operation::Read => return Ok(current.clone()),
                    Operation::Write(bytes) => *current = Some(bytes),
                    Operation::Remove => *current = None,
                }
                drop(current);
                Ok(None)
            }
        }
    }

    pub async fn read(&self) -> Result<Option<Grant>> {
        self.run(Operation::Read)
            .await?
            .map(|bytes| serde_json::from_slice(&bytes).map_err(|_| Fault::Keyring))
            .transpose()
    }
    pub async fn write(&self, grant: &Grant) -> Result<()> {
        let bytes = Zeroizing::new(serde_json::to_vec(grant).map_err(|_| Fault::Keyring)?);
        self.run(Operation::Write(bytes)).await?;
        Ok(())
    }
    pub async fn remove(&self) -> Result<()> {
        self.run(Operation::Remove).await?;
        Ok(())
    }
}

const SERVICE: &str = "dev.zunh.tonaris.desktop";

#[cfg(target_os = "macos")]
async fn system(origin: &str, op: Operation) -> Result<Option<Secret>> {
    use security_framework::passwords::{
        delete_generic_password, get_generic_password, set_generic_password,
    };
    let account = origin.to_owned();
    tokio::task::spawn_blocking(move || {
        let operation = match op {
            Operation::Read => {
                get_generic_password(SERVICE, &account).map(|v| Some(Zeroizing::new(v)))
            }
            Operation::Write(bytes) => {
                return set_generic_password(SERVICE, &account, &bytes)
                    .map(|()| None)
                    .map_err(|_| Fault::Keyring);
            }
            Operation::Remove => delete_generic_password(SERVICE, &account).map(|()| None),
        };
        match operation {
            Ok(value) => Ok(value),
            Err(error) if error.code() == -25300 => Ok(None), // errSecItemNotFound
            Err(_) => Err(Fault::Keyring),
        }
    })
    .await
    .map_err(|_| Fault::Keyring)?
}

#[cfg(target_os = "linux")]
async fn system(origin: &str, op: Operation) -> Result<Option<Secret>> {
    use oo7::dbus::Service;
    let service = Service::encrypted().await.map_err(|_| Fault::Keyring)?;
    let collection = service
        .default_collection()
        .await
        .map_err(|_| Fault::Keyring)?;
    if collection.is_locked().await.map_err(|_| Fault::Keyring)? {
        return Err(Fault::Keyring);
    }
    let attrs = vec![("application", SERVICE), ("origin", origin)];
    if let Operation::Write(bytes) = op {
        collection
            .create_item("Tonaris", &attrs, bytes, true, None)
            .await
            .map_err(|_| Fault::Keyring)?;
        return Ok(None);
    }
    for item in collection
        .search_items(&attrs)
        .await
        .map_err(|_| Fault::Keyring)?
    {
        if item.is_locked().await.map_err(|_| Fault::Keyring)? {
            return Err(Fault::Keyring);
        }
        if matches!(op, Operation::Read) {
            let secret = item.secret().await.map_err(|_| Fault::Keyring)?;
            return Ok(Some(Zeroizing::new(secret.as_bytes().to_vec())));
        }
        item.delete(None).await.map_err(|_| Fault::Keyring)?;
    }
    Ok(None)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires an isolated session bus and unlocked test keyring"]
    async fn secret_service_round_trip() -> Result<()> {
        let key = Vault::System(format!(
            "temporary-test-{}",
            getrandom::u64().map_err(|_| Fault::Local)?
        ));
        let sample = b"test data for the disposable session";
        key.run(Operation::Write(Zeroizing::new(sample.to_vec())))
            .await?;
        let read = key.run(Operation::Read).await?.ok_or(Fault::Keyring)?;
        key.remove().await?;
        assert_eq!(read.as_slice(), sample);
        assert!(key.run(Operation::Read).await?.is_none());
        Ok(())
    }
    #[tokio::test]
    #[ignore = "requires a session with no Secret Service"]
    async fn missing_service_explains_how_to_retry() {
        let key = Vault::System("temporary-test".into());
        assert!(matches!(key.read().await, Err(Fault::Keyring)));
        assert!(Fault::Keyring.message().contains("Secret Service"));
    }
}
