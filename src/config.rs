use anyhow::{bail, Context};
use secrecy::SecretString;
use std::time::Duration;

/// Taux de demonstration uniquement (pourcentages entiers), utilises pour
/// calculer le total attendu cote local et verifier la reponse e-MECeF.
/// A CONFIRMER : les taux reels sont renvoyes par GET /api/info/taxGroups
/// (champs a..f, aibA, aibB) mais le Swagger ne documente ni leur unite ni
/// leur signification. Ne jamais utiliser ces valeurs fictives en production.
pub fn taux_demo_pourcent(groupe: &str) -> i64 {
    match groupe {
        "A" => 18,
        _ => 0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeEmecef {
    Sandbox,
    Simulation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScenarioSimule {
    Succes,
    Rejet,
    Indisponibilite,
    IndisponibiliteConfirmation,
}

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: String,
    pub mode: ModeEmecef,
    pub scenario_simule: ScenarioSimule,
    pub base_url: String,
    token: SecretString,
    pub ifu_vendeur: String,
    pub timeout: Duration,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &self.database_url)
            .field("bind_addr", &self.bind_addr)
            .field("mode", &self.mode)
            .field("scenario_simule", &self.scenario_simule)
            .field("base_url", &self.base_url)
            .field("token", &"[masque]")
            .field("ifu_vendeur", &self.ifu_vendeur)
            .field("timeout", &self.timeout)
            .finish()
    }
}

impl Config {
    pub fn depuis_env() -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();
        let mode = match std::env::var("EMECEF_MODE")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .as_deref()
        {
            None | Some("simulation") => ModeEmecef::Simulation,
            Some("sandbox") => ModeEmecef::Sandbox,
            Some(autre) => bail!("EMECEF_MODE invalide: {autre} (attendu: sandbox|simulation)"),
        };
        let token: SecretString = std::env::var("EMECEF_TOKEN").unwrap_or_default().into();
        if mode == ModeEmecef::Sandbox
            && secrecy::ExposeSecret::expose_secret(&token)
                .trim()
                .is_empty()
        {
            bail!("EMECEF_MODE=sandbox mais EMECEF_TOKEN est vide: acces bac a sable impossible");
        }
        let scenario_simule = match std::env::var("EMECEF_SCENARIO_SIMULE")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .as_deref()
        {
            None | Some("succes") => ScenarioSimule::Succes,
            Some("rejet") => ScenarioSimule::Rejet,
            Some("indisponibilite") => ScenarioSimule::Indisponibilite,
            Some("indisponibilite_confirmation") => ScenarioSimule::IndisponibiliteConfirmation,
            Some(autre) => bail!("EMECEF_SCENARIO_SIMULE invalide: {autre}"),
        };
        let timeout_secs: u64 = std::env::var("EMECEF_TIMEOUT_SECS")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "10".into())
            .parse()
            .context("EMECEF_TIMEOUT_SECS doit etre un entier")?;
        Ok(Self {
            database_url: std::env::var("DATABASE_URL")
                .context("DATABASE_URL manquant (voir .env.example)")?,
            bind_addr: std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into()),
            mode,
            scenario_simule,
            base_url: std::env::var("EMECEF_BASE_URL")
                .unwrap_or_else(|_| "https://developper.impots.bj/sygmef-emcf".into()),
            token,
            ifu_vendeur: std::env::var("EMECEF_IFU_VENDEUR").unwrap_or_default(),
            timeout: Duration::from_secs(timeout_secs),
        })
    }

    pub fn token(&self) -> &str {
        secrecy::ExposeSecret::expose_secret(&self.token)
    }

    pub fn simulation(&self) -> bool {
        self.mode == ModeEmecef::Simulation
    }
}
