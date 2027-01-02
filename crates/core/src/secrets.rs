//! The secrets the candidate gives the app, in the operating system's keychain
//! (`coding-agent/specs/02-store-and-runner.md` section 5.6). No action returns one.

use std::sync::{Arc, Mutex, PoisonError};

use keyring_core::{CredentialStore, Entry, Error};

use crate::error::{CoreError, ErrorCode};
use crate::identity;

/// A key or a password. It has no `Debug` and no `Display`, so no log line can print it:
///
/// ```compile_fail,E0277
/// fn log(secret: &findsyoujobs_core::secrets::Secret) {
///     println!("{secret:?}");
/// }
/// ```
pub struct Secret(String);

impl Secret {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    /// The value itself, for the 1 header or field that needs it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

/// Held during each use of the keychain, so that a secret is the same from the look at it to the change.
static IN_USE: Mutex<()> = Mutex::new(());

/// Where the secrets are.
#[derive(Clone)]
pub struct Secrets(Place);

#[derive(Clone)]
enum Place {
    Keychain,
    #[cfg(feature = "test-seams")]
    Memory(Arc<CredentialStore>),
    #[cfg(feature = "test-seams")]
    Locked,
}

impl Secrets {
    /// The operating system's keychain. It is opened at each use, so a keychain that is locked now
    /// works once the candidate unlocks it.
    pub fn keychain() -> Self {
        Self(Place::Keychain)
    }

    /// Secrets that live as long as this value and its clones.
    #[cfg(feature = "test-seams")]
    pub fn in_memory() -> Result<Self, CoreError> {
        let store = keyring_core::mock::Store::new().map_err(|error| unavailable(&error))?;
        Ok(Self(Place::Memory(store)))
    }

    /// A keychain that refuses every use.
    #[cfg(feature = "test-seams")]
    pub fn locked() -> Self {
        Self(Place::Locked)
    }

    pub async fn get(&self, account: String) -> Result<Option<Secret>, CoreError> {
        self.use_entry(account, |entry| match entry.get_password() {
            Ok(value) => Ok(Some(Secret::new(value))),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(error),
        })
        .await
    }

    pub async fn set(&self, account: String, secret: Secret) -> Result<(), CoreError> {
        self.use_entry(account, move |entry| entry.set_password(secret.expose()))
            .await
    }

    /// Keeps `new` in the place of `old`. A secret that changed or went meanwhile stays so.
    pub async fn renew(&self, account: String, old: Secret, new: Secret) -> Result<(), CoreError> {
        self.use_entry(account, move |entry| match entry.get_password() {
            Ok(kept) if kept == old.expose() => entry.set_password(new.expose()),
            Ok(_) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(error),
        })
        .await
    }

    /// Removes a secret. One that is not there is removed already.
    pub async fn delete(&self, account: String) -> Result<(), CoreError> {
        self.use_entry(account, |entry| match entry.delete_credential() {
            Err(Error::NoEntry) => Ok(()),
            done => done,
        })
        .await
    }

    /// Runs on a thread of its own, because the keychain can wait for the candidate's password.
    async fn use_entry<T: Send + 'static>(
        &self,
        account: String,
        work: impl FnOnce(Entry) -> keyring_core::Result<T> + Send + 'static,
    ) -> Result<T, CoreError> {
        let place = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let _alone = IN_USE.lock().unwrap_or_else(PoisonError::into_inner);
            Entry::new_in_store(&place.open()?, &service(), &account).and_then(work)
        })
        .await
        .map_err(|error| CoreError::new(ErrorCode::KeychainUnavailable, error.to_string()))?
        .map_err(|error| unavailable(&error))
    }
}

impl Place {
    fn open(&self) -> keyring_core::Result<Arc<CredentialStore>> {
        match self {
            Self::Keychain => native(),
            #[cfg(feature = "test-seams")]
            Self::Memory(store) => Ok(Arc::clone(store)),
            #[cfg(feature = "test-seams")]
            Self::Locked => Err(Error::NoDefaultStore),
        }
    }
}

#[cfg(target_os = "macos")]
fn native() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(apple_native_keyring_store::keychain::Store::new()?)
}

#[cfg(target_os = "windows")]
fn native() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(windows_native_keyring_store::Store::new()?)
}

#[cfg(target_os = "linux")]
fn native() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(dbus_secret_service_keyring_store::Store::new()?)
}

/// A debug build keeps its secrets apart from the candidate's own.
fn service() -> String {
    let service = identity().identifier;
    if cfg!(debug_assertions) {
        format!("{service}.dev")
    } else {
        service.to_owned()
    }
}

fn unavailable(error: &Error) -> CoreError {
    CoreError::new(ErrorCode::KeychainUnavailable, error.to_string())
}
