use thiserror::Error;

#[derive(Error, Debug)]
pub enum HttpServiceError {
    #[error("Rate limited: {0}")]
    RateLimited(String),

    #[error("Request failed: {0}")]
    RequestFailed(String),

    #[error("Database error: {0}")]
    DbError(#[from] sqlx::Error),

    #[error("Invalid input: {0}")]
    InvalidInput(String),
}

impl HttpServiceError {
    pub fn domain(&self) -> Option<&str> {
        match self {
            HttpServiceError::RateLimited(d) => Some(d.as_str()),
            _ => None,
        }
    }
}

pub type Result<T> = std::result::Result<T, HttpServiceError>;
