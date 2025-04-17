#[derive(thiserror::Error, Debug)]
pub enum GitError {
    #[error("Git operation failed: {0}")]
    Git(#[from] git2::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Could not determine default branch")]
    DefaultBranchNotFound,

    #[error("Failed to find origin remote: {0}")]
    RemoteNotFound(String),

    #[error("Failed to open repository: {0}")]
    OpenError(String),

    #[error("Failed to clone repository: {0}")]
    CloneError(String),

    #[error("Failed to update repository: {0}")]
    UpdateError(String),
}

pub(crate) type GitResult<T> = std::result::Result<T, GitError>;
