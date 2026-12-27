/// The one error type of the domain crates. Tauri commands map it to a String.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not implemented: {0}")]
    NotImplemented(&'static str),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("already exists: {0}")]
    Exists(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("yaml error: {0}")]
    Yaml(#[from] serde_yaml::Error),
    /// An external process (git, gh, claude) failed.
    #[error("{0}")]
    Process(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
