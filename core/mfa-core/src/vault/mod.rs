//! The encrypted vault: data model, payload and file container (ADR-0011).

mod changes;
mod clock;
mod codes;
mod container;
mod entries;
mod error;
mod export;
mod folder_merge;
mod folders;
mod history;
mod kdf;
mod look_alikes;
mod merge;
mod migrate;
mod model;
mod payload;
mod rng;
mod session;
mod storage;
mod sync_file;
mod sync_secret;
mod sync_state;
mod targets;
#[cfg(test)]
mod test_support;

pub use changes::{Changes, Kind, Named};
pub use clock::Clock;
pub use codes::{CodeOutcome, EntryCode};
pub use container::{create, open, open_with_key, OpenedVault, VAULT_KEY_LENGTH};
pub use entries::{EntryChanges, EntryError, ImportOp, NewEntry};
pub use error::VaultError;
pub use export::{
    read_export, write_export, ExportContents, ExportOptions, PlannedFolder, SyncImport,
};
pub use folder_merge::FolderMergePlan;
pub use folders::{FolderChanges, NewFolder, MAX_FOLDER_NAME_CHARS};
pub use history::{Event, EventKind, History, MAX_EVENTS};
pub use kdf::{run_kdf_benchmark, tune_kdf_params, KdfParams};
pub use look_alikes::LookAlikes;
pub use merge::{merge, Merged};
pub use model::{
    Entry, EntryId, Extra, Folder, Placement, Tombstone, VaultData, MAX_ICON_BYTES,
    MAX_WEBSITE_CHARS,
};
pub use rng::Rng;
pub use session::{
    JoinPreview, LockPolicy, PendingJoin, PendingMove, PendingSyncSetup, Renamed, SessionError,
    SyncError, SyncStatus, SyncStep, SystemEvent, Upload, VaultSession, MIN_SYNC_PASSWORD_CHARS,
};
pub use storage::{MemoryStorage, Storage, StorageError};
pub use sync_file::{
    file_fingerprint, file_name, is_valid_name, open_with_master_key, open_with_password,
    MasterKey, OpenedSyncFile, SyncFileError, SyncHeader, SyncId, MAX_SYNC_FILE_LENGTH,
    SYNC_ID_LENGTH,
};
pub use sync_secret::{SyncSecret, SyncSecretError, SYNC_SECRET_LENGTH};
pub use sync_state::{ProviderConfig, SyncState};
pub use targets::LeaveRecords;
