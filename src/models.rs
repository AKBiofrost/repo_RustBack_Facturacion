//! Modelos de dominio y DTOs (Data Transfer Objects) para JSON.
//!
//! #PASO-04-MODELOS-Y-ERRORES
//! Aquí definimos las estructuras que viajan entre Vue (`JSON`), Rust y la base de datos:
//! - `Product`: producto del catálogo.
//! - `Order` + `OrderItem`: orden de compra y sus líneas.
//! - `Invoice`: factura emitida cuando la pasarela confirma `payment.succeeded`.
//! - `GatewayWebhookPayload`: evento firmado que envía la pasarela de pago.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Estados posibles de una orden de compra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    Pending,
    Paid,
    Failed,
    Refunded,
}

impl OrderStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            OrderStatus::Pending => "pending",
            OrderStatus::Paid => "paid",
            OrderStatus::Failed => "failed",
            OrderStatus::Refunded => "refunded",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "paid" => OrderStatus::Paid,
            "failed" => OrderStatus::Failed,
            "refunded" => OrderStatus::Refunded,
            _ => OrderStatus::Pending,
        }
    }
}

/// Estados posibles de una factura fiscal/comercial.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InvoiceStatus {
    /// Emitida y válida tras un pago exitoso.
    Issued,
    /// Anulada tras un reembolso (`payment.refunded`).
    Voided,
}

impl InvoiceStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            InvoiceStatus::Issued => "issued",
            InvoiceStatus::Voided => "voided",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "voided" => InvoiceStatus::Voided,
            _ => InvoiceStatus::Issued,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: Uuid,
    pub sku: String,
    pub name: String,
    pub description: String,
    /// #CONCEPTO-ARITMETICA-CENTAVOS: siempre almacenado en centavos (ej. 8999 = $89.99).
    pub price_cents: i64,
    pub stock: i32,
    pub currency: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateProductRequest {
    pub sku: String,
    pub name: String,
    pub description: String,
    pub price_cents: i64,
    pub stock: i32,
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub id: Uuid,
    pub customer_name: String,
    pub customer_email: String,
    pub customer_tax_id: String,
    pub status: OrderStatus,
    pub currency: String,
    pub subtotal_cents: i64,
    pub tax_rate_bps: i32,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub payment_session_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderItem {
    pub id: Uuid,
    pub order_id: Uuid,
    pub product_id: Uuid,
    pub product_name: String,
    pub unit_price_cents: i64,
    pub quantity: i32,
    pub line_total_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invoice {
    pub id: Uuid,
    pub invoice_number: String,
    pub order_id: Uuid,
    pub customer_name: String,
    pub customer_email: String,
    pub customer_tax_id: String,
    pub subtotal_cents: i64,
    pub tax_rate_bps: i32,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub currency: String,
    pub status: InvoiceStatus,
    pub payment_reference: String,
    pub issued_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderDetail {
    pub order: Order,
    pub items: Vec<OrderItem>,
    pub invoice: Option<Invoice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceDetail {
    pub invoice: Invoice,
    pub items: Vec<OrderItem>,
}

#[derive(Debug, Deserialize)]
pub struct OrderItemInput {
    pub product_id: Uuid,
    pub quantity: i32,
}

#[derive(Debug, Deserialize)]
pub struct CreateOrderRequest {
    pub customer_name: String,
    pub customer_email: String,
    pub customer_tax_id: String,
    pub items: Vec<OrderItemInput>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PaymentSessionResponse {
    pub order_id: Uuid,
    pub payment_session_id: String,
    pub checkout_url: String,
    pub amount_cents: i64,
    pub currency: String,
    pub status: OrderStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayWebhookPayload {
    /// Identificador único del evento en la pasarela (clave de idempotencia).
    pub event_id: String,
    /// `payment.succeeded`, `payment.failed` o `payment.refunded`.
    pub event_type: String,
    pub order_id: Uuid,
    pub payment_reference: String,
    pub amount_cents: i64,
    pub currency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookProcessResult {
    pub event_id: String,
    /// `true` si este `event_id` ya había sido procesado anteriormente.
    pub already_processed: bool,
    pub order_status: OrderStatus,
    pub invoice: Option<Invoice>,
}

#[derive(Debug, Deserialize)]
pub struct SimulatePaymentRequest {
    pub order_id: Uuid,
    pub outcome: String,
    pub event_id: Option<String>,
}
