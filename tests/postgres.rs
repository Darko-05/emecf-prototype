use emecf_prototype::config::ScenarioSimule;
use emecf_prototype::domain::StatutVente;
use emecf_prototype::emecef::{EmecefClient, EmecefClientSimule};
use emecf_prototype::repository::PgVenteRepository;
use emecf_prototype::services::facturation::{DemandeVente, FacturationService, LignePanier};
use sqlx::Row;
use std::sync::Arc;

/// Preuve PostgreSQL reelle : apres une panne a la confirmation
/// (statut ARetenter, uid deja stocke), un nouvel essai ne cree pas
/// de deuxieme facture (un seul envoi, une seule ligne en base).
#[sqlx::test]
async fn reessai_sans_deuxieme_facture_postgres(pool: sqlx::PgPool) {
    let simule = Arc::new(EmecefClientSimule::nouveau(
        ScenarioSimule::IndisponibiliteConfirmation,
    ));
    let client: Arc<dyn EmecefClient> = simule.clone();
    let service = FacturationService::nouveau(
        PgVenteRepository::nouveau(pool.clone()),
        client,
        "SIM-IFU".into(),
    );

    let article_id: i64 = sqlx::query("SELECT id FROM articles WHERE code = 'ART001'")
        .fetch_one(&pool)
        .await
        .expect("article seed present (migrations jouees par sqlx::test)")
        .try_get("id")
        .expect("id article");

    let vente = service
        .creer_et_normaliser(DemandeVente {
            client_nom: Some("Client Test".into()),
            client_ifu: None,
            type_paiement: Some("ESPECES".into()),
            lignes: vec![LignePanier {
                article_id,
                quantite: 1,
            }],
        })
        .await
        .expect("vente");
    assert_eq!(vente.statut, StatutVente::ARetenter);
    assert!(
        vente.uid_emecf.is_some(),
        "uid conserve malgre la panne de confirmation"
    );
    assert_eq!(simule.nb_envois(), 1);

    let apres = service.normaliser(vente.id).await.expect("reessai");
    assert_eq!(apres.statut, StatutVente::Normalisee);
    assert_eq!(apres.uid_emecf, vente.uid_emecf);
    assert_eq!(
        simule.nb_envois(),
        1,
        "aucun deuxieme POST /api/invoice au reessai"
    );

    let nb_ventes: i64 = sqlx::query("SELECT COUNT(*) AS n FROM ventes")
        .fetch_one(&pool)
        .await
        .expect("comptage ventes")
        .try_get("n")
        .expect("compteur");
    assert_eq!(nb_ventes, 1);
    let nb_uid: i64 = sqlx::query(
        "SELECT COUNT(DISTINCT uid_emecf) AS n FROM ventes WHERE uid_emecf IS NOT NULL",
    )
    .fetch_one(&pool)
    .await
    .expect("comptage uid")
    .try_get("n")
    .expect("compteur uid");
    assert_eq!(nb_uid, 1);
}
