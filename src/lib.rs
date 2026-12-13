//! Biblioteca principal (`lib.rs`) del proyecto `tienda-facturas`.
//!
//! #PASO-03-ESTADO-Y-RUTAS
//! Exponer los módulos desde `lib.rs` permite que tanto `src/main.rs` (el binario)
//! como `tests/api_flow.rs` (las pruebas de integración) importen exactamente el mismo código.

pub mod config;
pub mod error;
pub mod models;
pub mod pdf;
pub mod repository;
pub mod repository_sqlite;
pub mod routes;
pub mod security;
pub mod state;
pub mod tax;
