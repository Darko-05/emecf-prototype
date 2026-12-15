-- Catalogue fictif de demonstration. Prix HT en FCFA entiers.
-- A CONFIRMER : signification des groupes A-F (enum documente, taux non documentes dans le Swagger).
INSERT INTO articles (code, nom, prix_ht, groupe_taxe, stock) VALUES
    ('ART001', 'Riz parfume 5 kg',        4500, 'A', 100),
    ('ART002', 'Huile de tournesol 1 L',  1800, 'A',  80),
    ('ART003', 'Lait en poudre 400 g',    3200, 'A',  60),
    ('ART004', 'Pates alimentaires 500 g',1200, 'B', 120),
    ('ART005', 'Sucre en poudre 1 kg',    1100, 'A',  90),
    ('ART006', 'Cafe moulu 250 g',        2500, 'B',  40),
    ('ART007', 'The vert 100 g',          1500, 'B',  50),
    ('ART008', 'Savon de menage 200 g',    800, 'A', 200),
    ('ART009', 'Detergent poudre 500 g',  2000, 'A',  70),
    ('ART010', 'Eau minerale 1,5 L',       600, 'B', 300);
