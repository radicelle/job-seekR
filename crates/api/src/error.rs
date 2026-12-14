use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use jobseekr_domain::errors::DomainError;

use crate::dto::ApiErrorResponse;

pub(crate) struct AppError(pub(crate) DomainError);

impl From<DomainError> for AppError {
    fn from(value: DomainError) -> Self {
        Self(value)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = match &self.0 {
            DomainError::InvalidFilter { .. }
            | DomainError::InvalidSalaryRange { .. }
            | DomainError::EmptyField { .. }
            | DomainError::UnknownPlatform { .. } => (StatusCode::BAD_REQUEST, "invalid_request"),
            DomainError::JobNotFound { .. } => (StatusCode::NOT_FOUND, "not_found"),
            DomainError::Repository { .. } | DomainError::Scraper { .. } => {
                (StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
            }
        };
        let body = ApiErrorResponse {
            error: self.0.to_string(),
            code: code.to_string(),
        };
        (status, Json(body)).into_response()
    }
}
