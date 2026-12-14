use thiserror::Error;

/// Domain-level validation and invariant errors.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DomainError {
    #[error("invalid salary range: min ({min}) exceeds max ({max})")]
    InvalidSalaryRange { min: u32, max: u32 },

    #[error("invalid filter: {reason}")]
    InvalidFilter { reason: String },

    #[error("empty required field: {field}")]
    EmptyField { field: &'static str },

    #[error("unknown platform slug: {slug}")]
    UnknownPlatform { slug: String },

    #[error("job offer not found: {id}")]
    JobNotFound { id: String },

    #[error("repository failure: {message}")]
    Repository { message: String },

    #[error("scraper failure on {platform}: {message}")]
    Scraper { platform: String, message: String },
}
