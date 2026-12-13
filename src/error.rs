//! Manejo centralizado de errores HTTP del backend.
//!
//! #PASO-04-MODELOS-Y-ERRORES
//! En Axum, cualquier handler que devuelva `Result<T, AppError>` convierte automáticamente
//! los errores en respuestas JSON con el código HTTP apropiado gracias a `impl IntoResponse`.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    BadRequest(String),

    #[error("{0}")]
    Unauthorized(String),

    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    Conflict(String),

    #[error("{0}")]
    Unprocessable(String),

    #[error("Error de base de datos: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Error interno del servidor: {0}")]
    Internal(String),
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
    code: &'static str,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code, message) = match &self {
            AppError::BadRequest(msg) => {
                tracing::warn!(error = %msg, "[#PASO-04-MODELOS-Y-ERRORES] 400 Bad Request");
                (StatusCode::BAD_REQUEST, "BAD_REQUEST", msg.clone())
            }
            AppError::Unauthorized(msg) => {
                tracing::warn!(error = %msg, "[#PASO-04-MODELOS-Y-ERRORES] 401 Unauthorized");
                (StatusCode::UNAUTHORIZED, "UNAUTHORIZED", msg.clone())
            }
            AppError::NotFound(msg) => {
                tracing::warn!(error = %msg, "[#PASO-04-MODELOS-Y-ERRORES] 404 Not Found");
                (StatusCode::NOT_FOUND, "NOT_FOUND", msg.clone())
            }
            AppError::Conflict(msg) => {
                tracing::warn!(error = %msg, "[#PASO-04-MODELOS-Y-ERRORES] 409 Conflict");
                (StatusCode::CONFLICT, "CONFLICT", msg.clone())
            }
            AppError::Unprocessable(msg) => {
                tracing::warn!(error = %msg, "[#PASO-04-MODELOS-Y-ERRORES] 422 Unprocessable");
                (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "UNPROCESSABLE_ENTITY",
                    msg.clone(),
                )
            }
            AppError::Database(err) => {
                tracing::error!(error = %err, "[#PASO-04-MODELOS-Y-ERRORES] 500 Database error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "DATABASE_ERROR",
                    "Error al consultar la base de datos".to_string(),
                )
            }
            AppError::Internal(msg) => {
                tracing::error!(error = %msg, "[#PASO-04-MODELOS-Y-ERRORES] 500 Internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "INTERNAL_ERROR",
                    msg.clone(),
                )
            }
        };

        (status, Json(ErrorBody { error: message, code })).into_response()
    }
}
