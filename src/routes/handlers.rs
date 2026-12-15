use crate::domain::Vente;
use crate::error::{AppError, AppResult};
use crate::repository::{PgVenteRepository, RepoError, VenteRepository};
use crate::services::facturation::{DemandeVente, FacturationService};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Html,
    routing::{get, post},
    Json, Router,
};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub service: Arc<FacturationService<PgVenteRepository>>,
    pub simulation: bool,
}

fn mapper_repo(e: RepoError) -> AppError {
    match e {
        RepoError::VenteIntrouvable(id) => AppError::Introuvable(format!("vente {id} introuvable")),
        RepoError::Base(m) => AppError::Interne(m),
        autre => AppError::Interne(autre.to_string()),
    }
}

async fn page(State(_s): State<AppState>) -> Html<&'static str> {
    Html(include_str!("../../frontend/index.html"))
}

async fn etat(State(s): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "simulation": s.simulation }))
}

async fn articles(State(s): State<AppState>) -> AppResult<Json<serde_json::Value>> {
    let liste = s
        .service
        .repo()
        .lister_articles()
        .await
        .map_err(mapper_repo)?;
    Ok(Json(serde_json::json!(liste)))
}

async fn creer_vente(
    State(s): State<AppState>,
    Json(demande): Json<DemandeVente>,
) -> AppResult<(StatusCode, Json<serde_json::Value>)> {
    let vente: Vente = s.service.creer_et_normaliser(demande).await?;
    Ok((StatusCode::CREATED, Json(vente.payload_json())))
}

async fn reessayer(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    let vente = s.service.normaliser(id).await?;
    Ok(Json(vente.payload_json()))
}

async fn obtenir_vente(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    let vente = s
        .service
        .repo()
        .obtenir(id)
        .await
        .map_err(mapper_repo)?
        .ok_or_else(|| AppError::Introuvable(format!("vente {id} introuvable")))?;
    Ok(Json(vente.payload_json()))
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(page))
        .route("/api/etat", get(etat))
        .route("/api/articles", get(articles))
        .route("/api/ventes", post(creer_vente))
        .route("/api/ventes/{id}/reessayer", post(reessayer))
        .route("/api/ventes/{id}", get(obtenir_vente))
        .with_state(state)
        .layer(tower_http::trace::TraceLayer::new_for_http())
}
