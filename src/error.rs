use crate::OlogError;
use crate::parser::ParseError;

#[derive(Debug)]
pub enum AppError {
    Io(std::io::Error),
    Olog(OlogError),
    Parse(ParseError),
    Json(serde_json::Error),
    Toml(toml::de::Error),
    UnsupportedFormat(String),
    OpenSearch(String),
    Dialoguer(dialoguer::Error),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::Io(e) => write!(f, "IO error: {e}"),
            AppError::Olog(e) => write!(f, "olog error: {e}"),
            AppError::Parse(e) => write!(f, "parse error at line {}: {}", e.line, e.message),
            AppError::Json(e) => write!(f, "JSON error: {e}"),
            AppError::Toml(e) => write!(f, "TOML error: {e}"),
            AppError::UnsupportedFormat(s) => write!(f, "unsupported format: {s}"),
            AppError::OpenSearch(s) => write!(f, "opensearch error: {s}"),
            AppError::Dialoguer(e) => write!(f, "prompt error: {e}"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self { AppError::Io(e) }
}

impl From<OlogError> for AppError {
    fn from(e: OlogError) -> Self { AppError::Olog(e) }
}

impl From<ParseError> for AppError {
    fn from(e: ParseError) -> Self { AppError::Parse(e) }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self { AppError::Json(e) }
}

impl From<toml::de::Error> for AppError {
    fn from(e: toml::de::Error) -> Self { AppError::Toml(e) }
}

impl From<dialoguer::Error> for AppError {
    fn from(e: dialoguer::Error) -> Self { AppError::Dialoguer(e) }
}
