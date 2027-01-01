use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum EngineError {
    Io { path: PathBuf, message: String },
    IniParse { line: usize, message: String },
    KdlParse { line: usize, message: String },
    Validation(String),
    InvalidGridSize(String),
    MissingDirection { size: String },
    RootMarginForbidden(String),
    PermissionDenied(String),
    InvalidStyle { property: String, value: String },
    Fetch(String),
    WinApi(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::Io { path, message } => {
                write!(f, "IO error at {}: {}", path.display(), message)
            }
            EngineError::IniParse { line, message } => {
                write!(f, "INI parse error at line {}: {}", line, message)
            }
            EngineError::KdlParse { line, message } => {
                write!(f, "KDL parse error at line {}: {}", line, message)
            }
            EngineError::Validation(msg) => write!(f, "Validation error: {}", msg),
            EngineError::InvalidGridSize(msg) => write!(f, "Invalid root grid size: {}", msg),
            EngineError::MissingDirection { size } => write!(
                f,
                "Non-square widget size '{}' must specify direction = row or direction = column",
                size
            ),
            EngineError::RootMarginForbidden(prop) => write!(
                f,
                "Property '{}' is forbidden on the widget root container",
                prop
            ),
            EngineError::PermissionDenied(msg) => write!(f, "Permission denied: {}", msg),
            EngineError::InvalidStyle { property, value } => {
                write!(f, "Invalid style '{}' = '{}'", property, value)
            }
            EngineError::Fetch(msg) => write!(f, "Fetch error: {}", msg),
            EngineError::WinApi(msg) => write!(f, "Windows API error: {}", msg),
        }
    }
}

impl std::error::Error for EngineError {}

pub type Result<T> = std::result::Result<T, EngineError>;
