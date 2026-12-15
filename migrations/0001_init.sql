CREATE TABLE articles (
    id          BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    code        TEXT NOT NULL UNIQUE,
    nom         TEXT NOT NULL,
    prix_ht     BIGINT NOT NULL CHECK (prix_ht >= 0),
    groupe_taxe TEXT NOT NULL CHECK (groupe_taxe IN ('A', 'B', 'C', 'D', 'E', 'F')),
    stock       INTEGER NOT NULL CHECK (stock >= 0)
);

CREATE TABLE ventes (
    id              UUID PRIMARY KEY,
    -- Cle d'idempotence/reference unique, stockee AVANT le premier envoi a e-MECeF.
    -- A CONFIRMER (fiche absente) : le serveur e-MECeF dedupe-t-il sur "reference" ?
    reference       TEXT NOT NULL UNIQUE,
    statut          TEXT NOT NULL CHECK (statut IN ('EnAttente', 'EnCours', 'Normalisee', 'Rejetee', 'ARetenter')),
    client_nom      TEXT NOT NULL,
    client_ifu      TEXT,
    type_facture    TEXT NOT NULL DEFAULT 'FV',
    type_paiement   TEXT NOT NULL DEFAULT 'ESPECES',
    total_ht        BIGINT NOT NULL CHECK (total_ht >= 0),
    total_attendu   BIGINT NOT NULL CHECK (total_attendu >= 0),
    uid_emecf       TEXT UNIQUE,
    code_m_e_cef    TEXT,
    nim             TEXT,
    qr_code         TEXT,
    counters        TEXT,
    date_emecf      TEXT,
    error_code      TEXT,
    error_desc      TEXT,
    message         TEXT,
    tentatives      INTEGER NOT NULL DEFAULT 0,
    cree_le         TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE vente_lignes (
    id           BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    vente_id     UUID NOT NULL REFERENCES ventes (id) ON DELETE CASCADE,
    article_id   BIGINT NOT NULL,
    code         TEXT NOT NULL,
    nom          TEXT NOT NULL,
    prix_ht      BIGINT NOT NULL,
    quantite     INTEGER NOT NULL CHECK (quantite > 0),
    groupe_taxe  TEXT NOT NULL,
    total_ligne  BIGINT NOT NULL
);
CREATE INDEX idx_vente_lignes_vente ON vente_lignes (vente_id);
