use emecf_prototype::config::{Config, ModeEmecef};
use emecf_prototype::emecef::{EmecefClient, EmecefClientSimule, EmecefHttpClient};
use emecf_prototype::repository::PgVenteRepository;
use emecf_prototype::routes::handlers::{router, AppState};
use emecf_prototype::services::facturation::FacturationService;
use std::sync::Arc;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let config = Config::depuis_env()?;
    let pool = sqlx::PgPool::connect(&config.database_url).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;

    let client: Arc<dyn EmecefClient> = match config.mode {
        ModeEmecef::Simulation => {
            tracing::warn!("MODE SIMULATION : aucun appel a la DGI, reponses fictives");
            Arc::new(EmecefClientSimule::nouveau(config.scenario_simule))
        }
        ModeEmecef::Sandbox => {
            tracing::info!(base_url = %config.base_url, "mode bac a sable e-MECeF");
            Arc::new(EmecefHttpClient::nouveau(
                &config.base_url,
                config.token(),
                config.timeout,
            )?)
        }
    };
    let simulation = client.mode_simulation();
    let service = Arc::new(FacturationService::nouveau(
        PgVenteRepository::nouveau(pool),
        client,
        config.ifu_vendeur.clone(),
    ));
    let app = router(AppState {
        service,
        simulation,
    });

    let listener = tokio::net::TcpListener::bind(&config.bind_addr).await?;
    tracing::info!(adresse = %config.bind_addr, simulation, "demarrage du prototype");
    axum::serve(listener, app).await?;
    Ok(())
}
