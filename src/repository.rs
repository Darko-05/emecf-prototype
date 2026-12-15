use crate::config::taux_demo_pourcent;
use crate::domain::{Article, LigneVente, StatutVente, Vente};
use async_trait::async_trait;
use sqlx::PgPool;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum RepoError {
    #[error("article introuvable: id={0}")]
    ArticleIntrouvable(i64),
    #[error("stock insuffisant pour l'article {code}")]
    StockInsuffisant { code: String },
    #[error("reference deja utilisee: {0}")]
    ReferenceExistante(String),
    #[error("vente introuvable: {0}")]
    VenteIntrouvable(Uuid),
    #[error("erreur base de donnees: {0}")]
    Base(String),
}

pub type RepoResult<T> = Result<T, RepoError>;

#[derive(Debug, Clone)]
pub struct NouvelleLigne {
    pub article_id: i64,
    pub code: String,
    pub nom: String,
    pub prix_ht: i64,
    pub quantite: i32,
    pub groupe_taxe: String,
}

#[derive(Debug, Clone)]
pub struct NouvelleVente {
    pub id: Uuid,
    pub reference: String,
    pub client_nom: String,
    pub client_ifu: Option<String>,
    pub type_paiement: String,
    pub lignes: Vec<NouvelleLigne>,
    pub total_ht: i64,
    pub total_attendu: i64,
}

#[derive(Debug, Clone)]
pub struct ElementsNormalisation {
    pub code_m_e_cef: Option<String>,
    pub nim: Option<String>,
    pub qr_code: Option<String>,
    pub counters: Option<String>,
    pub date_emecf: Option<String>,
}

/// Resultat de la revendication d'un essai de normalisation (verrouillee en base).
#[derive(Debug, Clone)]
pub enum Revendication {
    /// Aucun uid encore : le service doit POSTer (avec la reference stockee).
    AEnvoyer(Vente),
    /// Un uid est deja connu chez e-MECeF : NE PAS re-POSTer, verifier puis confirmer.
    AvecUid(Vente),
    /// Deja normalisee : ne rien renvoyer.
    DejaTerminee(Vente),
    /// Un autre essai est en cours.
    EnCours,
}

#[async_trait]
pub trait VenteRepository: Send + Sync {
    async fn lister_articles(&self) -> RepoResult<Vec<Article>>;
    async fn articles_par_ids(&self, ids: &[i64]) -> RepoResult<Vec<Article>>;
    /// Insere la vente (reference unique) + lignes et decremente le stock,
    /// dans une seule transaction.
    async fn creer_vente(&self, v: NouvelleVente) -> RepoResult<Vente>;
    async fn obtenir(&self, id: Uuid) -> RepoResult<Option<Vente>>;
    /// SELECT ... FOR UPDATE (PostgreSQL) dans une courte transaction :
    /// passe le statut a EnCours et incremente les tentatives.
    /// La transaction est COMMITEE avant l'appel HTTP (jamais de verrou pendant le reseau).
    async fn revendiquer(&self, id: Uuid) -> RepoResult<Revendication>;
    async fn enregistrer_uid(&self, id: Uuid, uid: &str) -> RepoResult<()>;
    async fn marquer_normalisee(&self, id: Uuid, el: ElementsNormalisation) -> RepoResult<()>;
    async fn marquer_rejetee(&self, id: Uuid, code: &str, desc: &str) -> RepoResult<()>;
    async fn marquer_a_retenter(&self, id: Uuid, message: &str) -> RepoResult<()>;
}

pub struct PgVenteRepository {
    pool: PgPool,
}
impl PgVenteRepository {
    pub fn nouveau(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct ArticleRow {
    id: i64,
    code: String,
    nom: String,
    prix_ht: i64,
    groupe_taxe: String,
    stock: i32,
}
impl From<ArticleRow> for Article {
    fn from(r: ArticleRow) -> Self {
        let taux = taux_demo_pourcent(&r.groupe_taxe);
        Self {
            id: r.id,
            code: r.code,
            nom: r.nom,
            prix_ht: r.prix_ht,
            groupe_taxe: r.groupe_taxe,
            stock: r.stock,
            taux_demo_pourcent: taux,
        }
    }
}

#[derive(sqlx::FromRow)]
struct VenteRow {
    id: Uuid,
    reference: String,
    statut: String,
    client_nom: String,
    client_ifu: Option<String>,
    type_facture: String,
    type_paiement: String,
    total_ht: i64,
    total_attendu: i64,
    uid_emecf: Option<String>,
    code_m_e_cef: Option<String>,
    nim: Option<String>,
    qr_code: Option<String>,
    counters: Option<String>,
    date_emecf: Option<String>,
    error_code: Option<String>,
    error_desc: Option<String>,
    message: Option<String>,
    tentatives: i32,
}

#[derive(sqlx::FromRow)]
struct LigneRow {
    article_id: i64,
    code: String,
    nom: String,
    prix_ht: i64,
    quantite: i32,
    groupe_taxe: String,
    total_ligne: i64,
}

async fn charger_vente(pool: &PgPool, id: Uuid) -> RepoResult<Option<Vente>> {
    let row = sqlx::query_as::<_, VenteRow>(
        "SELECT id, reference, statut, client_nom, client_ifu, type_facture, type_paiement, \
         total_ht, total_attendu, uid_emecf, code_m_e_cef, nim, qr_code, counters, date_emecf, \
         error_code, error_desc, message, tentatives FROM ventes WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|e| RepoError::Base(e.to_string()))?;
    let Some(row) = row else { return Ok(None) };
    let lignes = sqlx::query_as::<_, LigneRow>(
        "SELECT article_id, code, nom, prix_ht, quantite, groupe_taxe, total_ligne \
         FROM vente_lignes WHERE vente_id = $1 ORDER BY id",
    )
    .bind(id)
    .fetch_all(pool)
    .await
    .map_err(|e| RepoError::Base(e.to_string()))?
    .into_iter()
    .map(|l| LigneVente {
        article_id: l.article_id,
        code: l.code,
        nom: l.nom,
        prix_ht: l.prix_ht,
        quantite: l.quantite,
        groupe_taxe: l.groupe_taxe,
        total_ligne: l.total_ligne,
    })
    .collect();
    Ok(Some(Vente {
        id: row.id,
        reference: row.reference,
        statut: StatutVente::depuis_str(&row.statut).unwrap_or(StatutVente::EnAttente),
        client_nom: row.client_nom,
        client_ifu: row.client_ifu,
        type_facture: row.type_facture,
        type_paiement: row.type_paiement,
        lignes,
        total_ht: row.total_ht,
        total_attendu: row.total_attendu,
        uid_emecf: row.uid_emecf,
        code_m_e_cef: row.code_m_e_cef,
        nim: row.nim,
        qr_code: row.qr_code,
        counters: row.counters,
        date_emecf: row.date_emecf,
        error_code: row.error_code,
        error_desc: row.error_desc,
        message: row.message,
        tentatives: row.tentatives,
    }))
}

#[async_trait]
impl VenteRepository for PgVenteRepository {
    async fn lister_articles(&self) -> RepoResult<Vec<Article>> {
        let rows = sqlx::query_as::<_, ArticleRow>(
            "SELECT id, code, nom, prix_ht, groupe_taxe, stock FROM articles ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| RepoError::Base(e.to_string()))?;
        Ok(rows.into_iter().map(Article::from).collect())
    }

    async fn articles_par_ids(&self, ids: &[i64]) -> RepoResult<Vec<Article>> {
        let rows = sqlx::query_as::<_, ArticleRow>(
            "SELECT id, code, nom, prix_ht, groupe_taxe, stock FROM articles WHERE id = ANY($1)",
        )
        .bind(ids)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| RepoError::Base(e.to_string()))?;
        Ok(rows.into_iter().map(Article::from).collect())
    }

    async fn creer_vente(&self, v: NouvelleVente) -> RepoResult<Vente> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| RepoError::Base(e.to_string()))?;
        let ins = sqlx::query(
            "INSERT INTO ventes (id, reference, statut, client_nom, client_ifu, type_paiement, total_ht, total_attendu) \
             VALUES ($1,$2,'EnAttente',$3,$4,$5,$6,$7)",
        )
        .bind(v.id).bind(&v.reference).bind(&v.client_nom).bind(&v.client_ifu)
        .bind(&v.type_paiement).bind(v.total_ht).bind(v.total_attendu)
        .execute(&mut *tx)
        .await;
        match ins {
            Ok(_) => {}
            Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
                return Err(RepoError::ReferenceExistante(v.reference.clone()))
            }
            Err(e) => return Err(RepoError::Base(e.to_string())),
        }
        for l in &v.lignes {
            let dec =
                sqlx::query("UPDATE articles SET stock = stock - $1 WHERE id = $2 AND stock >= $1")
                    .bind(l.quantite)
                    .bind(l.article_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| RepoError::Base(e.to_string()))?;
            if dec.rows_affected() == 0 {
                return Err(RepoError::StockInsuffisant {
                    code: l.code.clone(),
                });
            }
            sqlx::query(
                "INSERT INTO vente_lignes (vente_id, article_id, code, nom, prix_ht, quantite, groupe_taxe, total_ligne) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
            )
            .bind(v.id).bind(l.article_id).bind(&l.code).bind(&l.nom).bind(l.prix_ht)
            .bind(l.quantite).bind(&l.groupe_taxe).bind(l.prix_ht * i64::from(l.quantite))
            .execute(&mut *tx)
            .await
            .map_err(|e| RepoError::Base(e.to_string()))?;
        }
        tx.commit()
            .await
            .map_err(|e| RepoError::Base(e.to_string()))?;
        charger_vente(&self.pool, v.id)
            .await
            .map(|o| o.expect("vente creee"))
    }

    async fn obtenir(&self, id: Uuid) -> RepoResult<Option<Vente>> {
        charger_vente(&self.pool, id).await
    }

    async fn revendiquer(&self, id: Uuid) -> RepoResult<Revendication> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| RepoError::Base(e.to_string()))?;
        let row = sqlx::query_as::<_, VenteRow>(
            "SELECT id, reference, statut, client_nom, client_ifu, type_facture, type_paiement, \
             total_ht, total_attendu, uid_emecf, code_m_e_cef, nim, qr_code, counters, date_emecf, \
             error_code, error_desc, message, tentatives FROM ventes WHERE id = $1 FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| RepoError::Base(e.to_string()))?;
        let Some(row) = row else {
            return Err(RepoError::VenteIntrouvable(id));
        };
        let statut = StatutVente::depuis_str(&row.statut).unwrap_or(StatutVente::EnAttente);
        if statut == StatutVente::Normalisee {
            tx.commit()
                .await
                .map_err(|e| RepoError::Base(e.to_string()))?;
            return charger_vente(&self.pool, id)
                .await
                .map(|o| Revendication::DejaTerminee(o.expect("vente")));
        }
        if statut == StatutVente::EnCours {
            tx.rollback()
                .await
                .map_err(|e| RepoError::Base(e.to_string()))?;
            return Ok(Revendication::EnCours);
        }
        if statut == StatutVente::Rejetee {
            // Un rejet explicite (donnees invalides) ne se reessaie pas tout seul.
            tx.rollback()
                .await
                .map_err(|e| RepoError::Base(e.to_string()))?;
            return charger_vente(&self.pool, id)
                .await
                .map(|o| Revendication::DejaTerminee(o.expect("vente")));
        }
        let avec_uid = row.uid_emecf.is_some();
        sqlx::query("UPDATE ventes SET statut = 'EnCours', tentatives = tentatives + 1, modifie_le = now() WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| RepoError::Base(e.to_string()))?;
        tx.commit()
            .await
            .map_err(|e| RepoError::Base(e.to_string()))?;
        let vente = charger_vente(&self.pool, id).await?.expect("vente");
        Ok(if avec_uid {
            Revendication::AvecUid(vente)
        } else {
            Revendication::AEnvoyer(vente)
        })
    }

    async fn enregistrer_uid(&self, id: Uuid, uid: &str) -> RepoResult<()> {
        sqlx::query("UPDATE ventes SET uid_emecf = $1, modifie_le = now() WHERE id = $2 AND uid_emecf IS NULL")
            .bind(uid).bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Base(e.to_string()))?;
        Ok(())
    }

    async fn marquer_normalisee(&self, id: Uuid, el: ElementsNormalisation) -> RepoResult<()> {
        sqlx::query(
            "UPDATE ventes SET statut = 'Normalisee', code_m_e_cef = $1, nim = $2, qr_code = $3, \
             counters = $4, date_emecf = $5, error_code = NULL, error_desc = NULL, message = NULL, \
             modifie_le = now() WHERE id = $6",
        )
        .bind(&el.code_m_e_cef)
        .bind(&el.nim)
        .bind(&el.qr_code)
        .bind(&el.counters)
        .bind(&el.date_emecf)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| RepoError::Base(e.to_string()))?;
        Ok(())
    }

    async fn marquer_rejetee(&self, id: Uuid, code: &str, desc: &str) -> RepoResult<()> {
        sqlx::query(
            "UPDATE ventes SET statut = 'Rejetee', error_code = $1, error_desc = $2, message = $3, modifie_le = now() WHERE id = $4",
        )
        .bind(code).bind(desc).bind(desc).bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| RepoError::Base(e.to_string()))?;
        Ok(())
    }

    async fn marquer_a_retenter(&self, id: Uuid, message: &str) -> RepoResult<()> {
        sqlx::query(
            "UPDATE ventes SET statut = 'ARetenter', message = $1, modifie_le = now() WHERE id = $2",
        )
        .bind(message).bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| RepoError::Base(e.to_string()))?;
        Ok(())
    }
}
