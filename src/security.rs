//! Firma y verificación criptográfica HMAC-SHA256 de webhooks.
//!
//! #PASO-09-FIRMA-HMAC
//! #CONCEPTO-TIEMPO-CONSTANTE-HMAC
//! Cuando una pasarela real (Stripe, MercadoPago, etc.) envía un webhook a nuestro servidor,
//! firma los bytes crudos del cuerpo JSON usando un secreto compartido (`WEBHOOK_SECRET`).
//! Usamos `mac.verify_slice(...)` que compara en tiempo constante para evitar ataques de temporización.

use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

/// Genera el header `sha256=<hex>` para un payload JSON dado.
pub fn sign_payload(secret: &str, payload: &[u8]) -> String {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts keys of any size");
    mac.update(payload);
    let result = mac.finalize().into_bytes();
    format!("sha256={}", hex::encode(result))
}

/// Verifica que el header `X-Gateway-Signature` corresponda al payload recibido.
pub fn verify_signature(secret: &str, payload: &[u8], signature_header: &str) -> bool {
    let Some(hex_sig) = signature_header.strip_prefix("sha256=") else {
        tracing::warn!("[#PASO-09-FIRMA-HMAC] Header sin prefijo 'sha256='");
        return false;
    };

    let Ok(sig_bytes) = hex::decode(hex_sig) else {
        tracing::warn!("[#PASO-09-FIRMA-HMAC] Firma hexadecimal mal formada");
        return false;
    };

    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(payload);
    let ok = mac.verify_slice(&sig_bytes).is_ok();
    if !ok {
        tracing::warn!("[#PASO-09-FIRMA-HMAC] Firma HMAC no coincide con el payload");
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_and_verifies_webhook_payload() {
        let secret = "whsec_test_secret";
        let payload = br#"{"event_id":"evt_1","event_type":"payment.succeeded"}"#;
        let signature = sign_payload(secret, payload);

        assert!(signature.starts_with("sha256="));
        assert!(verify_signature(secret, payload, &signature));
        assert!(!verify_signature(secret, b"tampered", &signature));
        assert!(!verify_signature("wrong_secret", payload, &signature));
        assert!(!verify_signature(secret, payload, "invalid_format"));
    }
}
