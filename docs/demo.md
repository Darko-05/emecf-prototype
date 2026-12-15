# Script de démonstration (2–3 minutes) et plan de captures

Prérequis : `docker compose up -d` puis `cargo run` (voir README). Navigateur sur http://127.0.0.1:8080.

## Déroulé

1. **(0:00) Lancement** — montrer le terminal : « MODE SIMULATION : aucun appel à la DGI, réponses fictives ». Ouvrir la page : le bandeau orange « MODE SIMULATION » est visible.
2. **(0:30) Vente simple** — ajouter 2 × « Riz parfumé 5 kg », valider. Montrer le résultat : statut `Normalisee`, référence `VENTE-…`, uid `SIM-…`, code MECeF `SIM-CODE-MECEF`, NIM, QR code (tous fictifs, préfixe SIM-).
3. **(1:00) Vérification en base** — dans un second terminal :
   `docker exec emecf-prototype-postgres-1 psql -U emecf -d emecf -c "SELECT reference, statut, uid_emecf, code_m_e_cef, tentatives FROM ventes;"`
   (adapter le nom du conteneur si besoin). Montrer la ligne créée, `tentatives = 1`.
4. **(1:30) Scénario rejet** — arrêter le serveur, passer `EMECEF_SCENARIO_SIMULE=rejet` dans `.env`, relancer, valider une vente : statut `Rejetee`, code `SIM-REJET`, message lisible. (Remettre ensuite `succes`.)
5. **(2:00) Scénario « à réessayer » sans doublon** — passer `EMECEF_SCENARIO_SIMULE=indisponibilite_confirmation`, relancer, valider une vente : statut `ARetenter`, uid déjà présent (panne simulée à la confirmation). Cliquer « Réessayer la normalisation » : statut `Normalisee`, et `tentatives` passe à 2 en base alors qu'un seul uid `SIM-…` existe — aucune deuxième facture créée (prouvé aussi par le test `wiremock_reessai_apres_panne_confirmation_sans_deuxieme_facture`).
6. **(2:45) Conclusion** — rappeler les points « à confirmer » (fiche technique, configuration du bac à sable, types `FV/FA/EV/EA`, idempotence serveur) : voir `docs/synthese-emecf.md`.

## Plan de captures annotées (à réaliser par l'étudiant)

1. Terminal au démarrage : ligne « MODE SIMULATION » + adresse d'écoute.
2. Page catalogue : bandeau simulation, liste des articles, stocks.
3. Panier rempli : quantités modifiées, total HT / total attendu, choix du paiement.
4. Résultat de vente normalisée : référence, uid, code MECeF, NIM, QR code, compteurs, date (en insistant sur le préfixe SIM-).
5. Requête SQL `psql` sur `ventes` montrant statut Normalisee et tentatives.
6. Vente rejetée (mode rejet) : statut Rejetee + errorCode/errorDesc.
7. Vente à réessayer : statut ARetenter avec uid, puis après réessai Normalisee (même uid, tentatives = 2).
8. Sortie de `cargo test` : 11 tests verts (voir `docs/resultats-tests.md`).
