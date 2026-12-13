# Guía de Estudio Paso a Paso (Rust + Vue 3 / Vuetify 3)

Este proyecto está etiquetado con marcadores `#PASO-...` y `#CONCEPTO-...` para que puedas buscarlos en tu editor (`Ctrl + Shift + F` en VS Code) y recorrer el flujo completo de principio a fin.

## Índice de etiquetas `#PASO-`

### Backend en Rust (`src/`)
| Etiqueta | Archivo(s) | Qué explica |
|---|---|---|
| `#PASO-01-ARRANQUE` | [main.rs](src/main.rs), [config.rs](src/config.rs) | Carga `.env`, inicializa `tracing` y lee `Config` |
| `#PASO-02-CONEXION-DB` | [main.rs](src/main.rs), [repository_sqlite.rs](src/repository_sqlite.rs) | Elige PostgreSQL o SQLite según `DATABASE_URL` y corre migraciones |
| `#PASO-03-ESTADO-Y-RUTAS` | [main.rs](src/main.rs), [state.rs](src/state.rs), [lib.rs](src/lib.rs), [routes/mod.rs](src/routes/mod.rs) | Arma `AppState` y conecta las rutas `/api/...` con `static/` |
| `#PASO-04-MODELOS-Y-ERRORES` | [models.rs](src/models.rs), [error.rs](src/error.rs) | Structs JSON, enums de estado y conversión `AppError -> HTTP JSON` |
| `#PASO-05-CATALOGO-PRODUCTOS` | [routes/store.rs](src/routes/store.rs) | `GET/POST /api/products` |
| `#PASO-06-CREAR-ORDEN-Y-STOCK` | [routes/store.rs](src/routes/store.rs), [repository.rs](src/repository.rs), [repository_sqlite.rs](src/repository_sqlite.rs) | Crea orden `pending` y reserva stock dentro de una transacción SQL |
| `#PASO-07-CALCULO-IMPUESTOS` | [tax.rs](src/tax.rs) | Cálculo exacto de subtotal, IVA en puntos base y total en centavos |
| `#PASO-08-SESION-CHECKOUT` | [routes/store.rs](src/routes/store.rs) | Genera `payment_session_id` en `POST /api/orders/{id}/checkout` |
| `#PASO-09-FIRMA-HMAC` | [security.rs](src/security.rs), [routes/gateway.rs](src/routes/gateway.rs) | Firma `sha256=<hex>` y verificación en tiempo constante |
| `#PASO-10-WEBHOOK-E-IDEMPOTENCIA` | [routes/gateway.rs](src/routes/gateway.rs), [repository.rs](src/repository.rs), [repository_sqlite.rs](src/repository_sqlite.rs) | Registro en `webhook_events` con `ON CONFLICT DO NOTHING` para evitar duplicados |
| `#PASO-11-EMISION-FACTURA-Y-PDF` | [pdf.rs](src/pdf.rs), [routes/store.rs](src/routes/store.rs), [repository.rs](src/repository.rs), [repository_sqlite.rs](src/repository_sqlite.rs) | Folio secuencial `INV-YYYY-XXXXXX` y generación de PDF A4 en memoria |
| `#PASO-12-REEMBOLSO-Y-ANULACION` | [repository.rs](src/repository.rs), [repository_sqlite.rs](src/repository_sqlite.rs) | Cambia orden a `refunded`, anula factura (`voided`) y devuelve stock |

### Frontend en Vue 3 + Vuetify 3 (`frontend/src/`)
| Etiqueta | Archivo | Qué explica |
|---|---|---|
| `#PASO-13-VUE-ARRANQUE-Y-TEMA` | [frontend/src/main.js](frontend/src/main.js), [frontend/src/App.vue](frontend/src/App.vue) | Carga Vuetify 3, `@mdi/font` y alternancia tema oscuro/claro |
| `#PASO-14-VUE-CLIENTE-HTTP` | [frontend/src/api.js](frontend/src/api.js) | Wrapper `fetch`, logs de red y formateo de centavos/fechas |
| `#PASO-15-VUE-CATALOGO-Y-CARRITO` | [frontend/src/App.vue](frontend/src/App.vue) | Carga catálogo, filtro reactivo y manejo del carrito |
| `#PASO-16-VUE-CHECKOUT-Y-PASARELA` | [frontend/src/App.vue](frontend/src/App.vue) | Flujo completo orden -> checkout -> simulación HMAC -> idempotencia |
| `#PASO-17-VUE-ORDENES-Y-FACTURAS` | [frontend/src/App.vue](frontend/src/App.vue) | Listado de órdenes, tabla de facturas, visor JSON y descarga PDF |

## Etiquetas conceptuales (`#CONCEPTO-`)
- `#CONCEPTO-TRAIT-REPOSITORIO`: cómo `Arc<dyn StoreRepository>` permite cambiar entre PostgreSQL, SQLite y memoria sin tocar los handlers.
- `#CONCEPTO-TRANSACCION-SQL`: cómo `pool.begin()` + `tx.commit()` aseguran atomicidad (todo o nada).
- `#CONCEPTO-ARITMETICA-CENTAVOS`: por qué usamos `i64` en centavos en lugar de `f64` para dinero.
- `#CONCEPTO-TIEMPO-CONSTANTE-HMAC`: cómo evitar ataques de temporización al validar webhooks.
- `#CONCEPTO-REACTIVIDAD-VUE`: uso práctico de `ref`, `reactive`, `computed`, `watch` y `onMounted`.

## Cómo ver los logs paso a paso en vivo

1. **Terminal del backend Rust** (logs con prefijo `[#PASO-...]`):
   ```powershell
   cd c:\Users\DELL\Work_Documents\En_Proceso\Rust\tienda-facturas
   $env:RUST_LOG="tienda_facturas=debug,tower_http=info"
   .\target\debug\tienda-facturas.exe
   ```
2. **Consola del navegador (F12 -> Console)**:
   Abre `http://127.0.0.1:8080` y verás cada paso del frontend con `[#PASO-13-...]` a `[#PASO-17-...]`.
