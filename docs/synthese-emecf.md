# Synthèse de la documentation e-MECeF (lue avant tout code)

Sources lues le 15/12/2026 :
- Swagger e-MCF API V1 : https://developper.impots.bj/sygmef-emcf/swagger/v1/swagger.json
- Swagger e-MCF INTEGRATOR API V1 : https://developper.impots.bj/sygmef-emcf/swagger/integrator_v1/swagger.json
- Portail de test : https://developper.impots.bj/sygmef-test (page de connexion ; pour un contribuable, « utilisez votre IFU comme nom d'utilisateur » ; page publique de vérification de facture : /sygmef-test/Verification)

**Non disponible :** la fiche technique PDF annoncée dans `docs/fiche-technique.pdf` est **introuvable sur le disque** (vérifié le 2026-12-15 dans le dépôt `docs/`, le Bureau, les Documents, les Téléchargements et le dossier temporaire : aucun fichier correspondant). Elle n'a donc pas pu être lue ni exploitée. En conséquence, **tous les points ci-dessous marqués « à confirmer » le restent** : champs obligatoires de la requête, valeurs et descriptions du champ `type` (`FV/FA/EV/EA`), règles `aib`, signification des groupes de taxation et des champs de taxes (`ta…taf`, `hab/had`, `vab/vad`, `aib`, `ts`), sémantique du champ `total` (TTC ou HT), codes d'erreur et codes HTTP, conditions de recevabilité et effets de l'annulation, obtention du JWT, et déduplication serveur sur `reference`. Aucun accès au bac à sable de la DGI n'est disponible pour le moment : aucun appel réel n'a été fait ni testé, le prototype reste en simulation par défaut.

## URL de base
- `https://developper.impots.bj/sygmef-emcf` (champ `servers[0].url` des deux Swagger, relatif au même hôte). À confirmer : l'URL exacte du bac à sable pour la facturation et si elle diffère de celle de production.

## Authentification
- Les deux API déclarent un schéma Bearer global : en-tête `Authorization: Bearer <JWT>` (apiKey, in: header).
- Comment obtenir le JWT initial (SFE) : **à confirmer**. L'API « integrator » documente un parcours séparé : `requestToken` (par NIM) → `confirmToken` (par code) → `getToken` (retourne `token` + `expiration`). Il n'est pas écrit dans le Swagger si ce token est celui attendu par l'API de facturation.
- `GET /api/info/status` et `GET /api/invoice` renvoient `tokenValid` (date) ; l'API integrator expose `isTokenValid`, `tokenValidUntil`, `isTokenActive`.

## Deux API distinctes (à ne pas confondre)
- **e-MCF API V1** (`/api/info/*`, `/api/invoice`) : facturation d'un contribuable déjà enregistré (SFE/MECeF). C'est celle utilisée par le prototype.
- **e-MCF INTEGRATOR API V1** (`/api/integrator/*`) : enrôlement d'un nouvel intégrateur/point de vente (verifyTaxpayer par IFU, submitDemand, verifyDemand — statuts `PENDING_CODE/PENDING/REJECTED/APPROVED`, confirmDemand, puis requestToken/confirmToken/getToken par NIM). Hors périmètre de la vente du prototype.

## Endpoints de facturation (e-MCF API V1)
| Opération | Endpoint | Réponse (200) |
|---|---|---|
| Statut/info SFE | `GET /api/info/status` | `InfoResponseDto` (status bool, version, ifu, nim, tokenValid, serverDateTime, emcfList[]) |
| Groupes de taxation | `GET /api/info/taxGroups` | `TaxGroupsDto` (a, b, c, d, e, f, aibA, aibB — entiers, unité non documentée) |
| Types de facture | `GET /api/info/invoiceTypes` | `InvoiceTypeDto[]` (type, description) |
| Types de paiement | `GET /api/info/paymentTypes` | `PaymentTypeDto[]` (type, description) |
| Statut + demandes en attente | `GET /api/invoice` | `StatusResponseDto` (pendingRequestsCount/List, demandes AIB en attente…) |
| **Demande de facture** | `POST /api/invoice` | `InvoiceResponseDto` (uid, taxes ta…taf, hab, had, vab, vad, aib, ts, total, errorCode, errorDesc) |
| Détail d'une facture | `GET /api/invoice/{uid}` | `InvoiceDetailsDto` (mêmes champs que la requête + errorCode/errorDesc + paymentUrl) |
| **Confirmation** | `PUT /api/invoice/{uid}/confirm` | `SecurityElementsDto` |
| **Annulation** | `PUT /api/invoice/{uid}/cancel` | `SecurityElementsDto` |

## Requête de facture (`InvoiceRequestDataDto`)
- `ifu` (vendeur), `aib` (groupe AIB `A`|`B`, règles **à confirmer**), `type` (`FV`|`FA`|`EV`|`EA` — descriptions **à confirmer**, absentes du Swagger), `reference` (string).
- `items[]` (`ItemDto`) : `code`, `name`, `price` (int64), `quantity` (**double**), `taxGroup` (`A`…`F`), `taxSpecific` (int64 nullable), `originalPrice` (double nullable), `priceModification`.
- `client` : `ifu`, `name`, `contact`, `address`. `operator` : `id`, `name`.
- `payment[]` : `name` (`ESPECES`, `VIREMENT`, `CARTEBANCAIRE`, `MOBILEMONEY`, `CHEQUES`, `CREDIT`, `AUTRE`), `amount` (int64).
- **Aucun champ n'est déclaré obligatoire dans le Swagger** (aucune liste `required`, propriétés nullable). Les champs réellement obligatoires, leurs formats (IFU, code article…) et les règles métier (AIB, taxes spécifiques, modification de prix) sont **à confirmer** (fiche technique / essais partie 1).

## Réponses et code de normalisation
- `POST /api/invoice` répond en **HTTP 200 même en cas d'erreur métier** : `errorCode`/`errorDesc` renseignés signalent le rejet ; `uid` + `total` sont à vérifier avant de confirmer. Tous les montants sont des `int64` (FCFA entiers) : `ta..td`, `taa..taf`, `hab`, `had`, `vab`, `vad`, `aib`, `ts`, `total`. **À confirmer** (fiche absente) : le champ `total` est-il le total TTC (hypothèse du prototype, comparé au total attendu local) ou le total HT, taxes détaillées dans les autres champs ?
- La confirmation (`PUT …/confirm`) renvoie les **éléments de sécurité** (`SecurityElementsDto`) : `codeMECeFDGI`, `qrCode`, `counters`, `nim`, `dateTime` (+ errorCode/errorDesc). C'est là que se trouve le code de normalisation — **pas** dans la réponse du POST.
- L'annulation (`PUT …/cancel`) renvoie le même type `SecurityElementsDto`. Conditions de recevabilité (avant/après confirmation) et effets juridiques : **à confirmer**.

## Statuts possibles
- API de facturation : aucun enum de statut de facture. L'état se déduit de : présence/absence de `uid`, `errorCode`/`errorDesc` (POST, GET détail, confirmation, annulation), liste `pendingRequestsList` (GET /api/invoice), et `paymentUrl` (détail, lié aux demandes AIB en attente).
- API integrator (enrôlement uniquement) : `VerifyTaxpayerStatusEnum` (NA, ERROR, NOT_VALID, NOT_REGISTERED, REGISTERED), `SubmitDemandStatusEnum`, `VerifyDemandStatusEnum` (PENDING_CODE, PENDING, REJECTED, APPROVED), `RequestTokenStatusEnum` (NIM_NOT_VALID, TOKEN_FOUND, SUCCESS), `GetTokenStatusEnum` (PENDING_CODE, SUCCESS).

## Codes d'erreur
- Le Swagger ne documente que les champs `errorCode`/`errorDesc` (chaînes libres) et **aucun code HTTP autre que 200**. La liste des codes, leur signification et les codes HTTP réels (401, 400, 5xx…) sont **à confirmer**.

## Idempotence / anti-doublon (point critique)
- Le Swagger ne documente **aucune clé d'idempotence** ni de recherche par `reference` (pas de GET par référence). `GET /api/invoice` (statut) n'accepte **aucun paramètre** et sa réponse `pendingRequestsList` ne contient par demande que `date` et `uid` : **il ne permet donc pas de retrouver une demande par sa `reference` après un timeout**. `GET /api/invoice/{uid}` permet de vérifier l'état d'une demande **si l'on a déjà stocké son uid**.
- Si le POST réussit côté serveur mais que la réponse est perdue (timeout), l'uid est inconnu et aucun endpoint documenté ne permet de retrouver la facture par `reference`. Le prototype stocke donc sa référence unique avant le premier envoi et la met dans `reference` ; la déduplication serveur sur ce champ est **à confirmer** auprès de la DGI/des essais.
