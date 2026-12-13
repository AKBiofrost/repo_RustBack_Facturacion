# Tienda Tech & Pasarela de Facturas (Rust + Axum + SQLite / PostgreSQL)

Backend en Rust para una tienda online con checkout, procesamiento idempotente de webhooks firmados con **HMAC-SHA256**, cálculo exacto de impuestos (IVA en centavos y puntos base) y generación de facturas en **JSON** y **PDF**.

## Arquitectura

- **Framework Web**: `axum 0.8` + `tokio` + `tower-http`
- **Base de Datos Dual (`sqlx`)**:
  - **SQLite embebido (por defecto en local)**: sin Docker ni servidor externo; crea `tienda_facturas.db` y ejecuta `migrations_sqlite/` automáticamente.
  - **PostgreSQL 16 (producción / Docker)**: se activa automáticamente cuando `DATABASE_URL` comienza por `postgres://` o `postgresql://` y ejecuta `migrations/`.
- **Seguridad de Pasarela**: firma `X-Gateway-Signature: sha256=<hex>` verificada en tiempo constante con `hmac` + `sha2`
- **Idempotencia**: registro único por `gateway_event_id` en `webhook_events` dentro de transacción SQL
- **Facturas PDF**: generación en memoria con `printpdf`
- **Frontend SPA**: **Vue 3 + Vuetify 3** (`frontend/`), compilado con Vite hacia `static/` para servirse directamente desde Axum

## Desarrollo Frontend (Vue 3 + Vuetify 3)

La versión compilada ya está lista en `static/`. Si deseas editar el frontend con recarga en caliente:

```powershell
cd tienda-facturas\frontend
npm install
npm run dev
```

Vite escuchará en `http://localhost:5173` y enviará `/api` y `/health` al backend Rust en `http://127.0.0.1:8080`. Para actualizar el bundle servido por Rust:

```powershell
npm run build
```

## Inicio rápido en local (sin Docker)

No necesitas instalar Docker ni PostgreSQL:

```powershell
cd tienda-facturas
cargo run
```

Si en Windows PowerShell `link.exe` no está en el `PATH`, abre el **Developer Command Prompt for VS** o ejecuta antes:
```bat
call "C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
```

Luego abre `http://127.0.0.1:8080` en tu navegador.

## Ejecución con PostgreSQL / Docker (producción)

```bash
cp .env.example .env
# Edita DATABASE_URL=postgres://postgres:postgres@localhost:5432/tienda_facturas
docker compose up -d --build
```

## Pruebas automatizadas

Incluye pruebas unitarias (impuestos, HMAC, generación PDF) y pruebas HTTP end-to-end contra `MemoryRepository` y contra **SQLite real en memoria** ejecutando `migrations_sqlite/`:

```bash
cargo test
```

## Endpoints principales

| Método | Ruta | Descripción |
|---|---|---|
| `GET` | `/health` | Estado del servicio |
| `GET` | `/api/products` | Lista productos del catálogo |
| `POST` | `/api/products` | Crea un nuevo producto |
| `GET` | `/api/orders` | Lista órdenes con ítems y factura |
| `POST` | `/api/orders` | Crea una orden y reserva stock |
| `GET` | `/api/orders/{id}` | Detalle de orden |
| `POST` | `/api/orders/{id}/checkout` | Crea sesión de pago en la pasarela |
| `POST` | `/api/webhooks/payment` | Recibe webhooks firmados (`X-Gateway-Signature`) |
| `POST` | `/api/gateway/simulate` | Simula un evento de pasarela (`succeeded`, `failed`, `refunded`) |
| `GET` | `/api/invoices` | Lista facturas emitidas |
| `GET` | `/api/invoices/{id}` | Detalle de factura en JSON |
| `GET` | `/api/invoices/{id}/pdf` | Descarga de factura en formato PDF |
"# repo_RustBack_Facturacion" 
"# repo_RustBack_Facturacion" 
"# repo_RustBack_Facturacion" 
