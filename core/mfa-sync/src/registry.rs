use mfa_core::vault::ProviderConfig;
use thiserror::Error;

use crate::provider::StorageProvider;

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum SetupError {
    #[error("this version does not know the storage provider \"{0}\"")]
    UnknownKind(String),
    #[error("the provider setting \"{0}\" is missing")]
    MissingSetting(&'static str),
    #[error("the file's path cannot be stored as text")]
    PathNotText,
}

/// One kind of storage (a file on this device, a cloud service). The sync core meets every kind
/// through this and [`StorageProvider`], so it cannot tell a built-in kind from another.
pub trait ProviderKind: Send + Sync {
    /// The name stored in the vault's provider setting; never changes once released.
    fn kind(&self) -> &'static str;

    /// What the screens call this kind.
    fn label(&self) -> &'static str;

    /// The provider for the storage `config` describes. It borrows from both, so a provider
    /// can use what the kind holds (a phone's document access, a sign-in service).
    ///
    /// # Errors
    /// [`SetupError::MissingSetting`] if `config` lacks what this kind needs.
    fn open<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> Result<Box<dyn StorageProvider + 'a>, SetupError>;

    /// Where the file is, in words a person can use; never a secret.
    ///
    /// # Errors
    /// As [`ProviderKind::open`].
    fn location(&self, config: &ProviderConfig) -> Result<String, SetupError>;

    /// The name of the app that keeps the file and passes it on to the cloud by its own
    /// schedule, if one does. A write only reaches that app, not the cloud.
    fn keeper(&self, _config: &ProviderConfig) -> Option<String> {
        None
    }

    /// Brings the keeping app to the front, so it can pass the file on. `false` if there is
    /// none or it would not open.
    fn open_keeper(&self, _config: &ProviderConfig) -> bool {
        false
    }
}

/// The kinds of storage this app can reach. Registering a kind again replaces the earlier one.
#[derive(Default)]
pub struct ProviderRegistry {
    kinds: Vec<Box<dyn ProviderKind>>,
}

impl ProviderRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, kind: impl ProviderKind + 'static) {
        self.kinds.retain(|known| known.kind() != kind.kind());
        self.kinds.push(Box::new(kind));
    }

    /// The registered kinds' `(kind, label)`, in the order registered.
    pub fn kinds(&self) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
        self.kinds.iter().map(|kind| (kind.kind(), kind.label()))
    }

    /// # Errors
    /// [`SetupError::UnknownKind`] for a kind that is not registered; or as
    /// [`ProviderKind::open`].
    pub fn open<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> Result<Box<dyn StorageProvider + 'a>, SetupError> {
        self.kind_of(config)?.open(config)
    }

    /// # Errors
    /// As [`ProviderRegistry::open`].
    pub fn location(&self, config: &ProviderConfig) -> Result<String, SetupError> {
        self.kind_of(config)?.location(config)
    }

    /// The app keeping the file, if any; `None` for an unknown kind too.
    #[must_use]
    pub fn keeper(&self, config: &ProviderConfig) -> Option<String> {
        self.kind_of(config).ok()?.keeper(config)
    }

    /// Opens the keeping app; `false` if there is none, it would not open, or the kind is unknown.
    #[must_use]
    pub fn open_keeper(&self, config: &ProviderConfig) -> bool {
        self.kind_of(config)
            .is_ok_and(|kind| kind.open_keeper(config))
    }

    fn kind_of(&self, config: &ProviderConfig) -> Result<&dyn ProviderKind, SetupError> {
        self.kinds
            .iter()
            .find(|kind| kind.kind() == config.kind())
            .map(AsRef::as_ref)
            .ok_or_else(|| SetupError::UnknownKind(config.kind().to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemoryProvider;

    struct Memory(&'static str);

    impl ProviderKind for Memory {
        fn kind(&self) -> &'static str {
            "memory"
        }

        fn label(&self) -> &'static str {
            self.0
        }

        fn open<'a>(
            &'a self,
            _config: &'a ProviderConfig,
        ) -> Result<Box<dyn StorageProvider + 'a>, SetupError> {
            Ok(Box::new(MemoryProvider::new()))
        }

        fn location(&self, _config: &ProviderConfig) -> Result<String, SetupError> {
            Ok("in memory".to_owned())
        }
    }

    struct Kept;

    impl ProviderKind for Kept {
        fn kind(&self) -> &'static str {
            "kept"
        }

        fn label(&self) -> &'static str {
            "Kept"
        }

        fn open<'a>(
            &'a self,
            _config: &'a ProviderConfig,
        ) -> Result<Box<dyn StorageProvider + 'a>, SetupError> {
            Ok(Box::new(MemoryProvider::new()))
        }

        fn location(&self, _config: &ProviderConfig) -> Result<String, SetupError> {
            Ok("kept".to_owned())
        }

        fn keeper(&self, _config: &ProviderConfig) -> Option<String> {
            Some("SomeCloud".to_owned())
        }

        fn open_keeper(&self, _config: &ProviderConfig) -> bool {
            true
        }
    }

    #[test]
    fn a_kind_without_a_keeping_app_says_none_and_cannot_open_one() {
        let mut registry = ProviderRegistry::new();
        registry.register(Memory("Memory"));
        assert_eq!(registry.keeper(&config("memory")), None);
        assert!(!registry.open_keeper(&config("memory")));
    }

    #[test]
    fn a_keeping_app_is_named_and_opened_through_its_kind() {
        let mut registry = ProviderRegistry::new();
        registry.register(Kept);
        assert_eq!(
            registry.keeper(&config("kept")).as_deref(),
            Some("SomeCloud")
        );
        assert!(registry.open_keeper(&config("kept")));
    }

    #[test]
    fn an_unknown_kind_has_no_keeper() {
        let registry = ProviderRegistry::new();
        assert_eq!(registry.keeper(&config("nothing")), None);
        assert!(!registry.open_keeper(&config("nothing")));
    }

    fn config(kind: &str) -> ProviderConfig {
        ProviderConfig::new(kind, [])
    }

    #[test]
    fn a_registered_kind_opens_and_says_where_the_file_is() {
        let mut registry = ProviderRegistry::new();
        registry.register(Memory("Memory"));
        let config = config("memory");
        assert!(registry.open(&config).unwrap().read().unwrap().is_none());
        assert_eq!(registry.location(&config).unwrap(), "in memory");
    }

    #[test]
    fn a_kind_that_is_not_registered_is_unknown() {
        let registry = ProviderRegistry::new();
        let config = config("webdav");
        assert_eq!(
            registry.location(&config).unwrap_err(),
            SetupError::UnknownKind("webdav".into())
        );
        assert!(registry.open(&config).is_err());
    }

    #[test]
    fn registering_a_kind_again_replaces_it() {
        let mut registry = ProviderRegistry::new();
        registry.register(Memory("First"));
        registry.register(Memory("Second"));
        assert_eq!(registry.kinds().collect::<Vec<_>>(), [("memory", "Second")]);
    }
}
