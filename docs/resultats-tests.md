# Rapport de résultats de tests — partie 2

Environnement : Windows, rustc 1.100.0. Commandes : `cargo test` (avec `DATABASE_URL` vers le PostgreSQL Docker local, requis par le test `#[sqlx::test]`), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`. Aucun appel réel à la DGI (mode simulation + wiremock uniquement ; pas d'accès au bac à sable pour le moment).

| # | Cas | Résultat attendu | Résultat obtenu |
|---|---|---|---|
| 1 | Succès simulé (`succes_simule`) | Vente `Normalisee`, uid/code SIM- présents, total attendu 2360 | OK |
| 2 | Rejet simulé (`rejet_simule`) | Vente `Rejetee`, `errorCode=SIM-REJET` | OK |
| 3 | Indisponibilité à la confirmation puis réessai (`indisponibilite_simulee_puis_reessai_sans_doublon`) | 1er essai `ARetenter` avec uid conservé ; réessai `Normalisee` ; **1 seul envoi** de facture | OK |
| 4 | Panier vide (`panier_vide_rejete_localement`) | Erreur requête invalide, aucune vente créée | OK |
| 5 | Construction de la requête (`construction_requete_reference_et_montants`) | `reference` = référence de vente, `payment.amount` = total attendu, `taxGroup`/`price`/`type` sérialisés comme dans le Swagger | OK |
| 6 | Client réel contre wiremock, succès complet (`wiremock_succes_complet`) | POST puis PUT confirm, vente `Normalisee`, code MECeF de la maquette | OK |
| 7 | Montants incohérents (`wiremock_montants_incoherents_ne_confirme_pas`) | Vente `Rejetee` (MONTANT_INCOHERENT), **zéro** appel de confirmation | OK |
| 8 | Panne de confirmation puis réessai (`wiremock_reessai_apres_panne_confirmation_sans_deuxieme_facture`) | 1er essai `ARetenter` (uid TST-1), réessai : GET de vérification puis confirmation, **1 seul POST /api/invoice** | OK |
| 9 | Cas signalé 10200/11820, côté simulé (`simule_cas_10200_ht_11820_attendu_normalisee`) | Panier 2 × 4500 (A) + 1 × 1200 (B) : `total_ht=10200`, `total_attendu=11820`, vente `Normalisee` (le total renvoyé par le client simulé vaut donc 11820) | OK |
| 10 | Cas signalé 10200/11820, total renvoyé incohérent (`wiremock_cas_total_recu_10200_rejete_sans_confirmation`) | L'API renvoie `total=10200` pour un attendu de 11820 : vente `Rejetee` (`MONTANT_INCOHERENT`, message avec les deux montants), **zéro** confirmation | OK |
| 11 | Réessai sans deuxième facture, PostgreSQL réel (`#[sqlx::test] reessai_sans_deuxieme_facture_postgres`) | Panne simulée à la confirmation : 1er essai `ARetenter` avec uid stocké en base ; réessai `Normalisee`, même uid, **1 seul envoi** et **1 seule ligne** dans `ventes` | OK |

Synthèse : **11 tests passés, 0 échec, 0 ignoré** (10 dans `tests/facturation.rs`, 1 dans `tests/postgres.rs`). `cargo fmt --check` et `cargo clippy --all-targets -- -D warnings` : verts (code de sortie 0).

## Explication de l'écart 10200 / 11820

Le 10200 observé est le champ **`total_ht` local** (somme HT du panier : 2 × 4500 + 1200), exposé tel quel dans la réponse de l'API locale. Le total **renvoyé par le client e-MECeF simulé** vaut, lui, 11820 (HT + taxe de démonstration du groupe A), exactement le `total_attendu` : la vérification `total_recu == total_attendu` réussit donc, ce qui prouve au passage que le client simulé ne renvoie pas 10200. Le total reçu n'était jusqu'ici ni persisté ni journalisé, d'où la confusion possible. Depuis ce lot : le total reçu est journalisé (`total_recu`, distinct de `total_ht_local`) et le cas exact est couvert par les tests n° 9 (cohérent → normalisée) et n° 10 (incohérent → `Rejetee`/`MONTANT_INCOHERENT`, aucune confirmation).

Vérification PostgreSQL réelle (Docker, mode simulation, faite le 15/12/2026) : migrations jouées au démarrage, `POST /api/ventes` (2 × ART001 + 1 × ART004) → statut `Normalisee`, uid `SIM-1`, code MECeF `SIM-CODE-MECEF`, total HT 10200 / attendu 11820, `tentatives=1` en base ; stocks passés de 100→98 et 120→119. Réessai sur une vente déjà normalisée : aucun nouvel envoi (même uid, `tentatives` inchangé). Le test n° 11 rejoue en outre le scénario « panne à la confirmation puis réessai » directement contre PostgreSQL via `#[sqlx::test]` (migrations automatiques, base de test créée par sqlx).

## Limite anti-doublon après timeout (à confirmer dans la fiche technique)

Après un timeout du `POST /api/invoice`, la demande précédente **ne peut pas être recherchée par `reference`** avec la documentation disponible : `GET /api/invoice` n'accepte aucun paramètre documenté et `pendingRequestsList` ne contient que `date` et `uid` par demande. Si la réponse du POST est perdue alors que le serveur a traité la demande, l'uid est inconnu et le réessai émettra un nouveau POST avec la même `reference` : un doublon est alors possible tant que la déduplication serveur sur `reference` n'est pas confirmée (fiche technique absente à ce jour). Cette limite ne concerne pas le cas où l'uid est déjà stocké (panne à la confirmation) : le réessai vérifie alors la facture par `GET /api/invoice/{uid}` et confirme sans nouveau POST (tests n° 3, 8 et 11).
