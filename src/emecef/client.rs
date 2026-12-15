use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;

// DTOs fideles au Swagger e-MCF API V1
// (https://developper.impots.bj/sygmef-emcf/swagger/v1/swagger.json, lu le 2026-12-15).
// Aucun champ "required" n'est declare dans le Swagger : les champs reellement
// obligatoires restent A CONFIRMER (fiche technique/manuel de test non fournis).

#[derive(Debug, Error)]
pub enum EmecefError {
    /// Timeout, 5xx, transport : on peut reessayer sans recreer de facture si un uid est deja stocke.
    #[error("e-MECeF injoignable ou en erreur serveur: {0}")]
    Indisponible(String),
    /// 4xx : requete rejetee par l'API, ne pas reessayer tel quel.
    #[error("requete rejetee par e-MECeF (HTTP {statut}): {corps}")]
    RejetApi { statut: u16, corps: String },
    #[error("reponse e-MECeF illisible: {0}")]
    Protocole(String),
}

pub type EmecefResult<T> = Result<T, EmecefError>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum GroupeTaxe {
    A,
    B,
    C,
    D,
    E,
    F,
}
impl GroupeTaxe {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
        }
    }
    pub fn depuis_str(s: &str) -> Self {
        match s {
            "B" => Self::B,
            "C" => Self::C,
            "D" => Self::D,
            "E" => Self::E,
            "F" => Self::F,
            _ => Self::A,
        }
    }
}

/// InvoiceTypeEnum du Swagger. Signification des codes (FV/FA/EV/EA)
/// non documentee dans le Swagger : lue via GET /api/info/invoiceTypes
/// ou dans la fiche technique. A CONFIRMER. Le prototype n'emet que "FV".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum TypeFacture {
    FV,
    FA,
    EV,
    EA,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum TypePaiement {
    ESPECES,
    VIREMENT,
    CARTEBANCAIRE,
    MOBILEMONEY,
    CHEQUES,
    CREDIT,
    AUTRE,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemDto {
    pub code: Option<String>,
    pub name: Option<String>,
    /// FCFA entiers (int64 dans le Swagger).
    pub price: i64,
    /// number/double dans le Swagger.
    pub quantity: f64,
    #[serde(rename = "taxGroup")]
    pub tax_group: GroupeTaxe,
    #[serde(rename = "taxSpecific", skip_serializing_if = "Option::is_none")]
    pub tax_specific: Option<i64>,
    #[serde(rename = "originalPrice", skip_serializing_if = "Option::is_none")]
    pub original_price: Option<f64>,
    #[serde(rename = "priceModification", skip_serializing_if = "Option::is_none")]
    pub price_modification: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClientDto {
    pub ifu: Option<String>,
    pub name: Option<String>,
    pub contact: Option<String>,
    pub address: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OperatorDto {
    pub id: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentDto {
    pub name: TypePaiement,
    /// FCFA entiers (int64).
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceRequestDataDto {
    pub ifu: Option<String>,
    /// Groupe AIB eventuel ("A"/"B"). Regles d'application A CONFIRMER.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aib: Option<String>,
    #[serde(rename = "type")]
    pub type_facture: TypeFacture,
    pub items: Vec<ItemDto>,
    pub client: ClientDto,
    pub operator: OperatorDto,
    pub payment: Vec<PaymentDto>,
    /// Reference metier. Le prototype y met sa reference de vente unique,
    /// stockee avant le premier envoi. La deduplication serveur sur ce
    /// champ est A CONFIRMER (non documentee dans le Swagger).
    pub reference: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct InvoiceResponseDto {
    pub uid: Option<String>,
    pub ta: i64,
    pub tb: i64,
    pub tc: i64,
    pub td: i64,
    pub taa: i64,
    pub tab: i64,
    pub tac: i64,
    pub tad: i64,
    pub tae: i64,
    pub taf: i64,
    pub hab: i64,
    pub had: i64,
    pub vab: i64,
    pub vad: i64,
    pub aib: i64,
    pub ts: i64,
    /// FCFA entiers (int64).
    pub total: i64,
    #[serde(rename = "errorCode", default)]
    pub error_code: Option<String>,
    #[serde(rename = "errorDesc", default)]
    pub error_desc: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InvoiceDetailsDto {
    pub ifu: Option<String>,
    pub aib: Option<String>,
    #[serde(rename = "type", default)]
    pub type_facture: Option<TypeFacture>,
    pub items: Option<Vec<ItemDto>>,
    pub client: Option<ClientDto>,
    pub operator: Option<OperatorDto>,
    pub payment: Option<Vec<PaymentDto>>,
    pub reference: Option<String>,
    #[serde(rename = "errorCode", default)]
    pub error_code: Option<String>,
    #[serde(rename = "errorDesc", default)]
    pub error_desc: Option<String>,
    #[serde(rename = "paymentUrl", default)]
    pub payment_url: Option<String>,
}

/// Renvoye apres confirmation (et apres annulation) : c'est ce qui contient
/// le code de normalisation.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SecurityElementsDto {
    #[serde(rename = "dateTime", default)]
    pub date_time: Option<String>,
    #[serde(rename = "qrCode", default)]
    pub qr_code: Option<String>,
    #[serde(rename = "codeMECeFDGI", default)]
    pub code_m_e_cef_dgi: Option<String>,
    pub counters: Option<String>,
    pub nim: Option<String>,
    #[serde(rename = "errorCode", default)]
    pub error_code: Option<String>,
    #[serde(rename = "errorDesc", default)]
    pub error_desc: Option<String>,
}

#[async_trait]
pub trait EmecefClient: Send + Sync {
    async fn envoyer_facture(
        &self,
        req: &InvoiceRequestDataDto,
    ) -> EmecefResult<InvoiceResponseDto>;
    async fn obtenir_facture(&self, uid: &str) -> EmecefResult<InvoiceDetailsDto>;
    async fn confirmer(&self, uid: &str) -> EmecefResult<SecurityElementsDto>;
    #[allow(dead_code)]
    async fn annuler(&self, uid: &str) -> EmecefResult<SecurityElementsDto>;
    fn mode_simulation(&self) -> bool;
}

/// Client HTTP reel (bac a sable). Aucun secret dans les logs.
pub struct EmecefHttpClient {
    http: reqwest::Client,
    base_url: String,
    token: String,
}

impl EmecefHttpClient {
    pub fn nouveau(
        base_url: &str,
        token: &str,
        timeout: std::time::Duration,
    ) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .connect_timeout(timeout.min(std::time::Duration::from_secs(5)))
            .build()?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
            token: token.to_string(),
        })
    }

    fn url(&self, chemin: &str) -> String {
        format!("{}{}", self.base_url, chemin)
    }

    async fn traiter<T: serde::de::DeserializeOwned>(resp: reqwest::Response) -> EmecefResult<T> {
        let statut = resp.status();
        if statut.is_success() {
            return resp
                .json::<T>()
                .await
                .map_err(|e| EmecefError::Protocole(e.to_string()));
        }
        let corps = resp.text().await.unwrap_or_default();
        let corps: String = corps.chars().take(300).collect();
        if statut.is_server_error() {
            Err(EmecefError::Indisponible(format!(
                "HTTP {}: {}",
                statut.as_u16(),
                corps
            )))
        } else {
            Err(EmecefError::RejetApi {
                statut: statut.as_u16(),
                corps,
            })
        }
    }

    fn transport<T>(r: reqwest::Result<T>) -> EmecefResult<T> {
        r.map_err(|e| {
            if e.is_timeout() || e.is_connect() {
                EmecefError::Indisponible(e.to_string())
            } else {
                EmecefError::Indisponible(format!("transport: {e}"))
            }
        })
    }
}

#[async_trait]
impl EmecefClient for EmecefHttpClient {
    fn mode_simulation(&self) -> bool {
        false
    }

    async fn envoyer_facture(
        &self,
        req: &InvoiceRequestDataDto,
    ) -> EmecefResult<InvoiceResponseDto> {
        tracing::info!(reference = %req.reference.as_deref().unwrap_or(""), nb_items = req.items.len(), "envoi demande de facture e-MECeF");
        let resp = Self::transport(
            self.http
                .post(self.url("/api/invoice"))
                .bearer_auth(&self.token)
                .json(req)
                .send()
                .await,
        )?;
        Self::traiter(resp).await
    }

    async fn obtenir_facture(&self, uid: &str) -> EmecefResult<InvoiceDetailsDto> {
        let resp = Self::transport(
            self.http
                .get(self.url(&format!("/api/invoice/{uid}")))
                .bearer_auth(&self.token)
                .send()
                .await,
        )?;
        Self::traiter(resp).await
    }

    async fn confirmer(&self, uid: &str) -> EmecefResult<SecurityElementsDto> {
        tracing::info!(uid_emecf = %uid, "confirmation de la facture e-MECeF");
        let resp = Self::transport(
            self.http
                .put(self.url(&format!("/api/invoice/{uid}/confirm")))
                .bearer_auth(&self.token)
                .send()
                .await,
        )?;
        Self::traiter(resp).await
    }

    async fn annuler(&self, uid: &str) -> EmecefResult<SecurityElementsDto> {
        let resp = Self::transport(
            self.http
                .put(self.url(&format!("/api/invoice/{uid}/cancel")))
                .bearer_auth(&self.token)
                .send()
                .await,
        )?;
        Self::traiter(resp).await
    }
}
