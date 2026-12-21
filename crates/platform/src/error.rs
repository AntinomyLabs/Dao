use crate::permissions::PermissionKind;

/// Why something the system was asked for did not happen.
#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    /// The user has not granted a permission this needs. Ask with `permissions::request`,
    /// then try again.
    #[error("the {0:?} permission is missing")]
    PermissionMissing(PermissionKind),
    /// The system refused or failed; the message is for logs and is never text from other apps.
    #[error("{0}")]
    System(String),
}
