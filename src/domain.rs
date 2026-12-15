use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatutVente {
    EnAttente,
    EnCours,
    Normalisee,
    Rejetee,
    ARetenter,
}

impl StatutVente {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::EnAttente => "EnAttente",
            Self::EnCours => "EnCours",
            Self::Normalisee => "Normalisee",
            Self::Rejetee => "Rejetee",
            Self::ARetenter => "ARetenter",
        }
    }
    pub fn depuis_str(s: &str) -> Option<Self> {
        Some(match s {
            "EnAttente" => Self::EnAttente,
            "EnCours" => Self::EnCours,
            "Normalisee" => Self::Normalisee,
            "Rejetee" => Self::Rejetee,
            "ARetenter" => Self::ARetenter,
            _ => return None,
        })
    }
    pub fn message_utilisateur(&self) -> &'static str {
        match self {
            Self::EnAttente => "Vente enregistree, en attente d'envoi a e-MECeF.",
            Self::EnCours => "Envoi a e-MECeF en cours...",
            Self::Normalisee => "Facture normalisee.",
            Self::Rejetee => "Facture rejetee. Verifiez les donnees et corrigez la vente.",
            Self::ARetenter => "e-MECeF injoignable ou reponse incomplete. Reessayez: aucune deuxieme facture ne sera creee si un uid est deja obtenu.",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Article {
    pub id: i64,
    pub code: String,
    pub nom: String,
    pub prix_ht: i64,
    pub groupe_taxe: String,
    pub stock: i32,
    /// Taux fictif de demonstration, voir config::taux_demo_pourcent.
    pub taux_demo_pourcent: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LigneVente {
    pub article_id: i64,
    pub code: String,
    pub nom: String,
    pub prix_ht: i64,
    pub quantite: i32,
    pub groupe_taxe: String,
    pub total_ligne: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Vente {
    pub id: Uuid,
    pub reference: String,
    pub statut: StatutVente,
    pub client_nom: String,
    pub client_ifu: Option<String>,
    pub type_facture: String,
    pub type_paiement: String,
    pub lignes: Vec<LigneVente>,
    pub total_ht: i64,
    pub total_attendu: i64,
    pub uid_emecf: Option<String>,
    pub code_m_e_cef: Option<String>,
    pub nim: Option<String>,
    pub qr_code: Option<String>,
    pub counters: Option<String>,
    pub date_emecf: Option<String>,
    pub error_code: Option<String>,
    pub error_desc: Option<String>,
    pub message: Option<String>,
    pub tentatives: i32,
}

impl Vente {
    pub fn payload_json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "reference": self.reference,
            "statut": self.statut,
            "message_statut": self.statut.message_utilisateur(),
            "client_nom": self.client_nom,
            "client_ifu": self.client_ifu,
            "type_facture": self.type_facture,
            "type_paiement": self.type_paiement,
            "lignes": self.lignes,
            "total_ht": self.total_ht,
            "total_attendu": self.total_attendu,
            "uid_emecf": self.uid_emecf,
            "code_m_e_cef": self.code_m_e_cef,
            "nim": self.nim,
            "qr_code": self.qr_code,
            "counters": self.counters,
            "date_emecf": self.date_emecf,
            "error_code": self.error_code,
            "error_desc": self.error_desc,
            "message": self.message,
            "tentatives": self.tentatives,
        })
    }
}
