use crate::config::taux_demo_pourcent;
use crate::domain::Vente;
use crate::emecef::{
    ClientDto, EmecefClient, EmecefError, GroupeTaxe, InvoiceRequestDataDto, ItemDto, OperatorDto,
    PaymentDto, TypeFacture, TypePaiement,
};
use crate::error::{AppError, AppResult};
use crate::repository::{
    ElementsNormalisation, NouvelleLigne, NouvelleVente, RepoError, Revendication, VenteRepository,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct LignePanier {
    pub article_id: i64,
    pub quantite: i32,
}

#[derive(Debug, Deserialize)]
pub struct DemandeVente {
    pub client_nom: Option<String>,
    pub client_ifu: Option<String>,
    pub type_paiement: Option<String>,
    pub lignes: Vec<LignePanier>,
}

/// Logique metier : creation locale de la vente, puis normalisation e-MECeF
/// (construction de la requete, envoi, verification, confirmation, enregistrement).
pub struct FacturationService<R: VenteRepository> {
    repo: R,
    client: Arc<dyn EmecefClient>,
    ifu_vendeur: String,
}

impl<R: VenteRepository> FacturationService<R> {
    pub fn nouveau(repo: R, client: Arc<dyn EmecefClient>, ifu_vendeur: String) -> Self {
        Self {
            repo,
            client,
            ifu_vendeur,
        }
    }
    pub fn repo(&self) -> &R {
        &self.repo
    }

    fn mapper_repo(e: RepoError) -> AppError {
        match e {
            RepoError::ArticleIntrouvable(id) => {
                AppError::RequeteInvalide(format!("article {id} introuvable"))
            }
            RepoError::StockInsuffisant { code } => {
                AppError::RequeteInvalide(format!("stock insuffisant pour {code}"))
            }
            RepoError::ReferenceExistante(r) => {
                AppError::Conflit(format!("reference deja utilisee: {r}"))
            }
            RepoError::VenteIntrouvable(id) => {
                AppError::Introuvable(format!("vente {id} introuvable"))
            }
            RepoError::Base(m) => AppError::Interne(m),
        }
    }

    /// Cree la vente locale (reference unique stockee AVANT tout envoi),
    /// puis declenche la normalisation.
    pub async fn creer_et_normaliser(&self, demande: DemandeVente) -> AppResult<Vente> {
        if demande.lignes.is_empty() {
            return Err(AppError::RequeteInvalide("panier vide".into()));
        }
        if demande.lignes.iter().any(|l| l.quantite <= 0) {
            return Err(AppError::RequeteInvalide(
                "quantite doit etre positive".into(),
            ));
        }
        let ids: Vec<i64> = demande.lignes.iter().map(|l| l.article_id).collect();
        let articles = self
            .repo
            .articles_par_ids(&ids)
            .await
            .map_err(Self::mapper_repo)?;
        let par_id: HashMap<i64, _> = articles.iter().map(|a| (a.id, a)).collect();
        let mut lignes = Vec::new();
        let mut total_ht: i64 = 0;
        let mut total_attendu: i64 = 0;
        for l in &demande.lignes {
            let a = par_id.get(&l.article_id).ok_or_else(|| {
                AppError::RequeteInvalide(format!("article {} introuvable", l.article_id))
            })?;
            let sous_total = a.prix_ht * i64::from(l.quantite);
            total_ht += sous_total;
            total_attendu += sous_total + sous_total * taux_demo_pourcent(&a.groupe_taxe) / 100;
            lignes.push(NouvelleLigne {
                article_id: a.id,
                code: a.code.clone(),
                nom: a.nom.clone(),
                prix_ht: a.prix_ht,
                quantite: l.quantite,
                groupe_taxe: a.groupe_taxe.clone(),
            });
        }
        let vente = self
            .repo
            .creer_vente(NouvelleVente {
                id: Uuid::new_v4(),
                reference: format!("VENTE-{}", Uuid::new_v4()),
                client_nom: demande
                    .client_nom
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "Client comptant".into()),
                client_ifu: demande.client_ifu.filter(|s| !s.trim().is_empty()),
                type_paiement: demande
                    .type_paiement
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "ESPECES".into()),
                lignes,
                total_ht,
                total_attendu,
            })
            .await
            .map_err(Self::mapper_repo)?;
        self.normaliser(vente.id).await
    }

    /// Construction pure de la requete e-MECeF a partir de la vente locale.
    pub fn construire_requete(&self, vente: &Vente) -> InvoiceRequestDataDto {
        let paiement = match vente.type_paiement.as_str() {
            "VIREMENT" => TypePaiement::VIREMENT,
            "CARTEBANCAIRE" => TypePaiement::CARTEBANCAIRE,
            "MOBILEMONEY" => TypePaiement::MOBILEMONEY,
            "CHEQUES" => TypePaiement::CHEQUES,
            "CREDIT" => TypePaiement::CREDIT,
            "AUTRE" => TypePaiement::AUTRE,
            _ => TypePaiement::ESPECES,
        };
        InvoiceRequestDataDto {
            ifu: if self.ifu_vendeur.is_empty() {
                None
            } else {
                Some(self.ifu_vendeur.clone())
            },
            aib: None, // A CONFIRMER : regles AIB non documentees dans le Swagger.
            type_facture: TypeFacture::FV, // A CONFIRMER : descriptions des types FV/FA/EV/EA absentes du Swagger.
            items: vente
                .lignes
                .iter()
                .map(|l| ItemDto {
                    code: Some(l.code.clone()),
                    name: Some(l.nom.clone()),
                    price: l.prix_ht,
                    quantity: f64::from(l.quantite),
                    tax_group: GroupeTaxe::depuis_str(&l.groupe_taxe),
                    tax_specific: None,
                    original_price: None,
                    price_modification: None,
                })
                .collect(),
            client: ClientDto {
                ifu: vente.client_ifu.clone(),
                name: Some(vente.client_nom.clone()),
                contact: None,
                address: None,
            },
            operator: OperatorDto {
                id: Some("caisse-1".into()),
                name: Some("Caisse 1".into()),
            },
            payment: vec![PaymentDto {
                name: paiement,
                amount: vente.total_attendu,
            }],
            reference: Some(vente.reference.clone()),
        }
    }

    async fn relire(&self, id: Uuid) -> AppResult<Vente> {
        self.repo
            .obtenir(id)
            .await
            .map_err(Self::mapper_repo)?
            .ok_or_else(|| AppError::Introuvable(format!("vente {id} introuvable")))
    }

    /// Etape 4 du flux : envoi (si necessaire) -> verification -> confirmation -> enregistrement.
    /// Anti-doublon : si un uid est deja stocke, on ne re-POSTe jamais ;
    /// on verifie la facture cote API (GET) puis on confirme.
    pub async fn normaliser(&self, id: Uuid) -> AppResult<Vente> {
        let revendication = self.repo.revendiquer(id).await.map_err(Self::mapper_repo)?;
        let (vente, uid_a_confirmer) = match revendication {
            Revendication::DejaTerminee(v) => return Ok(v),
            Revendication::EnCours => {
                return Err(AppError::Conflit(
                    "un essai de normalisation est deja en cours pour cette vente".into(),
                ))
            }
            Revendication::AEnvoyer(v) => {
                let requete = self.construire_requete(&v);
                tracing::info!(vente = %v.id, reference = %v.reference, total_attendu = v.total_attendu, simulation = self.client.mode_simulation(), "envoi de la demande de facture");
                match self.client.envoyer_facture(&requete).await {
                    Ok(resp) => {
                        // Le total recu est journalise (distinct du total_ht local)
                        // avant toute decision de confirmation.
                        tracing::info!(vente = %v.id, total_recu = resp.total, total_attendu = v.total_attendu, total_ht_local = v.total_ht, "reponse e-MECeF recue");
                        if let Some(code) = resp.error_code.filter(|s| !s.is_empty()) {
                            let desc = resp.error_desc.unwrap_or_else(|| "rejet e-MECeF".into());
                            tracing::warn!(vente = %v.id, error_code = %code, "facture rejetee par e-MECeF");
                            self.repo
                                .marquer_rejetee(id, &code, &desc)
                                .await
                                .map_err(Self::mapper_repo)?;
                            return self.relire(id).await;
                        }
                        let uid = match resp.uid.filter(|s| !s.is_empty()) {
                            Some(u) => u,
                            None => {
                                let msg = "reponse e-MECeF sans uid ni errorCode: reponse incomplete, reessayez".to_string();
                                self.repo
                                    .marquer_a_retenter(id, &msg)
                                    .await
                                    .map_err(Self::mapper_repo)?;
                                return self.relire(id).await;
                            }
                        };
                        if resp.total != v.total_attendu {
                            let desc = format!(
                                "montants incoherents: total recu {} != total attendu {} (uid {})",
                                resp.total, v.total_attendu, uid
                            );
                            tracing::warn!(vente = %v.id, "{}", desc);
                            self.repo
                                .enregistrer_uid(id, &uid)
                                .await
                                .map_err(Self::mapper_repo)?;
                            self.repo
                                .marquer_rejetee(id, "MONTANT_INCOHERENT", &desc)
                                .await
                                .map_err(Self::mapper_repo)?;
                            return self.relire(id).await;
                        }
                        self.repo
                            .enregistrer_uid(id, &uid)
                            .await
                            .map_err(Self::mapper_repo)?;
                        (v, uid)
                    }
                    Err(EmecefError::Indisponible(m)) => {
                        tracing::warn!(vente = %v.id, erreur = %m, "e-MECeF injoignable");
                        self.repo
                            .marquer_a_retenter(id, &m)
                            .await
                            .map_err(Self::mapper_repo)?;
                        return self.relire(id).await;
                    }
                    Err(EmecefError::RejetApi { statut, corps }) => {
                        let desc = format!("HTTP {statut}: {corps}");
                        self.repo
                            .marquer_rejetee(id, "REJET_API", &desc)
                            .await
                            .map_err(Self::mapper_repo)?;
                        return self.relire(id).await;
                    }
                    Err(EmecefError::Protocole(m)) => {
                        self.repo
                            .marquer_a_retenter(id, &m)
                            .await
                            .map_err(Self::mapper_repo)?;
                        return self.relire(id).await;
                    }
                }
            }
            Revendication::AvecUid(v) => {
                let uid = v.uid_emecf.clone().expect("uid present");
                tracing::info!(vente = %v.id, uid_emecf = %uid, "uid deja connu: verification cote API, pas de nouvel envoi");
                match self.client.obtenir_facture(&uid).await {
                    Ok(_) => (v, uid),
                    Err(EmecefError::Indisponible(m)) => {
                        self.repo
                            .marquer_a_retenter(id, &m)
                            .await
                            .map_err(Self::mapper_repo)?;
                        return self.relire(id).await;
                    }
                    Err(e) => {
                        self.repo
                            .marquer_a_retenter(id, &e.to_string())
                            .await
                            .map_err(Self::mapper_repo)?;
                        return self.relire(id).await;
                    }
                }
            }
        };

        // Confirmation (appelee seulement apres verification des montants).
        let uid = uid_a_confirmer;
        match self.client.confirmer(&uid).await {
            Ok(sec) => {
                if let Some(code) = sec.error_code.filter(|s| !s.is_empty()) {
                    let desc = sec
                        .error_desc
                        .unwrap_or_else(|| "erreur a la confirmation".into());
                    self.repo
                        .marquer_rejetee(id, &code, &desc)
                        .await
                        .map_err(Self::mapper_repo)?;
                } else {
                    self.repo
                        .marquer_normalisee(
                            id,
                            ElementsNormalisation {
                                code_m_e_cef: sec.code_m_e_cef_dgi,
                                nim: sec.nim,
                                qr_code: sec.qr_code,
                                counters: sec.counters,
                                date_emecf: sec.date_time,
                            },
                        )
                        .await
                        .map_err(Self::mapper_repo)?;
                    tracing::info!(vente = %vente.id, uid_emecf = %uid, "facture normalisee");
                }
            }
            Err(EmecefError::Indisponible(m)) => {
                // L'uid reste stocke : le reessai confirmera sans recreer de facture.
                self.repo
                    .marquer_a_retenter(id, &m)
                    .await
                    .map_err(Self::mapper_repo)?;
            }
            Err(e) => {
                self.repo
                    .marquer_a_retenter(id, &e.to_string())
                    .await
                    .map_err(Self::mapper_repo)?;
            }
        }
        self.relire(id).await
    }
}
