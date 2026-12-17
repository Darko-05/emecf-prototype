# Script de démonstration (2–3 minutes)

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

## Captures annotées

Les captures annotées (page de vente commentée et sorties réelles des scénarios succès, rejet et réessai sans doublon, en mode simulation) sont réunies dans `docs/captures/captures-annotees.md`.
