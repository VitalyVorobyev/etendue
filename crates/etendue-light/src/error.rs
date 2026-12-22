//! The crate's error.

/// Why a cell cannot be scored.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The cell lacks something the predictor needs, or has something it cannot take.
    #[error("{0}")]
    Unsupported(String),
    /// The light of the cell does not solve.
    #[error("the cell's light: {0}")]
    Light(String),
}

/// The crate's result.
pub type Result<T> = std::result::Result<T, Error>;
