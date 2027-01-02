//! Removing this device's vault (ADR-0063): what would be lost, and doing it.

use mfa_core::vault::{Clock, Rng, Storage};

use super::dto::DeletePreviewView;
use super::error::IpcError;
use super::service::VaultService;

impl<S: Storage, C: Clock + Clone, R: Rng> VaultService<S, C, R> {
    /// What exists nowhere else, and the syncs whose secrets go with the vault.
    pub fn delete_preview(&mut self) -> Result<DeletePreviewView, IpcError> {
        self.require_unlocked()?;
        let data = self.session.data()?;
        let only_here = data
            .entries
            .iter()
            .filter(|entry| data.target_of_entry(entry).is_none())
            .count();
        Ok(DeletePreviewView {
            accounts: u32::try_from(data.entries.len()).unwrap_or(u32::MAX),
            only_here: u32::try_from(only_here).unwrap_or(u32::MAX),
            syncs: data.syncs.iter().map(|sync| sync.name.clone()).collect(),
        })
    }

    /// Deletes the vault after the password is typed again. No sync file is written.
    pub fn delete_vault(&mut self, password: &str) -> Result<(), IpcError> {
        self.session.erase_vault(password)?;
        self.drop_biometric_wrap();
        self.lock();
        self.schedule = super::auto_sync::Schedule::default();
        self.health = super::auto_sync::SyncHealth::default();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::service::test_support::{fresh_password, password, unlocked};

    #[test]
    fn deleting_needs_the_password_and_leaves_the_app_without_a_vault() {
        let (mut service, storage, _clock) = unlocked();

        assert!(service.delete_vault(&fresh_password()).is_err());
        assert!(service.status().unwrap().exists);

        service.delete_vault(password()).unwrap();

        assert_eq!(storage.bytes(), None);
        assert!(!service.status().unwrap().exists);
        assert!(service.delete_preview().is_err());
    }
}
