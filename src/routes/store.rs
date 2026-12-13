//! Handlers HTTP de la tienda online, órdenes y descarga de facturas.
//!
//! #PASO-05-CATALOGO-PRODUCTOS
//! #PASO-06-CREAR-ORDEN-Y-STOCK
//! #PASO-08-SESION-CHECKOUT
//! #PASO-11-EMISION-FACTURA-Y-PDF
//! Cada handler recibe `State(state)` (nuestro `AppState` con el repositorio) y los datos
//! extraídos de la URL (`Path`) o del cuerpo (`Json`), y delega la persistencia a `state.repo`.

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{
        CreateOrderRequest, CreateProductRequest, Invoice, InvoiceDetail, OrderDetail,
        PaymentSessionResponse, Product,
    },
    pdf::generate_invoice_pdf,
    state::AppState,
};

pub async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

/// #PASO-05-CATALOGO-PRODUCTOS: GET /api/products
pub async fn list_products(State(state): State<AppState>) -> Result<Json<Vec<Product>>, AppError> {
    tracing::debug!("[#PASO-05-CATALOGO-PRODUCTOS] Listando catalogo de productos");
    let products = state.repo.list_products().await?;
    Ok(Json(products))
}

/// #PASO-05-CATALOGO-PRODUCTOS: POST /api/products
pub async fn create_product(
    State(state): State<AppState>,
    Json(req): Json<CreateProductRequest>,
) -> Result<(StatusCode, Json<Product>), AppError> {
    tracing::info!(sku = %req.sku, name = %req.name, "[#PASO-05-CATALOGO-PRODUCTOS] Creando producto");
    let product = state.repo.create_product(req).await?;
    Ok((StatusCode::CREATED, Json(product)))
}

/// #PASO-06-CREAR-ORDEN-Y-STOCK: GET /api/orders
pub async fn list_orders(State(state): State<AppState>) -> Result<Json<Vec<OrderDetail>>, AppError> {
    tracing::debug!("[#PASO-06-CREAR-ORDEN-Y-STOCK] Listando ordenes");
    let orders = state.repo.list_orders().await?;
    Ok(Json(orders))
}

/// #PASO-06-CREAR-ORDEN-Y-STOCK: POST /api/orders
/// Crea la orden en estado `pending`, reserva stock y calcula subtotal + IVA + total.
pub async fn create_order(
    State(state): State<AppState>,
    Json(req): Json<CreateOrderRequest>,
) -> Result<(StatusCode, Json<OrderDetail>), AppError> {
    tracing::info!(
        customer = %req.customer_name,
        items_count = req.items.len(),
        "[#PASO-06-CREAR-ORDEN-Y-STOCK] Recibida solicitud de nueva orden"
    );
    let detail = state
        .repo
        .create_order(req, state.tax_rate_bps, &state.default_currency)
        .await?;
    tracing::info!(
        order_id = %detail.order.id,
        total_cents = detail.order.total_cents,
        "[#PASO-06-CREAR-ORDEN-Y-STOCK] Orden creada en estado pending"
    );
    Ok((StatusCode::CREATED, Json(detail)))
}

/// #PASO-06-CREAR-ORDEN-Y-STOCK: GET /api/orders/{id}
pub async fn get_order(
    State(state): State<AppState>,
    Path(order_id): Path<Uuid>,
) -> Result<Json<OrderDetail>, AppError> {
    let detail = state.repo.get_order(order_id).await?;
    Ok(Json(detail))
}

/// #PASO-08-SESION-CHECKOUT: POST /api/orders/{id}/checkout
/// Genera un `payment_session_id` simulando el inicio de pago en la pasarela.
pub async fn create_checkout_session(
    State(state): State<AppState>,
    Path(order_id): Path<Uuid>,
) -> Result<Json<PaymentSessionResponse>, AppError> {
    tracing::info!(%order_id, "[#PASO-08-SESION-CHECKOUT] Creando sesion de pago");
    let session = state.repo.create_payment_session(order_id).await?;
    tracing::info!(
        %order_id,
        session_id = %session.payment_session_id,
        "[#PASO-08-SESION-CHECKOUT] Sesion de pasarela asignada"
    );
    Ok(Json(session))
}

/// #PASO-11-EMISION-FACTURA-Y-PDF: GET /api/invoices
pub async fn list_invoices(State(state): State<AppState>) -> Result<Json<Vec<Invoice>>, AppError> {
    let invoices = state.repo.list_invoices().await?;
    Ok(Json(invoices))
}

/// #PASO-11-EMISION-FACTURA-Y-PDF: GET /api/invoices/{id}
pub async fn get_invoice(
    State(state): State<AppState>,
    Path(invoice_id): Path<Uuid>,
) -> Result<Json<InvoiceDetail>, AppError> {
    let detail = state.repo.get_invoice_detail(invoice_id).await?;
    Ok(Json(detail))
}

/// #PASO-11-EMISION-FACTURA-Y-PDF: GET /api/invoices/{id}/pdf
/// Lee la factura + ítems desde la BD, genera el PDF en memoria con `printpdf`
/// y responde con `Content-Type: application/pdf` para descarga inmediata.
pub async fn download_invoice_pdf(
    State(state): State<AppState>,
    Path(invoice_id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    tracing::info!(%invoice_id, "[#PASO-11-EMISION-FACTURA-Y-PDF] Generando PDF de factura");
    let detail = state.repo.get_invoice_detail(invoice_id).await?;
    let filename = format!("{}.pdf", detail.invoice.invoice_number);
    let pdf_bytes = generate_invoice_pdf(&detail)?;
    tracing::info!(
        %invoice_id,
        invoice_number = %detail.invoice.invoice_number,
        bytes = pdf_bytes.len(),
        "[#PASO-11-EMISION-FACTURA-Y-PDF] PDF listo para descarga"
    );

    let content_disposition = HeaderValue::from_str(&format!(
        "attachment; filename=\"{filename}\""
    ))
    .map_err(|e| AppError::Internal(format!("Header invalido: {e}")))?;

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("application/pdf")),
            (header::CONTENT_DISPOSITION, content_disposition),
        ],
        pdf_bytes,
    ))
}
