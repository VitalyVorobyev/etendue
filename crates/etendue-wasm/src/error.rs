//! Why a call failed, and the JSON parse every entry point starts with.

use std::fmt;

use etendue_scene::{Issue, ValidationError};

/// Why a call failed.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// A document is not valid JSON or does not match its schema.
    Parse {
        /// Which document (`"scene"`, `"robots"`, `"scenario"`).
        what: &'static str,
        /// The parser's message.
        message: String,
    },
    /// A document parsed but failed validation.
    Invalid {
        /// Which document.
        what: String,
        /// Every problem found.
        issues: Vec<Issue>,
    },
    /// A robot model, IK, or scenario step failed.
    Kinematics(String),
    /// Bad call arguments (unknown camera, ragged point array, …).
    Input(String),
}

impl Error {
    /// The discriminant, as exposed to JS (`error.kind`).
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Parse { .. } => "parse",
            Self::Invalid { .. } => "invalid",
            Self::Kinematics(_) => "kinematics",
            Self::Input(_) => "input",
        }
    }

    pub(crate) fn invalid(what: impl Into<String>, e: ValidationError) -> Self {
        Self::Invalid {
            what: what.into(),
            issues: e.issues,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse { what, message } => write!(f, "{what}: {message}"),
            Self::Invalid { what, issues } => {
                write!(f, "{what}: {} problem(s)", issues.len())?;
                for issue in issues {
                    write!(f, "\n  {}: {}", issue.path, issue.message)?;
                }
                Ok(())
            }
            Self::Kinematics(message) | Self::Input(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

impl From<etendue_kinematics::Error> for Error {
    fn from(e: etendue_kinematics::Error) -> Self {
        match e {
            etendue_kinematics::Error::Validation(v) => Self::invalid("scenario", v),
            other => Self::Kinematics(other.to_string()),
        }
    }
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn parse<T: serde::de::DeserializeOwned>(what: &'static str, json: &str) -> Result<T> {
    serde_json::from_str(json).map_err(|e| Error::Parse {
        what,
        message: e.to_string(),
    })
}
