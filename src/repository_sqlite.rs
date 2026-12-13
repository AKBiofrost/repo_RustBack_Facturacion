//! Repositorio SQLite embebido (SQLx).
//!
//! #PASO-02-CONEXION-DB
//! #CONCEPTO-TRAIT-REPOSITORIO
//! Implementa `StoreRepository` usando SQLite (`tienda_facturas.db`).
//! Permite correr todo el proyecto localmente sin Docker ni servidor PostgreSQL externo.

use async_trait::async_trait;
use chrono::{DateTime, Datelike, Utc};
use serde_json::Value;
use sqlx::{FromRow, SqlitePool};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{
        CreateOrderRequest, CreateProductRequest, GatewayWebhookPayload, Invoice, InvoiceDetail,
        InvoiceStatus, Order, OrderDetail, OrderItem, OrderStatus, PaymentSessionResponse, Product,
        WebhookProcessResult,
    },
    repository::{StoreRepository, validate_and_consolidate_order, validate_product_request},
    tax::{calculate_line_total, calculate_totals},
};

#[derive(Clone)]
pub struct SqliteRepository {
    pool: SqlitePool,
}

impl SqliteRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(FromRow)]
struct SqliteProductRow {
    id: String,
    sku: String,
    name: String,
    description: String,
    price_cents: i64,
    stock: i32,
    currency: String,
    created_at: String,
}

impl TryFrom<SqliteProductRow> for Product {
    type Error = AppError;

    fn try_from(r: SqliteProductRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: parse_uuid(&r.id)?,
            sku: r.sku,
            name: r.name,
            description: r.description,
            price_cents: r.price_cents,
            stock: r.stock,
            currency: r.currency,
            created_at: parse_dt(&r.created_at)?,
        })
    }
}

#[derive(FromRow)]
struct SqliteOrderRow {
    id: String,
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
    created_at: String,
    updated_at: String,
}

impl TryFrom<SqliteOrderRow> for Order {
    type Error = AppError;

    fn try_from(r: SqliteOrderRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: parse_uuid(&r.id)?,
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
            created_at: parse_dt(&r.created_at)?,
            updated_at: parse_dt(&r.updated_at)?,
        })
    }
}

#[derive(FromRow)]
struct SqliteOrderItemRow {
    id: String,
    order_id: String,
    product_id: String,
    product_name: String,
    unit_price_cents: i64,
    quantity: i32,
    line_total_cents: i64,
}

impl TryFrom<SqliteOrderItemRow> for OrderItem {
    type Error = AppError;

    fn try_from(r: SqliteOrderItemRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: parse_uuid(&r.id)?,
            order_id: parse_uuid(&r.order_id)?,
            product_id: parse_uuid(&r.product_id)?,
            product_name: r.product_name,
            unit_price_cents: r.unit_price_cents,
            quantity: r.quantity,
            line_total_cents: r.line_total_cents,
        })
    }
}

#[derive(FromRow)]
struct SqliteInvoiceRow {
    id: String,
    invoice_number: String,
    order_id: String,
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
    issued_at: String,
}

impl TryFrom<SqliteInvoiceRow> for Invoice {
    type Error = AppError;

    fn try_from(r: SqliteInvoiceRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: parse_uuid(&r.id)?,
            invoice_number: r.invoice_number,
            order_id: parse_uuid(&r.order_id)?,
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
            issued_at: parse_dt(&r.issued_at)?,
        })
    }
}

#[async_trait]
impl StoreRepository for SqliteRepository {
    async fn list_products(&self) -> Result<Vec<Product>, AppError> {
        let rows = sqlx::query_as::<_, SqliteProductRow>(
            "SELECT id, sku, name, description, price_cents, stock, currency, created_at
             FROM products
             ORDER BY created_at ASC, name ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(Product::try_from).collect()
    }

    async fn create_product(&self, req: CreateProductRequest) -> Result<Product, AppError> {
        validate_product_request(&req)?;
        let id = Uuid::new_v4().to_string();
        let currency = req.currency.unwrap_or_else(|| "USD".to_string());
        let now = Utc::now().to_rfc3339();

        let row = sqlx::query_as::<_, SqliteProductRow>(
            "INSERT INTO products (id, sku, name, description, price_cents, stock, currency, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             RETURNING id, sku, name, description, price_cents, stock, currency, created_at",
        )
        .bind(&id)
        .bind(req.sku.trim())
        .bind(req.name.trim())
        .bind(req.description.trim())
        .bind(req.price_cents)
        .bind(req.stock)
        .bind(currency.trim())
        .bind(&now)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlite_unique("Ya existe un producto con ese SKU"))?;

        Product::try_from(row)
    }

    async fn create_order(
        &self,
        req: CreateOrderRequest,
        tax_rate_bps: i32,
        default_currency: &str,
    ) -> Result<OrderDetail, AppError> {
        // #PASO-06-CREAR-ORDEN-Y-STOCK
        // #CONCEPTO-TRANSACCION-SQL
        // Validamos y agrupamos productos repetidos, luego abrimos transacción SQLite.
        let consolidated = validate_and_consolidate_order(&req)?;
        let mut tx = self.pool.begin().await?;
        tracing::debug!("[#PASO-06-CREAR-ORDEN-Y-STOCK] Transaccion SQLite iniciada para crear orden");

        let order_id = Uuid::new_v4();
        let order_id_str = order_id.to_string();
        let mut order_items = Vec::with_capacity(consolidated.len());
        let mut line_totals = Vec::with_capacity(consolidated.len());
        let mut order_currency = default_currency.to_string();

        for (idx, (product_id, quantity)) in consolidated.into_iter().enumerate() {
            let prod_id_str = product_id.to_string();
            let product = sqlx::query_as::<_, SqliteProductRow>(
                "SELECT id, sku, name, description, price_cents, stock, currency, created_at
                 FROM products
                 WHERE id = ?1",
            )
            .bind(&prod_id_str)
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

            let updated = sqlx::query(
                "UPDATE products SET stock = stock - ?1 WHERE id = ?2 AND stock >= ?1",
            )
            .bind(quantity)
            .bind(&prod_id_str)
            .execute(&mut *tx)
            .await?;

            if updated.rows_affected() == 0 {
                return Err(AppError::Conflict(format!(
                    "Stock insuficiente para '{}'",
                    product.name
                )));
            }
            tracing::debug!(
                product = %product.name,
                qty = quantity,
                "[#PASO-06-CREAR-ORDEN-Y-STOCK] Stock reservado en SQLite"
            );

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
        let now = Utc::now().to_rfc3339();

        let order_row = sqlx::query_as::<_, SqliteOrderRow>(
            "INSERT INTO orders (
                id, customer_name, customer_email, customer_tax_id,
                status, currency, subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                created_at, updated_at
             )
             VALUES (?1, ?2, ?3, ?4, 'pending', ?5, ?6, ?7, ?8, ?9, ?10, ?10)
             RETURNING id, customer_name, customer_email, customer_tax_id, status, currency,
                       subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                       payment_session_id, created_at, updated_at",
        )
        .bind(&order_id_str)
        .bind(req.customer_name.trim())
        .bind(req.customer_email.trim())
        .bind(req.customer_tax_id.trim())
        .bind(&order_currency)
        .bind(totals.subtotal_cents)
        .bind(totals.tax_rate_bps)
        .bind(totals.tax_cents)
        .bind(totals.total_cents)
        .bind(&now)
        .fetch_one(&mut *tx)
        .await?;

        for item in &order_items {
            sqlx::query(
                "INSERT INTO order_items (
                    id, order_id, product_id, product_name, unit_price_cents, quantity, line_total_cents
                 )
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )
            .bind(item.id.to_string())
            .bind(&order_id_str)
            .bind(item.product_id.to_string())
            .bind(&item.product_name)
            .bind(item.unit_price_cents)
            .bind(item.quantity)
            .bind(item.line_total_cents)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;

        Ok(OrderDetail {
            order: Order::try_from(order_row)?,
            items: order_items,
            invoice: None,
        })
    }

    async fn list_orders(&self) -> Result<Vec<OrderDetail>, AppError> {
        let order_rows = sqlx::query_as::<_, SqliteOrderRow>(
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
            let order = Order::try_from(order_row)?;
            details.push(self.load_order_detail(order).await?);
        }
        Ok(details)
    }

    async fn get_order(&self, order_id: Uuid) -> Result<OrderDetail, AppError> {
        let order_row = sqlx::query_as::<_, SqliteOrderRow>(
            "SELECT id, customer_name, customer_email, customer_tax_id, status, currency,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                    payment_session_id, created_at, updated_at
             FROM orders
             WHERE id = ?1",
        )
        .bind(order_id.to_string())
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Orden {order_id} no encontrada")))?;

        self.load_order_detail(Order::try_from(order_row)?).await
    }

    async fn create_payment_session(
        &self,
        order_id: Uuid,
    ) -> Result<PaymentSessionResponse, AppError> {
        let mut tx = self.pool.begin().await?;
        let order_id_str = order_id.to_string();

        let row = sqlx::query_as::<_, SqliteOrderRow>(
            "SELECT id, customer_name, customer_email, customer_tax_id, status, currency,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                    payment_session_id, created_at, updated_at
             FROM orders
             WHERE id = ?1",
        )
        .bind(&order_id_str)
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
        let now = Utc::now().to_rfc3339();

        sqlx::query("UPDATE orders SET payment_session_id = ?1, updated_at = ?2 WHERE id = ?3")
            .bind(&session_id)
            .bind(&now)
            .bind(&order_id_str)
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
        // Insertamos el `gateway_event_id` en `webhook_events` con `ON CONFLICT DO NOTHING`.
        // Si ya existía (`inserted_event.is_none()`), devolvemos el estado actual sin repetir cobros/facturas.
        let mut tx = self.pool.begin().await?;
        let now = Utc::now().to_rfc3339();
        let order_id_str = payload.order_id.to_string();
        let payload_json = serde_json::to_string(&raw_payload)
            .map_err(|e| AppError::Internal(format!("Error serializando payload: {e}")))?;

        let inserted_event = sqlx::query_scalar::<_, String>(
            "INSERT INTO webhook_events (id, gateway_event_id, event_type, payload, signature_valid, processed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (gateway_event_id) DO NOTHING
             RETURNING id",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(&payload.event_id)
        .bind(&payload.event_type)
        .bind(&payload_json)
        .bind(i32::from(signature_valid))
        .bind(&now)
        .fetch_optional(&mut *tx)
        .await?;

        let order_row = sqlx::query_as::<_, SqliteOrderRow>(
            "SELECT id, customer_name, customer_email, customer_tax_id, status, currency,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                    payment_session_id, created_at, updated_at
             FROM orders
             WHERE id = ?1",
        )
        .bind(&order_id_str)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Orden {} no encontrada", payload.order_id)))?;

        if inserted_event.is_none() {
            tracing::warn!(
                event_id = %payload.event_id,
                order_id = %payload.order_id,
                "[#PASO-10-WEBHOOK-E-IDEMPOTENCIA] Evento duplicado detectado en SQLite; devolviendo resultado idempotente"
            );
            let invoice = sqlx::query_as::<_, SqliteInvoiceRow>(
                "SELECT id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                        subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                        payment_reference, issued_at
                 FROM invoices
                 WHERE order_id = ?1",
            )
            .bind(&order_id_str)
            .fetch_optional(&mut *tx)
            .await?
            .map(Invoice::try_from)
            .transpose()?;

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
                    // Cambiamos la orden a `paid`, incrementamos `invoice_sequence` e insertamos la factura.
                    next_status = OrderStatus::Paid;
                    sqlx::query("UPDATE orders SET status = 'paid', updated_at = ?1 WHERE id = ?2")
                        .bind(&now)
                        .bind(&order_id_str)
                        .execute(&mut *tx)
                        .await?;

                    let seq: i64 = sqlx::query_scalar(
                        "UPDATE invoice_sequence SET last_val = last_val + 1 WHERE id = 1 RETURNING last_val",
                    )
                    .fetch_one(&mut *tx)
                    .await?;
                    let invoice_number = format!("INV-{}-{seq:06}", Utc::now().year());
                    tracing::info!(
                        %invoice_number,
                        order_id = %order_id_str,
                        "[#PASO-11-EMISION-FACTURA-Y-PDF] Factura generada y guardada en SQLite"
                    );

                    let inv_row = sqlx::query_as::<_, SqliteInvoiceRow>(
                        "INSERT INTO invoices (
                            id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                            subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                            payment_reference, issued_at
                         )
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'issued', ?12, ?13)
                         ON CONFLICT (order_id) DO UPDATE SET order_id = excluded.order_id
                         RETURNING id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                                   subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                                   payment_reference, issued_at",
                    )
                    .bind(Uuid::new_v4().to_string())
                    .bind(&invoice_number)
                    .bind(&order_id_str)
                    .bind(&order_row.customer_name)
                    .bind(&order_row.customer_email)
                    .bind(&order_row.customer_tax_id)
                    .bind(order_row.subtotal_cents)
                    .bind(order_row.tax_rate_bps)
                    .bind(order_row.tax_cents)
                    .bind(order_row.total_cents)
                    .bind(&order_row.currency)
                    .bind(&payload.payment_reference)
                    .bind(&now)
                    .fetch_one(&mut *tx)
                    .await?;

                    invoice = Some(Invoice::try_from(inv_row)?);
                } else {
                    invoice = sqlx::query_as::<_, SqliteInvoiceRow>(
                        "SELECT id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                                subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                                payment_reference, issued_at
                         FROM invoices WHERE order_id = ?1",
                    )
                    .bind(&order_id_str)
                    .fetch_optional(&mut *tx)
                    .await?
                    .map(Invoice::try_from)
                    .transpose()?;
                }
            }
            "payment.failed" => {
                if current_status == OrderStatus::Pending {
                    next_status = OrderStatus::Failed;
                    tracing::info!(order_id = %order_id_str, "[#PASO-10-WEBHOOK-E-IDEMPOTENCIA] Pago fallido: restaurando stock en SQLite");
                    sqlx::query("UPDATE orders SET status = 'failed', updated_at = ?1 WHERE id = ?2")
                        .bind(&now)
                        .bind(&order_id_str)
                        .execute(&mut *tx)
                        .await?;

                    restore_order_stock_sqlite(&mut tx, &order_id_str).await?;
                }
            }
            "payment.refunded" => {
                // #PASO-12-REEMBOLSO-Y-ANULACION
                // Orden pasa a `refunded`, factura pasa a `voided` y se devuelve el stock.
                if current_status == OrderStatus::Paid {
                    next_status = OrderStatus::Refunded;
                    tracing::info!(order_id = %order_id_str, "[#PASO-12-REEMBOLSO-Y-ANULACION] Reembolso procesado: anulando factura y restaurando stock en SQLite");
                    sqlx::query(
                        "UPDATE orders SET status = 'refunded', updated_at = ?1 WHERE id = ?2",
                    )
                    .bind(&now)
                    .bind(&order_id_str)
                    .execute(&mut *tx)
                    .await?;

                    invoice = sqlx::query_as::<_, SqliteInvoiceRow>(
                        "UPDATE invoices SET status = 'voided'
                         WHERE order_id = ?1
                         RETURNING id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                                   subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                                   payment_reference, issued_at",
                    )
                    .bind(&order_id_str)
                    .fetch_optional(&mut *tx)
                    .await?
                    .map(Invoice::try_from)
                    .transpose()?;

                    restore_order_stock_sqlite(&mut tx, &order_id_str).await?;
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
        let rows = sqlx::query_as::<_, SqliteInvoiceRow>(
            "SELECT id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                    payment_reference, issued_at
             FROM invoices
             ORDER BY issued_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(Invoice::try_from).collect()
    }

    async fn get_invoice_detail(&self, invoice_id: Uuid) -> Result<InvoiceDetail, AppError> {
        let inv_row = sqlx::query_as::<_, SqliteInvoiceRow>(
            "SELECT id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                    payment_reference, issued_at
             FROM invoices
             WHERE id = ?1",
        )
        .bind(invoice_id.to_string())
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Factura {invoice_id} no encontrada")))?;

        let items = sqlx::query_as::<_, SqliteOrderItemRow>(
            "SELECT id, order_id, product_id, product_name, unit_price_cents, quantity, line_total_cents
             FROM order_items
             WHERE order_id = ?1",
        )
        .bind(&inv_row.order_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(InvoiceDetail {
            invoice: Invoice::try_from(inv_row)?,
            items: items
                .into_iter()
                .map(OrderItem::try_from)
                .collect::<Result<Vec<_>, _>>()?,
        })
    }
}

impl SqliteRepository {
    async fn load_order_detail(&self, order: Order) -> Result<OrderDetail, AppError> {
        let order_id_str = order.id.to_string();
        let item_rows = sqlx::query_as::<_, SqliteOrderItemRow>(
            "SELECT id, order_id, product_id, product_name, unit_price_cents, quantity, line_total_cents
             FROM order_items
             WHERE order_id = ?1",
        )
        .bind(&order_id_str)
        .fetch_all(&self.pool)
        .await?;

        let invoice_row = sqlx::query_as::<_, SqliteInvoiceRow>(
            "SELECT id, invoice_number, order_id, customer_name, customer_email, customer_tax_id,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents, currency, status,
                    payment_reference, issued_at
             FROM invoices
             WHERE order_id = ?1",
        )
        .bind(&order_id_str)
        .fetch_optional(&self.pool)
        .await?;

        Ok(OrderDetail {
            order,
            items: item_rows
                .into_iter()
                .map(OrderItem::try_from)
                .collect::<Result<Vec<_>, _>>()?,
            invoice: invoice_row.map(Invoice::try_from).transpose()?,
        })
    }
}

async fn restore_order_stock_sqlite(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    order_id_str: &str,
) -> Result<(), AppError> {
    let items = sqlx::query_as::<_, SqliteOrderItemRow>(
        "SELECT id, order_id, product_id, product_name, unit_price_cents, quantity, line_total_cents
         FROM order_items WHERE order_id = ?1",
    )
    .bind(order_id_str)
    .fetch_all(&mut **tx)
    .await?;

    for item in items {
        sqlx::query("UPDATE products SET stock = stock + ?1 WHERE id = ?2")
            .bind(item.quantity)
            .bind(&item.product_id)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

fn parse_uuid(s: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(s).map_err(|e| AppError::Internal(format!("UUID invalido en SQLite: {e}")))
}

fn parse_dt(s: &str) -> Result<DateTime<Utc>, AppError> {
    DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|e| AppError::Internal(format!("Fecha invalida en SQLite: {e}")))
}

fn map_sqlite_unique(msg: &'static str) -> impl FnOnce(sqlx::Error) -> AppError {
    move |err| {
        if let sqlx::Error::Database(db_err) = &err
            && matches!(db_err.code().as_deref(), Some("2067") | Some("1555"))
        {
            return AppError::Conflict(msg.to_string());
        }
        AppError::Database(err)
    }
}
