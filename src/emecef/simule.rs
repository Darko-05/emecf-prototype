use super::client::*;
use crate::config::{taux_demo_pourcent, ScenarioSimule};
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// CLIENT SIMULE — ne contacte JAMAIS la DGI.
/// Toutes les valeurs renvoyees sont fictives (prefixe SIM-) et l'interface
/// affiche un bandeau "MODE SIMULATION" tant que ce client est utilise.
pub struct EmecefClientSimule {
    scenario: ScenarioSimule,
    nb_envois: AtomicUsize,
    nb_confirmations: AtomicUsize,
    demandes: Mutex<HashMap<String, InvoiceRequestDataDto>>,
}

impl EmecefClientSimule {
    pub fn nouveau(scenario: ScenarioSimule) -> Self {
        Self {
            scenario,
            nb_envois: AtomicUsize::new(0),
            nb_confirmations: AtomicUsize::new(0),
            demandes: Mutex::new(HashMap::new()),
        }
    }
    pub fn nb_envois(&self) -> usize {
        self.nb_envois.load(Ordering::SeqCst)
    }
    pub fn nb_confirmations(&self) -> usize {
        self.nb_confirmations.load(Ordering::SeqCst)
    }

    fn calculer(req: &InvoiceRequestDataDto) -> InvoiceResponseDto {
        let mut resp = InvoiceResponseDto::default();
        for it in &req.items {
            let ht = (it.price as f64 * it.quantity).round() as i64;
            let taxe = ht * taux_demo_pourcent(it.tax_group.as_str()) / 100;
            resp.total += ht + taxe;
            match it.tax_group {
                GroupeTaxe::A => resp.ta += taxe,
                GroupeTaxe::B => resp.tb += taxe,
                GroupeTaxe::C => resp.tc += taxe,
                GroupeTaxe::D => resp.td += taxe,
                GroupeTaxe::E => resp.tae += taxe,
                GroupeTaxe::F => resp.taf += taxe,
            }
        }
        resp
    }
}

#[async_trait]
impl EmecefClient for EmecefClientSimule {
    fn mode_simulation(&self) -> bool {
        true
    }

    async fn envoyer_facture(
        &self,
        req: &InvoiceRequestDataDto,
    ) -> EmecefResult<InvoiceResponseDto> {
        self.nb_envois.fetch_add(1, Ordering::SeqCst);
        match self.scenario {
            ScenarioSimule::Indisponibilite => Err(EmecefError::Indisponible(
                "SIMULATION: timeout simule".into(),
            )),
            ScenarioSimule::Rejet => Ok(InvoiceResponseDto {
                error_code: Some("SIM-REJET".into()),
                error_desc: Some("SIMULATION: rejet simule (donnees invalides)".into()),
                ..Default::default()
            }),
            _ => {
                let mut resp = Self::calculer(req);
                // UUID (pas le compteur) : les uid doivent rester uniques meme
                // apres un redemarrage du processus (la base, elle, persiste).
                let uid = format!("SIM-{}", uuid::Uuid::new_v4());
                resp.uid = Some(uid.clone());
                self.demandes
                    .lock()
                    .expect("mutex")
                    .insert(uid, req.clone());
                Ok(resp)
            }
        }
    }

    async fn obtenir_facture(&self, uid: &str) -> EmecefResult<InvoiceDetailsDto> {
        match self.demandes.lock().expect("mutex").get(uid) {
            Some(req) => Ok(InvoiceDetailsDto {
                ifu: req.ifu.clone(),
                type_facture: Some(req.type_facture.clone()),
                items: Some(req.items.clone()),
                client: Some(req.client.clone()),
                operator: Some(req.operator.clone()),
                payment: Some(req.payment.clone()),
                reference: req.reference.clone(),
                error_code: None,
                error_desc: None,
                payment_url: None,
                aib: None,
            }),
            None => Err(EmecefError::RejetApi {
                statut: 404,
                corps: "SIMULATION: uid inconnu".into(),
            }),
        }
    }

    async fn confirmer(&self, _uid: &str) -> EmecefResult<SecurityElementsDto> {
        let n = self.nb_confirmations.fetch_add(1, Ordering::SeqCst) + 1;
        if self.scenario == ScenarioSimule::IndisponibiliteConfirmation && n == 1 {
            return Err(EmecefError::Indisponible(
                "SIMULATION: panne simulee a la confirmation".into(),
            ));
        }
        Ok(SecurityElementsDto {
            date_time: Some("2026-01-01T00:00:00 (SIMULE)".into()),
            qr_code: Some("SIM-QR-CODE".into()),
            code_m_e_cef_dgi: Some("SIM-CODE-MECEF".into()),
            counters: Some("SIM-COUNTERS".into()),
            nim: Some("SIM-NIM".into()),
            error_code: None,
            error_desc: None,
        })
    }

    async fn annuler(&self, _uid: &str) -> EmecefResult<SecurityElementsDto> {
        Ok(SecurityElementsDto {
            code_m_e_cef_dgi: Some("SIM-ANNULATION".into()),
            nim: Some("SIM-NIM".into()),
            ..Default::default()
        })
    }
}
