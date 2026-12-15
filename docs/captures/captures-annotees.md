# Démonstration et captures annotées — prototype e-MECeF

Réalisées le 15/12/2026 sur l'environnement local du prototype (Rust/axum + PostgreSQL Docker), en **mode simulation** : aucun appel réel à la DGI. Toutes les valeurs `SIM-…` sont fictives. La démonstration est rejouable avec les étapes du `README.md` et le script `docs/demo.md` du dépôt ; les sorties brutes complètes sont dans les fichiers `sortie-*.json` joints à ce document.

## Capture 1 — Page de vente (catalogue, panier, bandeau simulation)

![Page du prototype annotée](capture-01-page-annotee.png)

1. **Bandeau « MODE SIMULATION »** : l'application tourne avec le client simulé (`EMECEF_MODE=simulation`) ; aucune réponse présentée ne vient de la DGI.
2. **Bouton « Valider la vente et normaliser »** : déclenche la création locale de la vente puis l'envoi de la demande de facture e-MECeF (POST), la vérification du total renvoyé (11820 attendu dans l'exemple ci-dessous) et la confirmation.
3. **Catalogue fictif** : 10 articles (prix HT en FCFA entiers, groupe de taxation A/B en démo, stock), bouton « Ajouter » par ligne ; le panier (à droite) affiche les quantités modifiables et les totaux.

## Capture 2 — Vente normalisée (scénario succès simulé)

Panier : 2 × ART001 (4500 HT, groupe A) + 1 × ART004 (1200 HT, groupe B). Extrait de la réponse (`sortie-vente-normalisee.json`) :

```json
{
  "reference": "VENTE-ecbc05e5-954b-421b-857a-fd67f56269fc",
  "statut": "Normalisee",
  "uid_emecf": "SIM-697788c1-fd5e-48f1-92fa-2e764b495ae2",
  "code_m_e_cef": "SIM-CODE-MECEF",
  "nim": "SIM-NIM",
  "qr_code": "SIM-QR-CODE",
  "counters": "SIM-COUNTERS",
  "total_ht": 10200,
  "total_attendu": 11820,
  "tentatives": 1
}
```

Points à montrer : `total_ht=10200` est le total **local** ; le total **renvoyé** par l'API simulée vaut 11820 (journal `total_recu=11820`, `total_ht_local=10200`) et correspond au total attendu, donc la facture est confirmée puis affichée avec code MECeF, NIM et QR code (fictifs, préfixe `SIM-`). Vérification en base (`psql`) : ligne `Normalisee`, même référence/uid, stocks ART001 100→98 et ART004 120→119.

## Capture 3 — Rejet simulé (scénario `rejet`)

```json
{
  "reference": "VENTE-e3db2218-83ac-4928-a70a-26e4f4f703e9",
  "statut": "Rejetee",
  "error_code": "SIM-REJET",
  "error_desc": "SIMULATION: rejet simule (donnees invalides)",
  "message_statut": "Facture rejetee. Verifiez les donnees et corrigez la vente.",
  "uid_emecf": null,
  "tentatives": 1
}
```

Aucun uid/code de normalisation ; le statut local et le message utilisateur sont explicites. (Fichier complet : `sortie-vente-rejetee.json`.)

## Capture 4 — Panne à la confirmation, puis réessai sans deuxième facture

Scénario `indisponibilite_confirmation`. Premier essai (`sortie-vente-a-reessayer.json`) :

```json
{
  "reference": "VENTE-c35b2d25-4784-4a28-8d0b-a51a8399b5da",
  "statut": "ARetenter",
  "uid_emecf": "SIM-bdc38d2a-9f90-4323-9900-aba40d43ccb7",
  "message": "SIMULATION: panne simulee a la confirmation",
  "tentatives": 1
}
```

Après clic sur « Réessayer la normalisation » (`sortie-apres-reessai.json`) : même référence, **même uid**, statut `Normalisee`, `tentatives=2`, code MECeF/NIM/QR code présents. Le journal montre « uid deja connu: verification cote API, pas de nouvel envoi » : aucun deuxième POST n'a créé de facture. Ce comportement est aussi prouvé par les tests automatisés (wiremock + `#[sqlx::test]`, voir `docs/resultats-tests.md` du dépôt : 11 tests verts).

## Fichiers de cette démonstration

- `capture-01-page.png` / `capture-01-page-annotee.png` : capture d'écran réelle de la page (Edge headless, 1400×950), version annotée ci-dessus.
- `sortie-vente-normalisee.json`, `sortie-vente-rejetee.json`, `sortie-vente-a-reessayer.json`, `sortie-apres-reessai.json` : réponses API réelles complètes des captures 2 à 4.
- `tableau-integration-ishowo.xlsx` (et `.csv`) : tableau d'intégration dans Ishowo.
