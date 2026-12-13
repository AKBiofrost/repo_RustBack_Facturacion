use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::str::FromStr;
use tienda_facturas::{
    models::{GatewayWebhookPayload, OrderDetail, OrderStatus, Product, WebhookProcessResult},
    repository::MemoryRepository,
    repository_sqlite::SqliteRepository,
    routes::build_router,
    security::sign_payload,
    state::AppState,
};
use tower::ServiceExt;

const TEST_SECRET: &str = "whsec_integration_test_secret";

async fn run_full_flow(app: axum::Router, expected_seed_count: usize, initial_stock: i32) {
    // 1. List products
    let res = app
        .clone()
        .oneshot(Request::get("/api/products").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let products: Vec<Product> = serde_json::from_slice(&body).unwrap();
    assert_eq!(products.len(), expected_seed_count);
    let first = &products[0];
    assert_eq!(first.stock, initial_stock);

    // 2. Create order for 2 units of first product
    let order_req = json!({
        "customer_name": "Carlos Ruiz",
        "customer_email": "carlos@empresa.com",
        "customer_tax_id": "RUC-900101-AB",
        "items": [
            { "product_id": first.id, "quantity": 2 }
        ]
    });

    let res = app
        .clone()
        .oneshot(
            Request::post("/api/orders")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(order_req.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let order_detail: OrderDetail =
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(order_detail.order.status, OrderStatus::Pending);
    assert_eq!(order_detail.order.subtotal_cents, 17998);
    assert_eq!(order_detail.order.tax_cents, 2880);
    assert_eq!(order_detail.order.total_cents, 20878);

    // Verify stock was reserved
    let res = app
        .clone()
        .oneshot(Request::get("/api/products").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let products_after: Vec<Product> =
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(products_after[0].stock, initial_stock - 2);

    // 3. Create payment session
    let res = app
        .clone()
        .oneshot(
            Request::post(format!("/api/orders/{}/checkout", order_detail.order.id))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 4. Reject webhook with invalid HMAC signature
    let webhook_payload = GatewayWebhookPayload {
        event_id: "evt_fixed_001".to_string(),
        event_type: "payment.succeeded".to_string(),
        order_id: order_detail.order.id,
        payment_reference: "pay_ref_001".to_string(),
        amount_cents: order_detail.order.total_cents,
        currency: "USD".to_string(),
    };
    let webhook_bytes = serde_json::to_vec(&webhook_payload).unwrap();

    let res = app
        .clone()
        .oneshot(
            Request::post("/api/webhooks/payment")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-gateway-signature", "sha256=deadbeef")
                .body(Body::from(webhook_bytes.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // 5. Accept valid signed webhook and issue invoice
    let sig = sign_payload(TEST_SECRET, &webhook_bytes);
    let res = app
        .clone()
        .oneshot(
            Request::post("/api/webhooks/payment")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-gateway-signature", sig.clone())
                .body(Body::from(webhook_bytes.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let wh_result: WebhookProcessResult =
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(!wh_result.already_processed);
    assert_eq!(wh_result.order_status, OrderStatus::Paid);
    let invoice = wh_result.invoice.expect("Debe emitirse factura");
    assert!(invoice.invoice_number.starts_with("INV-"));

    // 6. Replay exact same event_id -> idempotent response
    let res = app
        .clone()
        .oneshot(
            Request::post("/api/webhooks/payment")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-gateway-signature", sig)
                .body(Body::from(webhook_bytes))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let replay_result: WebhookProcessResult =
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(replay_result.already_processed);
    assert_eq!(
        replay_result.invoice.unwrap().invoice_number,
        invoice.invoice_number
    );

    // 7. Download PDF invoice
    let res = app
        .clone()
        .oneshot(
            Request::get(format!("/api/invoices/{}/pdf", invoice.id))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        res.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/pdf"
    );
    let pdf_bytes = res.into_body().collect().await.unwrap().to_bytes();
    assert!(pdf_bytes.starts_with(b"%PDF-"));

    // 8. Simulate refund -> voids invoice and restores stock
    let refund_req = json!({
        "order_id": order_detail.order.id,
        "outcome": "refunded"
    });
    let res = app
        .clone()
        .oneshot(
            Request::post("/api/gateway/simulate")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(refund_req.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let refund_json: Value =
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(refund_json["result"]["order_status"], "refunded");
    assert_eq!(refund_json["result"]["invoice"]["status"], "voided");

    // Verify stock was restored
    let res = app
        .oneshot(Request::get("/api/products").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let products_restored: Vec<Product> =
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(products_restored[0].stock, initial_stock);
}

#[tokio::test]
async fn full_flow_with_memory_repository() {
    let repo = Arc::new(MemoryRepository::with_seed_products());
    let state = AppState::new(repo, TEST_SECRET.to_string(), 1600, "USD".to_string());
    run_full_flow(build_router(state), 2, 10).await;
}

#[tokio::test]
async fn full_flow_with_real_sqlite_migrations() {
    let opts = SqliteConnectOptions::from_str("sqlite::memory:")
        .unwrap()
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await
        .unwrap();

    sqlx::migrate!("./migrations_sqlite")
        .run(&pool)
        .await
        .unwrap();

    let repo = Arc::new(SqliteRepository::new(pool));
    let state = AppState::new(repo, TEST_SECRET.to_string(), 1600, "USD".to_string());
    run_full_flow(build_router(state), 6, 25).await;
}
