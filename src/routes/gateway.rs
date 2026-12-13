//! Handlers de webhooks de la pasarela de pago y simulador HMAC.
//!
//! #PASO-09-FIRMA-HMAC
//! #PASO-10-WEBHOOK-E-IDEMPOTENCIA
//! Este archivo muestra los dos lados de una pasarela real:
//! 1. `receive_payment_webhook` (`POST /api/webhooks/payment`): el endpoint que recibe
//!    notificaciones externas, verifica la firma `X-Gateway-Signature` sobre los bytes crudos
//!    y procesa el evento de forma idempotente.
//! 2. `simulate_gateway_payment` (`POST /api/gateway/simulate`): un simulador integrado para
//!    que desde Vue puedas disparar `succeeded`, `failed` o `refunded` con firma HMAC real.

use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::HeaderMap,
};
use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{GatewayWebhookPayload, SimulatePaymentRequest, WebhookProcessResult},
    security::{sign_payload, verify_signature},
    state::AppState,
};

pub const SIGNATURE_HEADER: &str = "x-gateway-signature";

#[derive(Serialize)]
pub struct SimulatedGatewayResponse {
    pub sent_signature: String,
    pub webhook_payload: GatewayWebhookPayload,
    pub result: WebhookProcessResult,
}

/// #PASO-10-WEBHOOK-E-IDEMPOTENCIA: POST /api/webhooks/payment
/// Nota importante: recibimos `body: Bytes` (no `Json<...>`) porque el HMAC se calcula
/// sobre los bytes exactos que envió la pasarela antes de deserializar el JSON.
pub async fn receive_payment_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<WebhookProcessResult>, AppError> {
    tracing::info!(
        body_len = body.len(),
        "[#PASO-10-WEBHOOK-E-IDEMPOTENCIA] Webhook entrante recibido en /api/webhooks/payment"
    );

    let signature = headers
        .get(SIGNATURE_HEADER)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            tracing::warn!("[#PASO-09-FIRMA-HMAC] Rechazado: falta header X-Gateway-Signature");
            AppError::Unauthorized("Falta header X-Gateway-Signature".to_string())
        })?;

    if !verify_signature(&state.webhook_secret, &body, signature) {
        tracing::warn!("[#PASO-09-FIRMA-HMAC] Rechazado: firma HMAC invalida");
        return Err(AppError::Unauthorized(
            "Firma HMAC-SHA256 del webhook invalida".to_string(),
        ));
    }
    tracing::info!("[#PASO-09-FIRMA-HMAC] Firma HMAC verificada correctamente");

    let raw_value: Value = serde_json::from_slice(&body)
        .map_err(|e| AppError::BadRequest(format!("JSON invalido en webhook: {e}")))?;
    let payload: GatewayWebhookPayload = serde_json::from_value(raw_value.clone())
        .map_err(|e| AppError::BadRequest(format!("Estructura de webhook invalida: {e}")))?;

    tracing::info!(
        event_id = %payload.event_id,
        event_type = %payload.event_type,
        order_id = %payload.order_id,
        "[#PASO-10-WEBHOOK-E-IDEMPOTENCIA] Procesando evento en repositorio..."
    );

    let result = state
        .repo
        .process_gateway_webhook(payload, raw_value, true)
        .await?;

    tracing::info!(
        event_id = %result.event_id,
        already_processed = result.already_processed,
        order_status = %result.order_status.as_str(),
        "[#PASO-10-WEBHOOK-E-IDEMPOTENCIA] Webhook finalizado"
    );

    Ok(Json(result))
}

/// #PASO-09-FIRMA-HMAC: POST /api/gateway/simulate
/// Simula que la pasarela de pago genera un evento, lo serializa a JSON, lo firma con
/// `WEBHOOK_SECRET` y lo envía al procesador idempotente.
pub async fn simulate_gateway_payment(
    State(state): State<AppState>,
    Json(req): Json<SimulatePaymentRequest>,
) -> Result<Json<SimulatedGatewayResponse>, AppError> {
    let event_type = match req.outcome.as_str() {
        "succeeded" => "payment.succeeded",
        "failed" => "payment.failed",
        "refunded" => "payment.refunded",
        other => {
            return Err(AppError::BadRequest(format!(
                "Outcome invalido '{other}'. Usa: succeeded, failed o refunded"
            )));
        }
    };

    tracing::info!(
        order_id = %req.order_id,
        event_type,
        reused_event_id = ?req.event_id,
        "[#PASO-09-FIRMA-HMAC] Simulando evento de pasarela de pago"
    );

    let order_detail = state.repo.get_order(req.order_id).await?;
    let event_id = req
        .event_id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("evt_sim_{}", Uuid::new_v4().simple()));

    let webhook_payload = GatewayWebhookPayload {
        event_id,
        event_type: event_type.to_string(),
        order_id: order_detail.order.id,
        payment_reference: format!("pay_ref_{}", Uuid::new_v4().simple()),
        amount_cents: order_detail.order.total_cents,
        currency: order_detail.order.currency,
    };

    let raw_bytes = serde_json::to_vec(&webhook_payload)
        .map_err(|e| AppError::Internal(format!("Error serializando webhook: {e}")))?;
    let signature = sign_payload(&state.webhook_secret, &raw_bytes);

    if !verify_signature(&state.webhook_secret, &raw_bytes, &signature) {
        return Err(AppError::Internal(
            "Error verificando firma generada".to_string(),
        ));
    }

    tracing::debug!(
        event_id = %webhook_payload.event_id,
        signature = %signature,
        "[#PASO-09-FIRMA-HMAC] Payload firmado y verificado; ejecutando logica de webhook"
    );

    let raw_value: Value = serde_json::from_slice(&raw_bytes)
        .map_err(|e| AppError::Internal(format!("Error parseando JSON interno: {e}")))?;

    let result = state
        .repo
        .process_gateway_webhook(webhook_payload.clone(), raw_value, true)
        .await?;

    tracing::info!(
        event_id = %result.event_id,
        already_processed = result.already_processed,
        order_status = %result.order_status.as_str(),
        "[#PASO-10-WEBHOOK-E-IDEMPOTENCIA] Simulacion completada"
    );

    Ok(Json(SimulatedGatewayResponse {
        sent_signature: signature,
        webhook_payload,
        result,
    }))
}
