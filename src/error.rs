use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("requete invalide: {0}")]
    RequeteInvalide(String),
    #[error("introuvable: {0}")]
    Introuvable(String),
    #[error("conflit: {0}")]
    Conflit(String),
    #[error("interne: {0}")]
    Interne(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (code, corps) = match &self {
            AppError::RequeteInvalide(m) => (StatusCode::BAD_REQUEST, m.clone()),
            AppError::Introuvable(m) => (StatusCode::NOT_FOUND, m.clone()),
            AppError::Conflit(m) => (StatusCode::CONFLICT, m.clone()),
            AppError::Interne(m) => {
                tracing::error!(erreur = %m, "erreur interne");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "erreur interne".to_string(),
                )
            }
        };
        (code, Json(serde_json::json!({ "erreur": corps }))).into_response()
    }
}

pub type AppResult<T> = Result<T, AppError>;
