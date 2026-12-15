# Partie 3 — Analyse d'intégration e-MECeF dans Ishowo

> **Règle appliquée :** aucune information sur Ishowo n'a été fournie (ni captures, ni description, ni accès). La colonne « Constaté dans Ishowo » est donc vide pour toutes les lignes : rien n'est affirmé sur Ishowo. Chaque ligne distingue **[DOC]** (constaté dans la documentation e-MECeF) et **[PROPOSITION / À VÉRIFIER]** (ce qu'il faudrait faire ou vérifier dans Ishowo).
>
> Légende des types de facture : l'enum Swagger vaut `FV | FA | EV | EA`, sans description. Tant que `GET /api/info/invoiceTypes` ou la fiche technique n'a pas livré les descriptions, aucune ligne ne peut affirmer qu'un type précis correspond à l'avoir ou à l'annulation.
>
> **Mise à jour du 2026-12-15 — fiche technique absente :** la fiche PDF annoncée dans `docs/fiche-technique.pdf` est introuvable sur le disque (dépôt, Bureau, Documents, Téléchargements vérifiés). Conformément à la consigne, **tout ce qui n'est pas vérifié dans la fiche est passé en « à confirmer »** : la colonne « Appel e-MECeF » vaut donc désormais « à confirmer » pour toutes les lignes. Les séquences citées (POST → vérification → PUT confirm) et les effets décrits ne sont que des **indications provisoires issues du Swagger**, à re-vérifier dans la fiche dès qu'elle sera disponible. Aucun accès au bac à sable de la DGI n'est disponible pour le moment.

| Opération | Appel e-MECeF : oui, non ou à confirmer | Moment de l'appel | Effets sur facture, stock et caisse |
|---|---|---|---|
| Vente comptant | à confirmer | À confirmer (séquence Swagger provisoire : après `POST /api/invoice`, au moment du `PUT /api/invoice/{uid}/confirm`) | Facture : création de la demande, puis normalisation (code MECeF, NIM, QR code, compteurs) à imprimer/stocker. Stock : sortie des articles à la validation de la vente (local). Caisse : encaissement espèces/mobile money (local, `payment[]`). |
| Vente à crédit | à confirmer | À confirmer (même séquence provisoire que la vente comptant, au moment de la facturation) | Facture : idem, avec `payment.name = CREDIT` (type documenté dans le Swagger). Stock : sortie à la vente (local). Caisse : pas d'encaissement immédiat ; créance client (local). Reste à vérifier : échéancier éventuel, et si e-MECeF attend un paiement séparé ensuite. |
| Devis | à confirmer | À confirmer | Facture : aucune demande e-MECeF (aucun endpoint « devis » ; aucun type de facture pour un devis dans l'enum). Stock/caisse : aucun effet (document commercial uniquement). |
| Conversion d'un devis en vente | à confirmer | À confirmer (au moment de la conversion en vente, pas avant — si confirmé) | Facture : la vente issue de la conversion suit le parcours « vente » ci-dessus. Stock/caisse : effets au moment de la vente convertie, pas au devis. |
| Retour de marchandise | à confirmer | À confirmer | Facture : le Swagger n'offre pas d'opération « retour » explicite ; un retour se traduirait vraisemblablement par un avoir (type à confirmer) ou une annulation — non documenté. Stock : rentrée des articles (local, proposition). Caisse : remboursement éventuel (local). |
| Avoir | à confirmer | À confirmer | Facture : aucun endpoint « avoir » nommé dans le Swagger. Hypothèse à vérifier : émission d'une facture d'avoir avec l'un des types `FV/FA/EV/EA` (descriptions inconnues). Stock : rentrée des articles concernés (local). Caisse : diminution de créance ou remboursement (local). |
| Annulation avant normalisation | à confirmer | Avant la confirmation, si l'API l'accepte | Facture : `PUT /api/invoice/{uid}/cancel` existe, mais sa recevabilité avant confirmation n'est pas documentée (machine à états absente du Swagger). Stock/caisse : restauration locale à définir (proposition de l'intégrateur). |
| Annulation après normalisation | à confirmer | Après la confirmation | Facture : le même endpoint `cancel` renvoie des éléments de sécurité ; son effet sur une facture déjà normalisée (annulée ? avoir obligatoire ?) est **à confirmer** — c'est le point le plus risqué. Stock/caisse : rentrée/remboursement locaux si l'annulation est acceptée. |
| Achat fournisseur | à confirmer | À confirmer | Facture : l'API SFE émet les factures du contribuable ; aucun endpoint d'enregistrement d'achat fournisseur. (À confirmer uniquement si l'un des types `EV/EA` désignait une facture d'achat — description inconnue.) Stock : entrée des articles (local). Caisse : décaissement fournisseur (local). |
| Mouvement de stock sans vente : inventaire, transfert, ajustement | à confirmer | À confirmer | Aucun endpoint stock dans le Swagger. Facture/caisse : aucun effet. Stock : mouvements internes uniquement côté logiciel (proposition). |

## Constaté dans Ishowo vs proposition (par ligne)

- **Constaté dans Ishowo : rien.** Aucun écran, aucune description de fonction et aucun accès à Ishowo n'ont été fournis pour ce travail. Tout ce qui suit est donc [DOC Swagger provisoire, en l'absence de fiche technique] ou [PROPOSITION], et chaque « oui/non » est ramené à « à confirmer ».
- Vente comptant/crédit : [DOC] séquence POST → vérification (uid, total, errorCode) → PUT confirm → éléments de sécurité ; paiement `CREDIT` existe dans l'enum. [PROPOSITION] brancher l'événement « valider la facture » d'Ishowo sur cette séquence, stocker uid/code MECeF/NIM/QR/compteurs sur la facture, imprimer le QR code et le code MECeF. [À VÉRIFIER] si Ishowo distingue déjà paiement comptant/crédit et où il stocke un éventuel numéro de facture fournisseur/client.
- Devis et conversion : [DOC] aucun support devis côté e-MECeF. [PROPOSITION] ne normaliser qu'à la conversion. [À VÉRIFIER] si Ishowo a un module devis et un bouton « convertir en vente », et si la conversion y crée une nouvelle vente ou transforme le devis.
- Retour/avoir/annulations : [DOC] seuls `POST /api/invoice` (avec type) et `PUT …/cancel` existent ; pas d'opération « avoir » nommée. [PROPOSITION] traiter retour/avoir comme un nouveau document lié à la facture d'origine, en attente de confirmation du type approprié. [À VÉRIFIER] les écrans Ishowo « retour », « avoir », « annuler une facture » : existent-ils, que font-ils sur stock et caisse ?
- Achat fournisseur : [DOC] rien côté e-MECeF. [À VÉRIFIER] si Ishowo gère les achats (factures fournisseurs, entrées de stock) — l'intégration n'y change a priori rien.
- Mouvements de stock : [DOC] rien côté e-MECeF. [À VÉRIFIER] inventaire/transfert/ajustement n'ont a priori aucun impact e-MECeF, sauf s'ils génèrent des documents de vente/avoir dans Ishowo.

## Écrans/questions à fournir sur Ishowo (bloquant pour affirmer quoi que ce soit)

1. Écran de vente : champs (client, IFU, paiement, articles, taxes), bouton de validation/facturation, impression de facture actuelle (y a-t-il déjà un QR code ou un code ?).
2. Écran devis et action « convertir en vente » (si le module existe).
3. Écrans retour de marchandise, avoir, annulation de facture : conditions d'accès, effets affichés sur stock et caisse.
4. Écran vente à crédit : échéances, suivi des encaissements, relances.
5. Écran achat fournisseur et documents fournisseurs.
6. Écrans mouvements de stock (inventaire, transfert, ajustement).
7. Paramètres : IFU du commerçant, taxes configurées, imprimantes, mode hors ligne éventuel, utilisateurs/rôles caisse.

## Risques et points ouverts

- **Avoirs et annulation après normalisation** : non documentés (types `FV/FA/EV/EA` sans description, recevabilité de `cancel` inconnue). Ne pas implémenter sans la fiche technique ou un essai bac à sable concluant.
- **Double facturation** : le Swagger n'offre ni clé d'idempotence ni recherche par référence ; un timeout après traitement serveur peut laisser un uid inconnu. Mitigation prototype : référence unique stockée avant envoi + vérification par uid aux réessais ; déduplication serveur **à confirmer**.
- **Mode hors ligne** : aucun mécanisme hors ligne documenté dans le Swagger (files d'attente `pendingRequestsList` seulement côté serveur). Comportement à définir avec la DGI.
- **Erreurs métier en HTTP 200** : tout rejet se lit dans `errorCode/errorDesc` ; ne jamais se fier au seul code HTTP. Codes exacts inconnus.
- **Taxes/AIB** : signification des groupes A–F et des montants `ta…taf`, `hab/had`, `vab/vad`, `aib`, `ts` non documentée ; les taux doivent venir de `GET /api/info/taxGroups` une fois son format confirmé.
- **Token** : obtention/renouvellement du JWT SFE non documentés (l'API integrator décrit un parcours par NIM distinct).
