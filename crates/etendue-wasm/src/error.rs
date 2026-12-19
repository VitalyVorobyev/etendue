//! Why a call failed, the JSON parse every entry point starts with, and the JS `Error` a
//! failure throws.

use std::fmt;

use etendue_scene::{Issue, ValidationError};
use wasm_bindgen::JsValue;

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

/// Turn an [`Error`] into a JS `Error` carrying `kind` and, for
/// [`Error::Invalid`], `issues: {path, message}[]`.
pub(crate) fn js_error(e: &Error) -> JsValue {
    let err = js_sys::Error::new(&e.to_string());
    let obj: &JsValue = err.as_ref();
    // Setting a property on a fresh `Error` object cannot fail.
    let _ = js_sys::Reflect::set(obj, &"kind".into(), &e.kind().into());
    if let Error::Invalid { what, issues } = e {
        let list = js_sys::Array::new();
        for issue in issues {
            let item = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&item, &"path".into(), &issue.path.as_str().into());
            let _ = js_sys::Reflect::set(&item, &"message".into(), &issue.message.as_str().into());
            list.push(&item);
        }
        let _ = js_sys::Reflect::set(obj, &"document".into(), &what.as_str().into());
        let _ = js_sys::Reflect::set(obj, &"issues".into(), &list);
    }
    err.into()
}
