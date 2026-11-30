use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("thiếu hoặc sai token sandbox")]
    Unauthorized,
    #[error("{0}")]
    NotFound(&'static str),
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Unprocessable(String),
    #[error("{0}")]
    Conflict(&'static str),
    #[error("thử lại sau ít phút")]
    TooManyRequests,
    /// Dịch vụ ngoài (S3, Lambda) lỗi.
    #[error("{0}")]
    Upstream(&'static str),
    #[error(transparent)]
    Store(#[from] store::StoreError),
    #[error(transparent)]
    Db(#[from] store::sqlx::Error),
}

impl From<domain::ledger::LedgerError> for ApiError {
    fn from(e: domain::ledger::LedgerError) -> Self {
        ApiError::Unprocessable(e.to_string())
    }
}

impl From<domain::money::MoneyError> for ApiError {
    fn from(e: domain::money::MoneyError) -> Self {
        ApiError::BadRequest(e.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self {
            ApiError::Unauthorized => StatusCode::UNAUTHORIZED,
            ApiError::NotFound(_) => StatusCode::NOT_FOUND,
            ApiError::BadRequest(_) => StatusCode::BAD_REQUEST,
            ApiError::Unprocessable(_) => StatusCode::UNPROCESSABLE_ENTITY,
            ApiError::Conflict(_) => StatusCode::CONFLICT,
            ApiError::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
            ApiError::Upstream(_) => StatusCode::BAD_GATEWAY,
            ApiError::Store(store::StoreError::Ledger(_)) => StatusCode::UNPROCESSABLE_ENTITY,
            ApiError::Store(store::StoreError::Money(_)) => StatusCode::BAD_REQUEST,
            ApiError::Store(store::StoreError::State(_)) => StatusCode::CONFLICT,
            ApiError::Store(_) | ApiError::Db(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        let msg = if status == StatusCode::INTERNAL_SERVER_ERROR {
            tracing::error!(error = %self, "internal error");
            "lỗi hệ thống".to_string()
        } else {
            self.to_string()
        };
        (status, Json(json!({ "error": msg }))).into_response()
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
