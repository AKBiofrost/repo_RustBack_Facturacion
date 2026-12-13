//! Capa de persistencia (Repositorios).
//!
//! #CONCEPTO-TRAIT-REPOSITORIO
//! Definimos el trait `StoreRepository` para desacoplar la lógica HTTP (Axum) de la base de datos.
//! Gracias a este trait existen 3 implementaciones intercambiables:
//! 1. `PgRepository` (aquí abajo): PostgreSQL real para producción/Docker.
//! 2. `SqliteRepository` (en `src/repository_sqlite.rs`): SQLite embebido para local.
//! 3. `MemoryRepository` (al final de este archivo): en memoria para pruebas unitarias rápidas.

use async_trait::async_trait;
use chrono::{DateTime, Datelike, Utc};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{
        CreateOrderRequest, CreateProductRequest, GatewayWebhookPayload, Invoice, InvoiceDetail,
        InvoiceStatus, Order, OrderDetail, OrderItem, OrderStatus, PaymentSessionResponse, Product,
        WebhookProcessResult,
    },
    tax::{calculate_line_total, calculate_totals},
};

#[async_trait]
pub trait StoreRepository: Send + Sync {
    async fn list_products(&self) -> Result<Vec<Product>, AppError>;
    async fn create_product(&self, req: CreateProductRequest) -> Result<Product, AppError>;
    async fn create_order(
        &self,
        req: CreateOrderRequest,
        tax_rate_bps: i32,
        default_currency: &str,
    ) -> Result<OrderDetail, AppError>;
    async fn list_orders(&self) -> Result<Vec<OrderDetail>, AppError>;
    async fn get_order(&self, order_id: Uuid) -> Result<OrderDetail, AppError>;
    async fn create_payment_session(&self, order_id: Uuid)
    -> Result<PaymentSessionResponse, AppError>;
    async fn process_gateway_webhook(
        &self,
        payload: GatewayWebhookPayload,
        raw_payload: Value,
        signature_valid: bool,
    ) -> Result<WebhookProcessResult, AppError>;
    async fn list_invoices(&self) -> Result<Vec<Invoice>, AppError>;
    async fn get_invoice_detail(&self, invoice_id: Uuid) -> Result<InvoiceDetail, AppError>;
}

// ============================================================================
// PostgreSQL Repository (SQLx)
// ============================================================================

#[derive(Clone)]
pub struct PgRepository {
    pool: PgPool,
}

impl PgRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(FromRow)]
struct ProductRow {
    id: Uuid,
    sku: String,
    name: String,
    description: String,
    price_cents: i64,
    stock: i32,
    currency: String,
    created_at: DateTime<Utc>,
}

impl From<ProductRow> for Product {
    fn from(r: ProductRow) -> Self {
        Self {
            id: r.id,
            sku: r.sku,
            name: r.name,
            description: r.description,
            price_cents: r.price_cents,
            stock: r.stock,
            currency: r.currency,
            created_at: r.created_at,
        }
    }
}

#[derive(FromRow)]
struct OrderRow {
    id: Uuid,
    customer_name: String,
    customer_email: String,
    customer_tax_id: String,
    status: String,
    currency: String,
    subtotal_cents: i64,
    tax_rate_bps: i32,
    tax_cents: i64,
    total_cents: i64,
    payment_session_id: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<OrderRow> for Order {
    fn from(r: OrderRow) -> Self {
        Self {
            id: r.id,
            customer_name: r.customer_name,
            customer_email: r.customer_email,
            customer_tax_id: r.customer_tax_id,
            status: OrderStatus::parse(&r.status),
            currency: r.currency,
            subtotal_cents: r.subtotal_cents,
            tax_rate_bps: r.tax_rate_bps,
            tax_cents: r.tax_cents,
            total_cents: r.total_cents,
            payment_session_id: r.payment_session_id,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(FromRow)]
struct OrderItemRow {
    id: Uuid,
    order_id: Uuid,
    product_id: Uuid,
    product_name: String,
    unit_price_cents: i64,
    quantity: i32,
    line_total_cents: i64,
}

impl From<OrderItemRow> for OrderItem {
    fn from(r: OrderItemRow) -> Self {
        Self {
            id: r.id,
            order_id: r.order_id,
            product_id: r.product_id,
            product_name: r.product_name,
            unit_price_cents: r.unit_price_cents,
            quantity: r.quantity,
            line_total_cents: r.line_total_cents,
        }
    }
}

#[derive(FromRow)]
struct InvoiceRow {
    id: Uuid,
    invoice_number: String,
    order_id: Uuid,
    customer_name: String,
    customer_email: String,
    customer_tax_id: String,
    subtotal_cents: i64,
    tax_rate_bps: i32,
    tax_cents: i64,
    total_cents: i64,
    currency: String,
    status: String,
    payment_reference: String,
    issued_at: DateTime<Utc>,
}

impl From<InvoiceRow> for Invoice {
    fn from(r: InvoiceRow) -> Self {
        Self {
            id: r.id,
            invoice_number: r.invoice_number,
            order_id: r.order_id,
            customer_name: r.customer_name,
            customer_email: r.customer_email,
            customer_tax_id: r.customer_tax_id,
            subtotal_cents: r.subtotal_cents,
            tax_rate_bps: r.tax_rate_bps,
            tax_cents: r.tax_cents,
            total_cents: r.total_cents,
            currency: r.currency,
            status: InvoiceStatus::parse(&r.status),
            payment_reference: r.payment_reference,
            issued_at: r.issued_at,
        }
    }
}

#[async_trait]
impl StoreRepository for PgRepository {
    async fn list_products(&self) -> Result<Vec<Product>, AppError> {
        let rows = sqlx::query_as::<_, ProductRow>(
            "SELECT id, sku, name, description, price_cents, stock, currency, created_at
             FROM products
             ORDER BY created_at ASC, name ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Product::from).collect())
    }

    async fn create_product(&self, req: CreateProductRequest) -> Result<Product, AppError> {
        validate_product_request(&req)?;
        let id = Uuid::new_v4();
        let currency = req.currency.unwrap_or_else(|| "USD".to_string());

        let row = sqlx::query_as::<_, ProductRow>(
            "INSERT INTO products (id, sku, name, description, price_cents, stock, currency)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             RETURNING id, sku, name, description, price_cents, stock, currency, created_at",
        )
        .bind(id)
        .bind(req.sku.trim())
        .bind(req.name.trim())
        .bind(req.description.trim())
        .bind(req.price_cents)
        .bind(req.stock)
        .bind(currency.trim())
        .fetch_one(&self.pool)
        .await
        .map_err(map_unique_violation("Ya existe un producto con ese SKU"))?;

        Ok(Product::from(row))
    }

    async fn create_order(
        &self,
        req: CreateOrderRequest,
        tax_rate_bps: i32,
        default_currency: &str,
    ) -> Result<OrderDetail, AppError> {
        // #PASO-06-CREAR-ORDEN-Y-STOCK
        // #CONCEPTO-TRANSACCION-SQL
        // Toda la creación de la orden ocurre dentro de una transacción ACID (`pool.begin()`).
        // Si algún producto no existe o no tiene stock suficiente, la transacción hace rollback
        // automáticamente al retornar `Err(...)`, evitando ventas con inventario inconsistente.
        let consolidated = validate_and_consolidate_order(&req)?;
        let mut tx = self.pool.begin().await?;

        let order_id = Uuid::new_v4();
        let mut order_items = Vec::with_capacity(consolidated.len());
        let mut line_totals = Vec::with_capacity(consolidated.len());
        let mut order_currency = default_currency.to_string();

        for (idx, (product_id, quantity)) in consolidated.into_iter().enumerate() {
            let product = sqlx::query_as::<_, ProductRow>(
                "SELECT id, sku, name, description, price_cents, stock, currency, created_at
                 FROM products
                 WHERE id = $1
                 FOR UPDATE",
            )
            .bind(product_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("Producto {product_id} no encontrado")))?;

            if product.stock < quantity {
                return Err(AppError::Conflict(format!(
                    "Stock insuficiente para '{}': disponible {}, solicitado {}",
                    product.name, product.stock, quantity
                )));
            }

            if idx == 0 {
                order_currency = product.currency.clone();
            }

            sqlx::query("UPDATE products SET stock = stock - $1 WHERE id = $2")
                .bind(quantity)
                .bind(product_id)
                .execute(&mut *tx)
                .await?;

            let line_total = calculate_line_total(product.price_cents, quantity)?;
            line_totals.push(line_total);
            order_items.push(OrderItem {
                id: Uuid::new_v4(),
                order_id,
                product_id,
                product_name: product.name,
                unit_price_cents: product.price_cents,
                quantity,
                line_total_cents: line_total,
            });
        }

        let totals = calculate_totals(&line_totals, tax_rate_bps)?;

        let order_row = sqlx::query_as::<_, OrderRow>(
            "INSERT INTO orders (
                id, customer_name, customer_email, customer_tax_id,
                status, currency, subtotal_cents, tax_rate_bps, tax_cents, total_cents
             )
             VALUES ($1, $2, $3, $4, 'pending', $5, $6, $7, $8, $9)
             RETURNING id, customer_name, customer_email, customer_tax_id, status, currency,
                       subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                       payment_session_id, created_at, updated_at",
        )
        .bind(order_id)
        .bind(req.customer_name.trim())
        .bind(req.customer_email.trim())
        .bind(req.customer_tax_id.trim())
        .bind(&order_currency)
        .bind(totals.subtotal_cents)
        .bind(totals.tax_rate_bps)
        .bind(totals.tax_cents)
        .bind(totals.total_cents)
        .fetch_one(&mut *tx)
        .await?;

        for item in &order_items {
            sqlx::query(
                "INSERT INTO order_items (
                    id, order_id, product_id, product_name, unit_price_cents, quantity, line_total_cents
                 )
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(item.id)
            .bind(item.order_id)
            .bind(item.product_id)
            .bind(&item.product_name)
            .bind(item.unit_price_cents)
            .bind(item.quantity)
            .bind(item.line_total_cents)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;

        Ok(OrderDetail {
            order: Order::from(order_row),
            items: order_items,
            invoice: None,
        })
    }

    async fn list_orders(&self) -> Result<Vec<OrderDetail>, AppError> {
        let order_rows = sqlx::query_as::<_, OrderRow>(
            "SELECT id, customer_name, customer_email, customer_tax_id, status, currency,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                    payment_session_id, created_at, updated_at
             FROM orders
             ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut details = Vec::with_capacity(order_rows.len());
        for order_row in order_rows {
            let detail = self.load_order_detail(Order::from(order_row)).await?;
            details.push(detail);
        }
        Ok(details)
    }

    async fn get_order(&self, order_id: Uuid) -> Result<OrderDetail, AppError> {
        let order_row = sqlx::query_as::<_, OrderRow>(
            "SELECT id, customer_name, customer_email, customer_tax_id, status, currency,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                    payment_session_id, created_at, updated_at
             FROM orders
             WHERE id = $1",
        )
        .bind(order_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Orden {order_id} no encontrada")))?;

        self.load_order_detail(Order::from(order_row)).await
    }

    async fn create_payment_session(
        &self,
        order_id: Uuid,
    ) -> Result<PaymentSessionResponse, AppError> {
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query_as::<_, OrderRow>(
            "SELECT id, customer_name, customer_email, customer_tax_id, status, currency,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                    payment_session_id, created_at, updated_at
             FROM orders
             WHERE id = $1
             FOR UPDATE",
        )
        .bind(order_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Orden {order_id} no encontrada")))?;

        let status = OrderStatus::parse(&row.status);
        if status != OrderStatus::Pending {
            return Err(AppError::Conflict(format!(
                "La orden ya esta en estado '{}' y no puede iniciar checkout",
                status.as_str()
            )));
        }

        let session_id = row
            .payment_session_id
            .unwrap_or_else(|| format!("pay_sess_{}", Uuid::new_v4().simple()));

        sqlx::query(
            "UPDATE orders SET payment_session_id = $1, updated_at = NOW() WHERE id = $2",
        )
        .bind(&session_id)
        .bind(order_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        Ok(PaymentSessionResponse {
            order_id,
            checkout_url: format!("/?checkout_order={order_id}&session={session_id}"),
            payment_session_id: session_id,
            amount_cents: row.total_cents,
            currency: row.currency,
            status,
        })
    }

    async fn process_gateway_webhook(
        &self,
        payload: GatewayWebhookPayload,
        raw_payload: Value,
        signature_valid: bool,
    ) -> Result<WebhookProcessResult, AppError> {
        // #PASO-10-WEBHOOK-E-IDEMPOTENCIA
        // #CONCEPTO-TRANSACCION-SQL
        // Abrimos transacción e intentamos insertar `gateway_event_id` en `webhook_events`.
        // Gracias al índice UNIQUE y `ON CONFLICT DO NOTHING`, si la pasarela reenvía el
        // mismo evento dos veces (por reintentos de red), el segundo intento no duplica facturas.
        let mut tx = self.pool.begin().await?;

        let inserted_event = sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO webhook_events (id, gateway_event_id, event_type, payload, signature_valid)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (gateway_event_id) DO NOTHING
             RETURNING id",
        )
        .bind(Uuid::new_v4())
        .bind(&payload.event_id)
        .bind(&payload.event_type)
        .bind(&raw_payload)
        .bind(signature_valid)
        .fetch_optional(&mut *tx)
        .await?;

        let order_row = sqlx::query_as::<_, OrderRow>(
            "SELECT id, customer_name, customer_email, customer_tax_id, status, currency,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                    payment_session_id, created_at, updated_at
             FROM orders
             WHERE id = $1
             FOR UPDATE",
        )
        .bind(payload.order_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Orden {} no encontrada", payload.order_id)))?;

        if inserted_event.is_none() {
            tracing::warn!(
                event_id = %payload.event_id,
                order_id = %payload.order_id,
                "[#PASO-10-WEBHOOK-E-IDEMPOTENCIA] Evento duplicado ignorado en Postgres"
            );
            let invoice = sqlx::query_as::<_, InvoiceRow>(
                "SELECT id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                        subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                        payment_reference, issued_at
                 FROM invoices
                 WHERE order_id = $1",
            )
            .bind(payload.order_id)
            .fetch_optional(&mut *tx)
            .await?
            .map(Invoice::from);

            tx.commit().await?;
            return Ok(WebhookProcessResult {
                event_id: payload.event_id,
                already_processed: true,
                order_status: OrderStatus::parse(&order_row.status),
                invoice,
            });
        }

        let current_status = OrderStatus::parse(&order_row.status);
        let mut next_status = current_status;
        let mut invoice: Option<Invoice> = None;

        match payload.event_type.as_str() {
            "payment.succeeded" => {
                if payload.amount_cents != order_row.total_cents
                    || !payload.currency.eq_ignore_ascii_case(&order_row.currency)
                {
                    return Err(AppError::Unprocessable(
                        "El monto o moneda del webhook no coincide con la orden".to_string(),
                    ));
                }

                if current_status == OrderStatus::Pending {
                    // #PASO-11-EMISION-FACTURA-Y-PDF
                    // Marcamos la orden como pagada y generamos el folio secuencial de factura.
                    next_status = OrderStatus::Paid;
                    sqlx::query("UPDATE orders SET status = 'paid', updated_at = NOW() WHERE id = $1")
                        .bind(order_row.id)
                        .execute(&mut *tx)
                        .await?;

                    let seq: i64 = sqlx::query_scalar("SELECT nextval('invoice_number_seq')")
                        .fetch_one(&mut *tx)
                        .await?;
                    let invoice_number = format!("INV-{}-{seq:06}", Utc::now().year());
                    tracing::info!(%invoice_number, order_id = %order_row.id, "[#PASO-11-EMISION-FACTURA-Y-PDF] Emitiendo factura en Postgres");

                    let inv_row = sqlx::query_as::<_, InvoiceRow>(
                        "INSERT INTO invoices (
                            id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                            subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status, payment_reference
                         )
                         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'issued', $12)
                         ON CONFLICT (order_id) DO UPDATE SET order_id = EXCLUDED.order_id
                         RETURNING id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                                   subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                                   payment_reference, issued_at",
                    )
                    .bind(Uuid::new_v4())
                    .bind(invoice_number)
                    .bind(order_row.id)
                    .bind(&order_row.customer_name)
                    .bind(&order_row.customer_email)
                    .bind(&order_row.customer_tax_id)
                    .bind(order_row.subtotal_cents)
                    .bind(order_row.tax_rate_bps)
                    .bind(order_row.tax_cents)
                    .bind(order_row.total_cents)
                    .bind(&order_row.currency)
                    .bind(&payload.payment_reference)
                    .fetch_one(&mut *tx)
                    .await?;

                    invoice = Some(Invoice::from(inv_row));
                } else {
                    invoice = sqlx::query_as::<_, InvoiceRow>(
                        "SELECT id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                                subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                                payment_reference, issued_at
                         FROM invoices WHERE order_id = $1",
                    )
                    .bind(order_row.id)
                    .fetch_optional(&mut *tx)
                    .await?
                    .map(Invoice::from);
                }
            }
            "payment.failed" => {
                if current_status == OrderStatus::Pending {
                    next_status = OrderStatus::Failed;
                    sqlx::query(
                        "UPDATE orders SET status = 'failed', updated_at = NOW() WHERE id = $1",
                    )
                    .bind(order_row.id)
                    .execute(&mut *tx)
                    .await?;

                    restore_order_stock_pg(&mut tx, order_row.id).await?;
                }
            }
            "payment.refunded" => {
                // #PASO-12-REEMBOLSO-Y-ANULACION
                // Si se reembolsa una orden pagada: cambia a `refunded`, anula la factura (`voided`)
                // y devuelve el stock al inventario.
                if current_status == OrderStatus::Paid {
                    next_status = OrderStatus::Refunded;
                    tracing::info!(order_id = %order_row.id, "[#PASO-12-REEMBOLSO-Y-ANULACION] Reembolsando orden y anulando factura en Postgres");
                    sqlx::query(
                        "UPDATE orders SET status = 'refunded', updated_at = NOW() WHERE id = $1",
                    )
                    .bind(order_row.id)
                    .execute(&mut *tx)
                    .await?;

                    invoice = sqlx::query_as::<_, InvoiceRow>(
                        "UPDATE invoices SET status = 'voided'
                         WHERE order_id = $1
                         RETURNING id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                                   subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                                   payment_reference, issued_at",
                    )
                    .bind(order_row.id)
                    .fetch_optional(&mut *tx)
                    .await?
                    .map(Invoice::from);

                    restore_order_stock_pg(&mut tx, order_row.id).await?;
                }
            }
            other => {
                return Err(AppError::BadRequest(format!(
                    "Tipo de evento de pasarela no soportado: {other}"
                )));
            }
        }

        tx.commit().await?;

        Ok(WebhookProcessResult {
            event_id: payload.event_id,
            already_processed: false,
            order_status: next_status,
            invoice,
        })
    }

    async fn list_invoices(&self) -> Result<Vec<Invoice>, AppError> {
        let rows = sqlx::query_as::<_, InvoiceRow>(
            "SELECT id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                    payment_reference, issued_at
             FROM invoices
             ORDER BY issued_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Invoice::from).collect())
    }

    async fn get_invoice_detail(&self, invoice_id: Uuid) -> Result<InvoiceDetail, AppError> {
        let inv_row = sqlx::query_as::<_, InvoiceRow>(
            "SELECT id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                    payment_reference, issued_at
             FROM invoices
             WHERE id = $1",
        )
        .bind(invoice_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Factura {invoice_id} no encontrada")))?;

        let items = sqlx::query_as::<_, OrderItemRow>(
            "SELECT id, order_id, product_id, product_name, unit_price_cents, quantity, line_total_cents
             FROM order_items
             WHERE order_id = $1",
        )
        .bind(inv_row.order_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(InvoiceDetail {
            invoice: Invoice::from(inv_row),
            items: items.into_iter().map(OrderItem::from).collect(),
        })
    }
}

impl PgRepository {
    async fn load_order_detail(&self, order: Order) -> Result<OrderDetail, AppError> {
        let item_rows = sqlx::query_as::<_, OrderItemRow>(
            "SELECT id, order_id, product_id, product_name, unit_price_cents, quantity, line_total_cents
             FROM order_items
             WHERE order_id = $1",
        )
        .bind(order.id)
        .fetch_all(&self.pool)
        .await?;

        let invoice_row = sqlx::query_as::<_, InvoiceRow>(
            "SELECT id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                    payment_reference, issued_at
             FROM invoices
             WHERE order_id = $1",
        )
        .bind(order.id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(OrderDetail {
            order,
            items: item_rows.into_iter().map(OrderItem::from).collect(),
            invoice: invoice_row.map(Invoice::from),
        })
    }
}

async fn restore_order_stock_pg(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    order_id: Uuid,
) -> Result<(), AppError> {
    let items = sqlx::query_as::<_, OrderItemRow>(
        "SELECT id, order_id, product_id, product_name, unit_price_cents, quantity, line_total_cents
         FROM order_items WHERE order_id = $1",
    )
    .bind(order_id)
    .fetch_all(&mut **tx)
    .await?;

    for item in items {
        sqlx::query("UPDATE products SET stock = stock + $1 WHERE id = $2")
            .bind(item.quantity)
            .bind(item.product_id)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

// ============================================================================
// In-Memory Repository (for unit & HTTP integration tests without Postgres)
// ============================================================================

#[derive(Default)]
struct MemoryData {
    products: Vec<Product>,
    orders: HashMap<Uuid, Order>,
    order_items: HashMap<Uuid, Vec<OrderItem>>,
    invoices: HashMap<Uuid, Invoice>,
    processed_events: HashSet<String>,
    invoice_seq: i64,
}

pub struct MemoryRepository {
    data: Mutex<MemoryData>,
}

impl MemoryRepository {
    pub fn with_seed_products() -> Self {
        let now = Utc::now();
        let products = vec![
            Product {
                id: Uuid::parse_str("11111111-1111-4111-8111-111111111101").unwrap(),
                sku: "KEYB-MEC-01".to_string(),
                name: "Teclado Mecanico Keychron K2".to_string(),
                description: "Teclado inalambrico 75%".to_string(),
                price_cents: 8999,
                stock: 10,
                currency: "USD".to_string(),
                created_at: now,
            },
            Product {
                id: Uuid::parse_str("11111111-1111-4111-8111-111111111102").unwrap(),
                sku: "MOUSE-PRO-02".to_string(),
                name: "Mouse Ergonomico MX Pro".to_string(),
                description: "Sensor optico 8000 DPI".to_string(),
                price_cents: 6450,
                stock: 5,
                currency: "USD".to_string(),
                created_at: now,
            },
        ];

        Self {
            data: Mutex::new(MemoryData {
                products,
                ..Default::default()
            }),
        }
    }
}

#[async_trait]
impl StoreRepository for MemoryRepository {
    async fn list_products(&self) -> Result<Vec<Product>, AppError> {
        let data = self.data.lock().unwrap();
        Ok(data.products.clone())
    }

    async fn create_product(&self, req: CreateProductRequest) -> Result<Product, AppError> {
        validate_product_request(&req)?;
        let mut data = self.data.lock().unwrap();
        if data.products.iter().any(|p| p.sku == req.sku.trim()) {
            return Err(AppError::Conflict(
                "Ya existe un producto con ese SKU".to_string(),
            ));
        }

        let product = Product {
            id: Uuid::new_v4(),
            sku: req.sku.trim().to_string(),
            name: req.name.trim().to_string(),
            description: req.description.trim().to_string(),
            price_cents: req.price_cents,
            stock: req.stock,
            currency: req.currency.unwrap_or_else(|| "USD".to_string()),
            created_at: Utc::now(),
        };
        data.products.push(product.clone());
        Ok(product)
    }

    async fn create_order(
        &self,
        req: CreateOrderRequest,
        tax_rate_bps: i32,
        default_currency: &str,
    ) -> Result<OrderDetail, AppError> {
        let consolidated = validate_and_consolidate_order(&req)?;
        let mut data = self.data.lock().unwrap();

        let order_id = Uuid::new_v4();
        let mut items = Vec::with_capacity(consolidated.len());
        let mut line_totals = Vec::with_capacity(consolidated.len());
        let mut currency = default_currency.to_string();

        // Validate all stock first before mutating
        for (idx, &(product_id, quantity)) in consolidated.iter().enumerate() {
            let product = data
                .products
                .iter()
                .find(|p| p.id == product_id)
                .ok_or_else(|| AppError::NotFound(format!("Producto {product_id} no encontrado")))?;

            if product.stock < quantity {
                return Err(AppError::Conflict(format!(
                    "Stock insuficiente para '{}'",
                    product.name
                )));
            }
            if idx == 0 {
                currency = product.currency.clone();
            }
        }

        for (product_id, quantity) in consolidated {
            let product = data
                .products
                .iter_mut()
                .find(|p| p.id == product_id)
                .unwrap();
            product.stock -= quantity;

            let line_total = calculate_line_total(product.price_cents, quantity)?;
            line_totals.push(line_total);
            items.push(OrderItem {
                id: Uuid::new_v4(),
                order_id,
                product_id,
                product_name: product.name.clone(),
                unit_price_cents: product.price_cents,
                quantity,
                line_total_cents: line_total,
            });
        }

        let totals = calculate_totals(&line_totals, tax_rate_bps)?;
        let now = Utc::now();
        let order = Order {
            id: order_id,
            customer_name: req.customer_name.trim().to_string(),
            customer_email: req.customer_email.trim().to_string(),
            customer_tax_id: req.customer_tax_id.trim().to_string(),
            status: OrderStatus::Pending,
            currency,
            subtotal_cents: totals.subtotal_cents,
            tax_rate_bps: totals.tax_rate_bps,
            tax_cents: totals.tax_cents,
            total_cents: totals.total_cents,
            payment_session_id: None,
            created_at: now,
            updated_at: now,
        };

        data.orders.insert(order_id, order.clone());
        data.order_items.insert(order_id, items.clone());

        Ok(OrderDetail {
            order,
            items,
            invoice: None,
        })
    }

    async fn list_orders(&self) -> Result<Vec<OrderDetail>, AppError> {
        let data = self.data.lock().unwrap();
        let mut details: Vec<OrderDetail> = data
            .orders
            .values()
            .map(|order| {
                let items = data.order_items.get(&order.id).cloned().unwrap_or_default();
                let invoice = data
                    .invoices
                    .values()
                    .find(|i| i.order_id == order.id)
                    .cloned();
                OrderDetail {
                    order: order.clone(),
                    items,
                    invoice,
                }
            })
            .collect();
        details.sort_by_key(|a| std::cmp::Reverse(a.order.created_at));
        Ok(details)
    }

    async fn get_order(&self, order_id: Uuid) -> Result<OrderDetail, AppError> {
        let data = self.data.lock().unwrap();
        let order = data
            .orders
            .get(&order_id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("Orden {order_id} no encontrada")))?;
        let items = data.order_items.get(&order_id).cloned().unwrap_or_default();
        let invoice = data
            .invoices
            .values()
            .find(|i| i.order_id == order_id)
            .cloned();
        Ok(OrderDetail {
            order,
            items,
            invoice,
        })
    }

    async fn create_payment_session(
        &self,
        order_id: Uuid,
    ) -> Result<PaymentSessionResponse, AppError> {
        let mut data = self.data.lock().unwrap();
        let order = data
            .orders
            .get_mut(&order_id)
            .ok_or_else(|| AppError::NotFound(format!("Orden {order_id} no encontrada")))?;

        if order.status != OrderStatus::Pending {
            return Err(AppError::Conflict(format!(
                "La orden ya esta en estado '{}' y no puede iniciar checkout",
                order.status.as_str()
            )));
        }

        let session_id = order
            .payment_session_id
            .clone()
            .unwrap_or_else(|| format!("pay_sess_{}", Uuid::new_v4().simple()));
        order.payment_session_id = Some(session_id.clone());
        order.updated_at = Utc::now();

        Ok(PaymentSessionResponse {
            order_id,
            checkout_url: format!("/?checkout_order={order_id}&session={session_id}"),
            payment_session_id: session_id,
            amount_cents: order.total_cents,
            currency: order.currency.clone(),
            status: order.status,
        })
    }

    async fn process_gateway_webhook(
        &self,
        payload: GatewayWebhookPayload,
        _raw_payload: Value,
        _signature_valid: bool,
    ) -> Result<WebhookProcessResult, AppError> {
        let mut data = self.data.lock().unwrap();
        if !data.orders.contains_key(&payload.order_id) {
            return Err(AppError::NotFound(format!(
                "Orden {} no encontrada",
                payload.order_id
            )));
        }

        if data.processed_events.contains(&payload.event_id) {
            let order = data.orders.get(&payload.order_id).unwrap().clone();
            let invoice = data
                .invoices
                .values()
                .find(|i| i.order_id == payload.order_id)
                .cloned();
            return Ok(WebhookProcessResult {
                event_id: payload.event_id,
                already_processed: true,
                order_status: order.status,
                invoice,
            });
        }

        let order_snapshot = data.orders.get(&payload.order_id).unwrap().clone();
        let mut next_status = order_snapshot.status;
        let mut result_invoice = data
            .invoices
            .values()
            .find(|i| i.order_id == payload.order_id)
            .cloned();

        match payload.event_type.as_str() {
            "payment.succeeded" => {
                if payload.amount_cents != order_snapshot.total_cents
                    || !payload
                        .currency
                        .eq_ignore_ascii_case(&order_snapshot.currency)
                {
                    return Err(AppError::Unprocessable(
                        "El monto o moneda del webhook no coincide con la orden".to_string(),
                    ));
                }

                if order_snapshot.status == OrderStatus::Pending {
                    next_status = OrderStatus::Paid;
                    let order = data.orders.get_mut(&payload.order_id).unwrap();
                    order.status = OrderStatus::Paid;
                    order.updated_at = Utc::now();

                    data.invoice_seq += 1;
                    let inv = Invoice {
                        id: Uuid::new_v4(),
                        invoice_number: format!(
                            "INV-{}-{:06}",
                            Utc::now().year(),
                            data.invoice_seq
                        ),
                        order_id: order_snapshot.id,
                        customer_name: order_snapshot.customer_name,
                        customer_email: order_snapshot.customer_email,
                        customer_tax_id: order_snapshot.customer_tax_id,
                        subtotal_cents: order_snapshot.subtotal_cents,
                        tax_rate_bps: order_snapshot.tax_rate_bps,
                        tax_cents: order_snapshot.tax_cents,
                        total_cents: order_snapshot.total_cents,
                        currency: order_snapshot.currency,
                        status: InvoiceStatus::Issued,
                        payment_reference: payload.payment_reference.clone(),
                        issued_at: Utc::now(),
                    };
                    data.invoices.insert(inv.id, inv.clone());
                    result_invoice = Some(inv);
                }
            }
            "payment.failed" => {
                if order_snapshot.status == OrderStatus::Pending {
                    next_status = OrderStatus::Failed;
                    let order = data.orders.get_mut(&payload.order_id).unwrap();
                    order.status = OrderStatus::Failed;
                    order.updated_at = Utc::now();
                    restore_stock_memory(&mut data, payload.order_id);
                }
            }
            "payment.refunded" => {
                if order_snapshot.status == OrderStatus::Paid {
                    next_status = OrderStatus::Refunded;
                    let order = data.orders.get_mut(&payload.order_id).unwrap();
                    order.status = OrderStatus::Refunded;
                    order.updated_at = Utc::now();

                    if let Some(inv) = data
                        .invoices
                        .values_mut()
                        .find(|i| i.order_id == payload.order_id)
                    {
                        inv.status = InvoiceStatus::Voided;
                        result_invoice = Some(inv.clone());
                    }
                    restore_stock_memory(&mut data, payload.order_id);
                }
            }
            other => {
                return Err(AppError::BadRequest(format!(
                    "Tipo de evento de pasarela no soportado: {other}"
                )));
            }
        }

        data.processed_events.insert(payload.event_id.clone());

        Ok(WebhookProcessResult {
            event_id: payload.event_id,
            already_processed: false,
            order_status: next_status,
            invoice: result_invoice,
        })
    }

    async fn list_invoices(&self) -> Result<Vec<Invoice>, AppError> {
        let data = self.data.lock().unwrap();
        let mut invoices: Vec<Invoice> = data.invoices.values().cloned().collect();
        invoices.sort_by_key(|a| std::cmp::Reverse(a.issued_at));
        Ok(invoices)
    }

    async fn get_invoice_detail(&self, invoice_id: Uuid) -> Result<InvoiceDetail, AppError> {
        let data = self.data.lock().unwrap();
        let invoice = data
            .invoices
            .get(&invoice_id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("Factura {invoice_id} no encontrada")))?;
        let items = data
            .order_items
            .get(&invoice.order_id)
            .cloned()
            .unwrap_or_default();
        Ok(InvoiceDetail { invoice, items })
    }
}

fn restore_stock_memory(data: &mut MemoryData, order_id: Uuid) {
    if let Some(items) = data.order_items.get(&order_id).cloned() {
        for item in items {
            if let Some(prod) = data.products.iter_mut().find(|p| p.id == item.product_id) {
                prod.stock += item.quantity;
            }
        }
    }
}

// ============================================================================
// Validation & Helpers
// ============================================================================

pub(crate) fn validate_product_request(req: &CreateProductRequest) -> Result<(), AppError> {
    if req.sku.trim().is_empty() || req.name.trim().is_empty() {
        return Err(AppError::BadRequest(
            "SKU y nombre del producto son obligatorios".to_string(),
        ));
    }
    if req.price_cents < 0 || req.stock < 0 {
        return Err(AppError::BadRequest(
            "Precio y stock deben ser mayores o iguales a cero".to_string(),
        ));
    }
    Ok(())
}

pub(crate) fn validate_and_consolidate_order(req: &CreateOrderRequest) -> Result<Vec<(Uuid, i32)>, AppError> {
    if req.customer_name.trim().is_empty()
        || req.customer_email.trim().is_empty()
        || req.customer_tax_id.trim().is_empty()
    {
        return Err(AppError::BadRequest(
            "Nombre, email e ID fiscal del cliente son obligatorios".to_string(),
        ));
    }
    if req.items.is_empty() {
        return Err(AppError::BadRequest(
            "La orden debe incluir al menos un producto".to_string(),
        ));
    }

    let mut grouped: HashMap<Uuid, i32> = HashMap::new();
    let mut order_of_ids: Vec<Uuid> = Vec::new();
    for item in &req.items {
        if item.quantity <= 0 {
            return Err(AppError::BadRequest(
                "La cantidad de cada producto debe ser mayor a cero".to_string(),
            ));
        }
        if !grouped.contains_key(&item.product_id) {
            order_of_ids.push(item.product_id);
        }
        let entry = grouped.entry(item.product_id).or_insert(0);
        *entry = entry
            .checked_add(item.quantity)
            .ok_or_else(|| AppError::BadRequest("Cantidad total excede limite".to_string()))?;
    }

    Ok(order_of_ids
        .into_iter()
        .map(|id| (id, grouped[&id]))
        .collect())
}

fn map_unique_violation(msg: &'static str) -> impl FnOnce(sqlx::Error) -> AppError {
    move |err| {
        if let sqlx::Error::Database(db_err) = &err
            && db_err.code().as_deref() == Some("23505")
        {
            return AppError::Conflict(msg.to_string());
        }
        AppError::Database(err)
    }
}
