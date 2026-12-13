//! Estado global compartido entre todos los handlers de Axum.
//!
//! #PASO-03-ESTADO-Y-RUTAS
//! #CONCEPTO-TRAIT-REPOSITORIO
//! Axum exige que `AppState` implemente `Clone` porque clona el estado por cada request.
//! Al envolver el repositorio en `Arc<dyn StoreRepository>`, clonar solo incrementa un contador
//! atómico de referencias, sin copiar conexiones ni datos.

use std::sync::Arc;

use crate::repository::StoreRepository;

#[derive(Clone)]
pub struct AppState {
    pub repo: Arc<dyn StoreRepository>,
    pub webhook_secret: String,
    pub tax_rate_bps: i32,
    pub default_currency: String,
}

impl AppState {
    pub fn new(
        repo: Arc<dyn StoreRepository>,
        webhook_secret: String,
        tax_rate_bps: i32,
        default_currency: String,
    ) -> Self {
        Self {
            repo,
            webhook_secret,
            tax_rate_bps,
            default_currency,
        }
    }
}
