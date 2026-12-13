//! Configuración del backend leída desde variables de entorno.
//!
//! #PASO-01-ARRANQUE
//! Si `DATABASE_URL` no está definida, usa SQLite local automáticamente para facilitar el desarrollo.

use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    /// Cadena de conexión: `sqlite://...` o `postgres://...`
    pub database_url: String,
    /// IP donde escucha el servidor HTTP (ej. `127.0.0.1` o `0.0.0.0`)
    pub host: String,
    /// Puerto HTTP (por defecto `8080`)
    pub port: u16,
    /// Secreto compartido con la pasarela de pago para firmar y verificar webhooks HMAC-SHA256
    pub webhook_secret: String,
    /// Tasa de IVA en puntos base (1600 bps = 16.00%, 2100 bps = 21.00%)
    pub tax_rate_bps: i32,
    /// Moneda por defecto (`USD`, `EUR`, etc.)
    pub currency: String,
}

impl Config {
    /// Lee las variables de entorno y aplica valores por defecto seguros para desarrollo local.
    pub fn from_env() -> Result<Self, String> {
        let database_url = env::var("DATABASE_URL")
            .unwrap_or_else(|_| "sqlite://tienda_facturas.db?mode=rwc".to_string());
        let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
        let port = env::var("PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse::<u16>()
            .map_err(|e| format!("PORT invalido: {e}"))?;
        let webhook_secret = env::var("WEBHOOK_SECRET")
            .unwrap_or_else(|_| "whsec_desarrollo_local_cambia_esto_en_produccion".to_string());
        let tax_rate_bps = env::var("TAX_RATE_BPS")
            .unwrap_or_else(|_| "1600".to_string())
            .parse::<i32>()
            .map_err(|e| format!("TAX_RATE_BPS invalido: {e}"))?;
        let currency = env::var("CURRENCY").unwrap_or_else(|_| "USD".to_string());

        Ok(Self {
            database_url,
            host,
            port,
            webhook_secret,
            tax_rate_bps,
            currency,
        })
    }
}
