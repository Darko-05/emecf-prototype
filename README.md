# Prototype de vente avec normalisation e-MECeF (bac à sable / simulation)

Petit module de vente **indépendant** qui, à la validation d'une vente, envoie une demande de facture à l'API e-MECeF (SYGMEF/DGI Bénin), vérifie la réponse, confirme la facture et enregistre le code de normalisation (code MECeF, NIM, QR code, compteurs, date).

> **État de ce dépôt : aucun appel réel à la DGI n'a été fait.** Le code réel (`EmecefHttpClient`) est écrit strictement d'après le Swagger lu (voir `docs/synthese-emecf.md`) ; la **simulation est le mode par défaut** (`EMECEF_MODE=simulation`), avec un bandeau « MODE SIMULATION » dans l'interface et des valeurs fictives préfixées `SIM-`. Une réponse simulée n'est jamais présentée comme venant de la DGI. La fiche technique PDF n'est pas incluse dans ce dépôt : les points qui en dépendent sont signalés « à confirmer ».

## Objectif

Démontrer, sur un catalogue fictif : catalogue → panier → vente locale → demande de facture e-MECeF → vérification des montants → confirmation → affichage du résultat, avec gestion du rejet, de l'indisponibilité et de l'anti-doublon aux réessais.

## Choix de Rust

J'ai choisi Rust notamment parce que c'est une technologie en pleine tendance aujourd'hui, vers laquelle de gros projets migrent, pour sa performance et sa rapidité d'exécution, et pour sa sécurité mémoire, garantie par le compilateur. Pour m'adapter, je commence à m'habituer à son environnement (Cargo, tokio, axum, sqlx).

## Prérequis

- Rust stable (édition 2021) : `rustc --version` (développé avec rustc 1.100).
- Docker + Docker Compose (pour PostgreSQL).
- `sqlx-cli` : **optionnel** — les migrations sont jouées automatiquement au démarrage (`sqlx::migrate!`). Si vous voulez les jouer manuellement : `cargo install sqlx-cli --no-default-features --features native-tls,postgres` puis `sqlx migrate run`.
- `psql` : optionnel — sinon utilisez `docker exec … psql` (voir plus bas).

## Installation et lancement

```bash
docker compose up -d
cp .env.example .env        # puis ajuster si besoin (valeurs par défaut : simulation)
cargo run
```

Puis ouvrir http://127.0.0.1:8080 : ajouter des articles au panier, modifier les quantités, valider.

Vérifier les données (psql dans le conteneur) :

```bash
docker exec emecf-prototype-postgres-1 psql -U emecf -d emecf -c "SELECT reference, statut, uid_emecf, code_m_e_cef, total_ht, total_attendu, tentatives FROM ventes ORDER BY cree_le;"
docker exec emecf-prototype-postgres-1 psql -U emecf -d emecf -c "SELECT code, stock FROM articles ORDER BY id;"
```

Arrêt : `docker compose down` (ajouter `-v` pour effacer les données de test).

## Configuration (`.env`, jamais commité)

Voir `.env.example` : `DATABASE_URL`, `BIND_ADDR`, `EMECEF_MODE` (`simulation`|`sandbox`), `EMECEF_SCENARIO_SIMULE` (`succes`|`rejet`|`indisponibilite`|`indisponibilite_confirmation`), `EMECEF_BASE_URL`, `EMECEF_TOKEN` (vide en simulation ; lu via `secrecy::SecretString`, jamais journalisé), `EMECEF_IFU_VENDEUR`, `EMECEF_TIMEOUT_SECS`.

### Passer du mode simulation au bac à sable

1. Obtenir un accès au bac à sable auprès de la DGI (IFU de test + jeton).
2. Dans `.env` : `EMECEF_MODE=sandbox`, `EMECEF_TOKEN=<jeton>`, `EMECEF_IFU_VENDEUR=<IFU de test fictif fourni par la DGI>`.
3. Redémarrer (`cargo run`). Si le jeton est vide en mode sandbox, l'application refuse de démarrer avec un message explicite.
4. Points **à confirmer** avant tout essai réel : URL de base exacte du bac à sable, obtention du JWT (le parcours par NIM de l'API « integrator » est-il applicable ?), champs obligatoires réels, descriptions des types `FV/FA/EV/EA`, taux de `GET /api/info/taxGroups`, codes d'erreur. Voir `docs/synthese-emecf.md`.

## Scénarios à rejouer

- **Rejet** : `EMECEF_SCENARIO_SIMULE=rejet` → toute vente passe en statut `Rejetee` avec `errorCode=SIM-REJET`.
- **Indisponibilité** : `EMECEF_SCENARIO_SIMULE=indisponibilite` → statut `ARetenter`, aucun uid.
- **Panne à la confirmation puis réessai sans doublon** : `EMECEF_SCENARIO_SIMULE=indisponibilite_confirmation` → 1re validation : `ARetenter` avec uid déjà stocké ; bouton « Réessayer » → `Normalisee`, sans deuxième envoi de facture (le service vérifie d'abord la facture par `GET /api/invoice/{uid}`).

Démonstration réalisée (capture d'écran annotée + sorties réelles des trois scénarios, en simulation) : `docs/captures/captures-annotees.md`, script de présentation chronométré dans `docs/demo.md`.

## Tests

Prérequis pour le test PostgreSQL (`#[sqlx::test]`) : démarrer la base et fournir `DATABASE_URL` (variable d'environnement ou fichier `.env` copié depuis `.env.example`) :

```bash
docker compose up -d
cp .env.example .env
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

- `tests/facturation.rs` (10 tests, sans base) : succès simulé, rejet simulé, indisponibilité + réessai sans doublon, panier vide, construction de la requête, cas exact « total reçu 10200 ≠ attendu 11820 » en wiremock (aucune confirmation), et — contre `wiremock` — succès complet du client réel, montants incohérents, panne de confirmation puis réessai avec **un seul** `POST /api/invoice`.
- `tests/postgres.rs` (1 test `#[sqlx::test]`, PostgreSQL réel) : après une panne à la confirmation, le réessai passe la vente en `Normalisee` sans deuxième envoi ni deuxième ligne en base.

Résultats détaillés : `docs/resultats-tests.md`.

## Architecture

- `src/routes/` : handlers axum + page HTML/JS (`frontend/index.html`).
- `src/services/facturation.rs` : logique vente + normalisation (construction de la requête, vérifications, confirmation, réessai).
- `src/repository.rs` : trait `VenteRepository` + implémentation PostgreSQL (sqlx, transaction `SELECT … FOR UPDATE` courte pour revendiquer un essai — jamais pendant l'appel HTTP ; contrainte d'unicité sur `reference` et `uid_emecf`).
- `src/emecef/` : trait async `EmecefClient`, `EmecefHttpClient` (réel, reqwest/rustls) et `EmecefClientSimule` (fictif, clairement étiqueté), injectés dans l'état axum.
- `src/config.rs`, `src/domain.rs` (statuts `EnAttente/EnCours/Normalisee/Rejetee/ARetenter`), `src/error.rs`.
- `migrations/` : schéma + catalogue fictif (10 articles). Montants en FCFA entiers (`i64`) ; seule la quantité suit le `double` du Swagger.

## Limites connues (à confirmer avec la fiche technique)

- Signification des types `FV/FA/EV/EA`, des groupes de taxation A–F et AIB : non documentée dans le Swagger. Le prototype n'émet que `FV`, sans AIB, et utilise des **taux de démonstration** (A = 18 %, autres = 0 %) uniquement pour calculer/vérifier le total attendu — à remplacer par `GET /api/info/taxGroups`.
- **Limite anti-doublon (importante)** : après un timeout du `POST /api/invoice`, il est **impossible de retrouver la demande précédente par `reference` avec la documentation disponible** : `GET /api/invoice` n'accepte aucun paramètre documenté et sa réponse (`pendingRequestsList`) ne contient que `date` et `uid` par demande — pas la `reference`. Le prototype ne peut donc, dans ce cas précis (réponse perdue, uid inconnu), que renvoyer un nouveau POST avec la même `reference` stockée : s'il n'y a pas de déduplication serveur sur ce champ (non documentée, **à confirmer** dans la fiche technique), un doublon est possible. En revanche, dès que l'uid est stocké (cas de la panne à la confirmation), le réessai ne re-POSTe jamais : il vérifie la facture par `GET /api/invoice/{uid}` puis confirme.
- Annulation (`PUT …/cancel`), avoirs, retours : voir l'analyse Ishowo (`docs/ishowo.md`), non implémentés ici.
