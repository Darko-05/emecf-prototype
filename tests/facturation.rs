use async_trait::async_trait;
use emecf_prototype::config::ScenarioSimule;
use emecf_prototype::domain::{Article, LigneVente, StatutVente, Vente};
use emecf_prototype::emecef::{EmecefClient, EmecefClientSimule, EmecefHttpClient};
use emecf_prototype::repository::{
    ElementsNormalisation, NouvelleVente, RepoError, RepoResult, Revendication, VenteRepository,
};
use emecf_prototype::services::facturation::{DemandeVente, FacturationService, LignePanier};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex};
use uuid::Uuid;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

/// 1re confirmation : HTTP 500, suivantes : HTTP 200.
struct ConfirmSequence {
    appels: AtomicUsize,
}
impl Respond for ConfirmSequence {
    fn respond(&self, _request: &Request) -> ResponseTemplate {
        if self.appels.fetch_add(1, AtomicOrdering::SeqCst) == 0 {
            ResponseTemplate::new(500)
        } else {
            ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "codeMECeFDGI": "TST-CODE", "nim": "TST-NIM", "qrCode": "TST-QR"}))
        }
    }
}

// ---------- Depot en memoire (meme semantique que le depot PostgreSQL) ----------

#[derive(Clone)]
struct DepoMemoire {
    articles: Arc<Mutex<Vec<Article>>>,
    ventes: Arc<Mutex<HashMap<Uuid, Vente>>>,
}

fn articles_test() -> Vec<Article> {
    vec![
        Article {
            id: 1,
            code: "ART001".into(),
            nom: "Article A".into(),
            prix_ht: 1000,
            groupe_taxe: "A".into(),
            stock: 10,
            taux_demo_pourcent: 18,
        },
        Article {
            id: 2,
            code: "ART002".into(),
            nom: "Article B".into(),
            prix_ht: 500,
            groupe_taxe: "B".into(),
            stock: 5,
            taux_demo_pourcent: 0,
        },
    ]
}

impl DepoMemoire {
    fn nouveau() -> Self {
        Self::avec_articles(articles_test())
    }
    fn avec_articles(articles: Vec<Article>) -> Self {
        Self {
            articles: Arc::new(Mutex::new(articles)),
            ventes: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

/// Articles du cas signale : 2 x 4500 HT (groupe A) + 1 x 1200 HT (groupe B)
/// => total HT local 10200, total attendu (taux demo) 11820.
fn articles_cas_11820() -> Vec<Article> {
    vec![
        Article {
            id: 1,
            code: "ART001".into(),
            nom: "Riz parfume 5 kg".into(),
            prix_ht: 4500,
            groupe_taxe: "A".into(),
            stock: 100,
            taux_demo_pourcent: 18,
        },
        Article {
            id: 4,
            code: "ART004".into(),
            nom: "Pates alimentaires 500 g".into(),
            prix_ht: 1200,
            groupe_taxe: "B".into(),
            stock: 120,
            taux_demo_pourcent: 0,
        },
    ]
}

fn demande_cas_11820() -> DemandeVente {
    DemandeVente {
        client_nom: Some("Client Test".into()),
        client_ifu: None,
        type_paiement: Some("ESPECES".into()),
        lignes: vec![
            LignePanier {
                article_id: 1,
                quantite: 2,
            },
            LignePanier {
                article_id: 4,
                quantite: 1,
            },
        ],
    }
}

#[async_trait]
impl VenteRepository for DepoMemoire {
    async fn lister_articles(&self) -> RepoResult<Vec<Article>> {
        Ok(self.articles.lock().expect("mutex").clone())
    }
    async fn articles_par_ids(&self, ids: &[i64]) -> RepoResult<Vec<Article>> {
        Ok(self
            .articles
            .lock()
            .expect("mutex")
            .iter()
            .filter(|a| ids.contains(&a.id))
            .cloned()
            .collect())
    }
    async fn creer_vente(&self, v: NouvelleVente) -> RepoResult<Vente> {
        let mut ventes = self.ventes.lock().expect("mutex");
        if ventes.values().any(|x| x.reference == v.reference) {
            return Err(RepoError::ReferenceExistante(v.reference.clone()));
        }
        let mut articles = self.articles.lock().expect("mutex");
        for l in &v.lignes {
            let a = articles
                .iter_mut()
                .find(|a| a.id == l.article_id)
                .ok_or(RepoError::ArticleIntrouvable(l.article_id))?;
            if a.stock < l.quantite {
                return Err(RepoError::StockInsuffisant {
                    code: l.code.clone(),
                });
            }
            a.stock -= l.quantite;
        }
        let vente = Vente {
            id: v.id,
            reference: v.reference,
            statut: StatutVente::EnAttente,
            client_nom: v.client_nom,
            client_ifu: v.client_ifu,
            type_facture: "FV".into(),
            type_paiement: v.type_paiement,
            lignes: v
                .lignes
                .iter()
                .map(|l| LigneVente {
                    article_id: l.article_id,
                    code: l.code.clone(),
                    nom: l.nom.clone(),
                    prix_ht: l.prix_ht,
                    quantite: l.quantite,
                    groupe_taxe: l.groupe_taxe.clone(),
                    total_ligne: l.prix_ht * i64::from(l.quantite),
                })
                .collect(),
            total_ht: v.total_ht,
            total_attendu: v.total_attendu,
            uid_emecf: None,
            code_m_e_cef: None,
            nim: None,
            qr_code: None,
            counters: None,
            date_emecf: None,
            error_code: None,
            error_desc: None,
            message: None,
            tentatives: 0,
        };
        ventes.insert(vente.id, vente.clone());
        Ok(vente)
    }
    async fn obtenir(&self, id: Uuid) -> RepoResult<Option<Vente>> {
        Ok(self.ventes.lock().expect("mutex").get(&id).cloned())
    }
    async fn revendiquer(&self, id: Uuid) -> RepoResult<Revendication> {
        let mut ventes = self.ventes.lock().expect("mutex");
        let v = ventes.get_mut(&id).ok_or(RepoError::VenteIntrouvable(id))?;
        match v.statut {
            StatutVente::Normalisee | StatutVente::Rejetee => {
                Ok(Revendication::DejaTerminee(v.clone()))
            }
            StatutVente::EnCours => Ok(Revendication::EnCours),
            _ => {
                v.tentatives += 1;
                v.statut = StatutVente::EnCours;
                Ok(if v.uid_emecf.is_some() {
                    Revendication::AvecUid(v.clone())
                } else {
                    Revendication::AEnvoyer(v.clone())
                })
            }
        }
    }
    async fn enregistrer_uid(&self, id: Uuid, uid: &str) -> RepoResult<()> {
        let mut ventes = self.ventes.lock().expect("mutex");
        let v = ventes.get_mut(&id).ok_or(RepoError::VenteIntrouvable(id))?;
        if v.uid_emecf.is_none() {
            v.uid_emecf = Some(uid.to_string());
        }
        Ok(())
    }
    async fn marquer_normalisee(&self, id: Uuid, el: ElementsNormalisation) -> RepoResult<()> {
        let mut ventes = self.ventes.lock().expect("mutex");
        let v = ventes.get_mut(&id).ok_or(RepoError::VenteIntrouvable(id))?;
        v.statut = StatutVente::Normalisee;
        v.code_m_e_cef = el.code_m_e_cef;
        v.nim = el.nim;
        v.qr_code = el.qr_code;
        v.counters = el.counters;
        v.date_emecf = el.date_emecf;
        v.error_code = None;
        v.error_desc = None;
        v.message = None;
        Ok(())
    }
    async fn marquer_rejetee(&self, id: Uuid, code: &str, desc: &str) -> RepoResult<()> {
        let mut ventes = self.ventes.lock().expect("mutex");
        let v = ventes.get_mut(&id).ok_or(RepoError::VenteIntrouvable(id))?;
        v.statut = StatutVente::Rejetee;
        v.error_code = Some(code.to_string());
        v.error_desc = Some(desc.to_string());
        v.message = Some(desc.to_string());
        Ok(())
    }
    async fn marquer_a_retenter(&self, id: Uuid, message: &str) -> RepoResult<()> {
        let mut ventes = self.ventes.lock().expect("mutex");
        let v = ventes.get_mut(&id).ok_or(RepoError::VenteIntrouvable(id))?;
        v.statut = StatutVente::ARetenter;
        v.message = Some(message.to_string());
        Ok(())
    }
}

// ---------- Helpers ----------

fn demande() -> DemandeVente {
    // 2 x article 1 (1000 HT, groupe A) => HT 2000, attendu demo 2360.
    DemandeVente {
        client_nom: Some("Client Test".into()),
        client_ifu: None,
        type_paiement: Some("ESPECES".into()),
        lignes: vec![LignePanier {
            article_id: 1,
            quantite: 2,
        }],
    }
}

fn service_simule(
    scenario: ScenarioSimule,
) -> (FacturationService<DepoMemoire>, Arc<EmecefClientSimule>) {
    let simule = Arc::new(EmecefClientSimule::nouveau(scenario));
    let client: Arc<dyn EmecefClient> = simule.clone();
    (
        FacturationService::nouveau(DepoMemoire::nouveau(), client, "SIM-IFU".into()),
        simule,
    )
}

async fn nb_requetes(serveur: &MockServer, methode: &str, chemin: &str) -> usize {
    serveur
        .received_requests()
        .await
        .expect("requetes wiremock")
        .iter()
        .filter(|r| r.method.as_str() == methode && r.url.path() == chemin)
        .count()
}

// ---------- Tests client simule ----------

#[tokio::test]
async fn succes_simule() {
    let (service, _sim) = service_simule(ScenarioSimule::Succes);
    let vente = service.creer_et_normaliser(demande()).await.expect("vente");
    assert_eq!(vente.statut, StatutVente::Normalisee);
    assert_eq!(vente.total_attendu, 2360);
    assert!(vente.uid_emecf.as_deref().unwrap_or("").starts_with("SIM-"));
    assert_eq!(vente.code_m_e_cef.as_deref(), Some("SIM-CODE-MECEF"));
}

#[tokio::test]
async fn rejet_simule() {
    let (service, _sim) = service_simule(ScenarioSimule::Rejet);
    let vente = service.creer_et_normaliser(demande()).await.expect("vente");
    assert_eq!(vente.statut, StatutVente::Rejetee);
    assert_eq!(vente.error_code.as_deref(), Some("SIM-REJET"));
}

#[tokio::test]
async fn indisponibilite_simulee_puis_reessai_sans_doublon() {
    let (service, sim) = service_simule(ScenarioSimule::IndisponibiliteConfirmation);
    let vente = service.creer_et_normaliser(demande()).await.expect("vente");
    assert_eq!(vente.statut, StatutVente::ARetenter);
    assert!(
        vente.uid_emecf.is_some(),
        "l'uid doit etre conserve apres l'echec de confirmation"
    );
    assert_eq!(sim.nb_envois(), 1);

    let apres = service.normaliser(vente.id).await.expect("reessai");
    assert_eq!(apres.statut, StatutVente::Normalisee);
    assert_eq!(
        sim.nb_envois(),
        1,
        "le reessai ne doit PAS recreer de facture"
    );
    assert_eq!(sim.nb_confirmations(), 2);
}

#[tokio::test]
async fn panier_vide_rejete_localement() {
    let (service, _sim) = service_simule(ScenarioSimule::Succes);
    let res = service
        .creer_et_normaliser(DemandeVente {
            client_nom: None,
            client_ifu: None,
            type_paiement: None,
            lignes: vec![],
        })
        .await;
    assert!(res.is_err());
}

#[test]
fn construction_requete_reference_et_montants() {
    let (service, _sim) = service_simule(ScenarioSimule::Succes);
    let vente = Vente {
        id: Uuid::new_v4(),
        reference: "VENTE-TEST-1".into(),
        statut: StatutVente::EnAttente,
        client_nom: "Client".into(),
        client_ifu: None,
        type_facture: "FV".into(),
        type_paiement: "ESPECES".into(),
        lignes: vec![LigneVente {
            article_id: 1,
            code: "ART001".into(),
            nom: "Article A".into(),
            prix_ht: 1000,
            quantite: 2,
            groupe_taxe: "A".into(),
            total_ligne: 2000,
        }],
        total_ht: 2000,
        total_attendu: 2360,
        uid_emecf: None,
        code_m_e_cef: None,
        nim: None,
        qr_code: None,
        counters: None,
        date_emecf: None,
        error_code: None,
        error_desc: None,
        message: None,
        tentatives: 0,
    };
    let req = service.construire_requete(&vente);
    assert_eq!(req.reference.as_deref(), Some("VENTE-TEST-1"));
    assert_eq!(req.payment[0].amount, 2360);
    let json = serde_json::to_value(&req).expect("json");
    assert_eq!(json["items"][0]["taxGroup"], "A");
    assert_eq!(json["items"][0]["price"], 1000);
    assert_eq!(json["type"], "FV");
}

// ---------- Tests client reel contre wiremock (API simulee au niveau HTTP) ----------

fn service_wiremock(serveur: &MockServer) -> FacturationService<DepoMemoire> {
    service_wiremock_sur_depot(serveur, DepoMemoire::nouveau())
}

fn service_wiremock_sur_depot(
    serveur: &MockServer,
    depot: DepoMemoire,
) -> FacturationService<DepoMemoire> {
    let client = EmecefHttpClient::nouveau(
        &serveur.uri(),
        "token-de-test",
        std::time::Duration::from_secs(5),
    )
    .expect("client http");
    let client: Arc<dyn EmecefClient> = Arc::new(client);
    FacturationService::nouveau(depot, client, "IFU-TEST".into())
}

#[tokio::test]
async fn wiremock_succes_complet() {
    let serveur = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/invoice"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"uid": "TST-1", "ta": 360, "total": 2360})),
        )
        .mount(&serveur)
        .await;
    Mock::given(method("PUT"))
        .and(path("/api/invoice/TST-1/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "codeMECeFDGI": "TST-CODE", "nim": "TST-NIM", "qrCode": "TST-QR",
            "counters": "1", "dateTime": "2026-01-01T00:00:00"})))
        .mount(&serveur)
        .await;

    let vente = service_wiremock(&serveur)
        .creer_et_normaliser(demande())
        .await
        .expect("vente");
    assert_eq!(vente.statut, StatutVente::Normalisee);
    assert_eq!(vente.code_m_e_cef.as_deref(), Some("TST-CODE"));
    assert_eq!(nb_requetes(&serveur, "POST", "/api/invoice").await, 1);
    assert_eq!(
        nb_requetes(&serveur, "PUT", "/api/invoice/TST-1/confirm").await,
        1
    );
}

#[tokio::test]
async fn wiremock_montants_incoherents_ne_confirme_pas() {
    let serveur = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/invoice"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"uid": "TST-9", "total": 9999})),
        )
        .mount(&serveur)
        .await;
    Mock::given(method("PUT"))
        .and(path("/api/invoice/TST-9/confirm"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"codeMECeFDGI": "NE-DOIT-PAS-ETRE-OBTENU"})),
        )
        .mount(&serveur)
        .await;

    let vente = service_wiremock(&serveur)
        .creer_et_normaliser(demande())
        .await
        .expect("vente");
    assert_eq!(vente.statut, StatutVente::Rejetee);
    assert_eq!(vente.error_code.as_deref(), Some("MONTANT_INCOHERENT"));
    assert_eq!(
        nb_requetes(&serveur, "PUT", "/api/invoice/TST-9/confirm").await,
        0,
        "aucune confirmation apres des montants incoherents"
    );
}

#[tokio::test]
async fn wiremock_reessai_apres_panne_confirmation_sans_deuxieme_facture() {
    let serveur = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/invoice"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"uid": "TST-1", "ta": 360, "total": 2360})),
        )
        .mount(&serveur)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/invoice/TST-1"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"reference": "VENTE-TEST"})),
        )
        .mount(&serveur)
        .await;
    // 1re confirmation : 500 (panne), 2e : succes.
    Mock::given(method("PUT"))
        .and(path("/api/invoice/TST-1/confirm"))
        .respond_with(ConfirmSequence {
            appels: AtomicUsize::new(0),
        })
        .mount(&serveur)
        .await;

    let service = service_wiremock(&serveur);
    let vente = service.creer_et_normaliser(demande()).await.expect("vente");
    assert_eq!(vente.statut, StatutVente::ARetenter);
    assert_eq!(vente.uid_emecf.as_deref(), Some("TST-1"));

    let apres = service.normaliser(vente.id).await.expect("reessai");
    assert_eq!(apres.statut, StatutVente::Normalisee);
    assert_eq!(apres.code_m_e_cef.as_deref(), Some("TST-CODE"));
    assert_eq!(
        nb_requetes(&serveur, "POST", "/api/invoice").await,
        1,
        "un seul POST /api/invoice malgre le reessai"
    );
    assert_eq!(
        nb_requetes(&serveur, "GET", "/api/invoice/TST-1").await,
        1,
        "le reessai verifie l'etat cote API avant de confirmer"
    );
}

// ---------- Cas signale : total HT local 10200, total attendu 11820 ----------

#[tokio::test]
async fn simule_cas_10200_ht_11820_attendu_normalisee() {
    // Le client simule calcule le meme total attendu (HT + taxe demo du
    // groupe A) : la vente passe Normalisee uniquement si le total recu
    // vaut 11820. Le 10200 visible dans la reponse locale est total_ht.
    let simule = Arc::new(EmecefClientSimule::nouveau(ScenarioSimule::Succes));
    let client: Arc<dyn EmecefClient> = simule.clone();
    let service = FacturationService::nouveau(
        DepoMemoire::avec_articles(articles_cas_11820()),
        client,
        "SIM-IFU".into(),
    );
    let vente = service
        .creer_et_normaliser(demande_cas_11820())
        .await
        .expect("vente");
    assert_eq!(vente.total_ht, 10200);
    assert_eq!(vente.total_attendu, 11820);
    assert_eq!(vente.statut, StatutVente::Normalisee);
    assert_eq!(simule.nb_envois(), 1);
}

#[tokio::test]
async fn wiremock_cas_total_recu_10200_rejete_sans_confirmation() {
    // Meme panier (attendu 11820) mais l'API renvoie total=10200 :
    // la demande ne doit pas etre confirmee, statut Rejetee explicite.
    let serveur = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/invoice"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"uid": "TST-11820", "total": 10200})),
        )
        .mount(&serveur)
        .await;
    Mock::given(method("PUT"))
        .and(path("/api/invoice/TST-11820/confirm"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"codeMECeFDGI": "NE-DOIT-PAS-ETRE-OBTENU"})),
        )
        .mount(&serveur)
        .await;

    let service =
        service_wiremock_sur_depot(&serveur, DepoMemoire::avec_articles(articles_cas_11820()));
    let vente = service
        .creer_et_normaliser(demande_cas_11820())
        .await
        .expect("vente");
    assert_eq!(vente.total_ht, 10200);
    assert_eq!(vente.total_attendu, 11820);
    assert_eq!(vente.statut, StatutVente::Rejetee);
    assert_eq!(vente.error_code.as_deref(), Some("MONTANT_INCOHERENT"));
    let desc = vente.error_desc.as_deref().unwrap_or("");
    assert!(desc.contains("total recu 10200"), "message: {desc}");
    assert!(desc.contains("total attendu 11820"), "message: {desc}");
    assert_eq!(
        nb_requetes(&serveur, "PUT", "/api/invoice/TST-11820/confirm").await,
        0,
        "aucune confirmation quand le total renvoye ne correspond pas au total attendu"
    );
}
