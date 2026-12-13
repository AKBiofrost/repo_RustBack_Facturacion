//! Ensamblaje del `Router` HTTP de Axum.
//!
//! #PASO-03-ESTADO-Y-RUTAS
//! Aquí se conectan todas las rutas de la API REST (`/api/...`) con los archivos estáticos
//! del frontend Vue + Vuetify compilado en `./static` (vía `ServeDir::new("static")`).
//! También se añaden capas (`middleware`) globales para CORS y trazado HTTP (`TraceLayer`).

pub mod gateway;
pub mod store;

use axum::{
    Router,
    routing::{get, post},
};
use tower_http::{
    cors::CorsLayer,
    services::ServeDir,
    trace::TraceLayer,
};

use crate::state::AppState;

pub fn build_router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(store::health))
        // #PASO-05-CATALOGO-PRODUCTOS
        .route(
            "/api/products",
            get(store::list_products).post(store::create_product),
        )
        // #PASO-06-CREAR-ORDEN-Y-STOCK
        .route(
            "/api/orders",
            get(store::list_orders).post(store::create_order),
        )
        .route("/api/orders/{id}", get(store::get_order))
        // #PASO-08-SESION-CHECKOUT
        .route(
            "/api/orders/{id}/checkout",
            post(store::create_checkout_session),
        )
        // #PASO-11-EMISION-FACTURA-Y-PDF
        .route("/api/invoices", get(store::list_invoices))
        .route("/api/invoices/{id}", get(store::get_invoice))
        .route("/api/invoices/{id}/pdf", get(store::download_invoice_pdf))
        // #PASO-10-WEBHOOK-E-IDEMPOTENCIA
        .route("/api/webhooks/payment", post(gateway::receive_payment_webhook))
        // #PASO-09-FIRMA-HMAC (Simulador integrado para pruebas sin pasarela externa)
        .route(
            "/api/gateway/simulate",
            post(gateway::simulate_gateway_payment),
        )
        .with_state(state);

    // Si ninguna ruta `/api/...` coincide, sirve el SPA de Vue/Vuetify desde `./static`.
    api.fallback_service(ServeDir::new("static"))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
}
