//! Punto de entrada principal del backend en Rust.
//!
//! #PASO-01-ARRANQUE
//! Aquí comienza la ejecución cuando corres `cargo run` o `tienda-facturas.exe`.
//! El orden de arranque es:
//! 1. Cargar variables de entorno desde `.env` (si existe).
//! 2. Inicializar el sistema de logs (`tracing`) para ver cada paso en consola.
//! 3. Leer y validar la configuración (`Config::from_env`).
//! 4. Conectar la base de datos (PostgreSQL o SQLite según `DATABASE_URL`) y ejecutar migraciones.
//! 5. Construir el estado compartido (`AppState`) y el router HTTP de Axum (`build_router`).
//! 6. Levantar el servidor TCP y esperar peticiones asíncronas con Tokio.

use std::{net::SocketAddr, str::FromStr, sync::Arc};

use sqlx::{
    postgres::PgPoolOptions,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use tienda_facturas::{
    config::Config,
    repository::{PgRepository, StoreRepository},
    repository_sqlite::SqliteRepository,
    routes::build_router,
    state::AppState,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() {
    // Cargamos el archivo `.env` si está presente en el directorio actual.
    // `.ok()` evita que falle si estamos en producción usando variables del sistema operativo.
    dotenvy::dotenv().ok();

    // Inicializamos `tracing` para imprimir logs estructurados en consola.
    // Puedes controlar el nivel con RUST_LOG=tienda_facturas=debug,tower_http=debug
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "tienda_facturas=debug,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("[#PASO-01-ARRANQUE] Iniciando backend tienda-facturas...");

    let config = Config::from_env().unwrap_or_else(|err| {
        tracing::error!("[#PASO-01-ARRANQUE] Error de configuracion: {err}. Revisa .env.example");
        std::process::exit(1);
    });

    tracing::info!(
        host = %config.host,
        port = config.port,
        tax_rate_bps = config.tax_rate_bps,
        currency = %config.currency,
        "[#PASO-01-ARRANQUE] Configuracion cargada correctamente"
    );

    // #PASO-02-CONEXION-DB
    // #CONCEPTO-TRAIT-REPOSITORIO
    // Elegimos en tiempo de ejecución qué implementación concreta de `StoreRepository` usar.
    // El resto de la aplicación (rutas, lógica, PDF) solo conoce el trait `dyn StoreRepository`.
    let repo: Arc<dyn StoreRepository> = if config.database_url.starts_with("postgres://")
        || config.database_url.starts_with("postgresql://")
    {
        tracing::info!("[#PASO-02-CONEXION-DB] Detectado PostgreSQL; abriendo pool de conexiones...");
        let pool = PgPoolOptions::new()
            .max_connections(10)
            .connect(&config.database_url)
            .await
            .unwrap_or_else(|err| {
                tracing::error!("[#PASO-02-CONEXION-DB] No se pudo conectar a PostgreSQL: {err}");
                std::process::exit(1);
            });

        tracing::info!("[#PASO-02-CONEXION-DB] Ejecutando migraciones SQLx en ./migrations (PostgreSQL)...");
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .unwrap_or_else(|err| {
                tracing::error!("[#PASO-02-CONEXION-DB] Error al ejecutar migraciones PostgreSQL: {err}");
                std::process::exit(1);
            });

        tracing::info!("[#PASO-02-CONEXION-DB] PostgreSQL listo.");
        Arc::new(PgRepository::new(pool))
    } else {
        tracing::info!(
            database_url = %config.database_url,
            "[#PASO-02-CONEXION-DB] Detectado SQLite embebido; abriendo archivo/BD..."
        );
        let connect_opts = SqliteConnectOptions::from_str(&config.database_url)
            .unwrap_or_else(|err| {
                tracing::error!("[#PASO-02-CONEXION-DB] DATABASE_URL SQLite invalida: {err}");
                std::process::exit(1);
            })
            // Crea el archivo `.db` si no existe y activa llaves foráneas en SQLite.
            .create_if_missing(true)
            .foreign_keys(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(connect_opts)
            .await
            .unwrap_or_else(|err| {
                tracing::error!("[#PASO-02-CONEXION-DB] No se pudo abrir SQLite: {err}");
                std::process::exit(1);
            });

        tracing::info!("[#PASO-02-CONEXION-DB] Ejecutando migraciones SQLx en ./migrations_sqlite (SQLite)...");
        sqlx::migrate!("./migrations_sqlite")
            .run(&pool)
            .await
            .unwrap_or_else(|err| {
                tracing::error!("[#PASO-02-CONEXION-DB] Error al ejecutar migraciones SQLite: {err}");
                std::process::exit(1);
            });

        tracing::info!("[#PASO-02-CONEXION-DB] SQLite listo.");
        Arc::new(SqliteRepository::new(pool))
    };

    // #PASO-03-ESTADO-Y-RUTAS
    // Creamos el estado compartido que Axum clonará de forma barata (gracias a `Arc`) para cada petición.
    let state = AppState::new(
        repo,
        config.webhook_secret,
        config.tax_rate_bps,
        config.currency,
    );

    let app = build_router(state);
    let addr: SocketAddr = format!("{}:{}", config.host, config.port)
        .parse()
        .expect("HOST:PORT invalido");

    tracing::info!("[#PASO-03-ESTADO-Y-RUTAS] Servidor HTTP escuchando en http://{addr}");
    tracing::info!("[#PASO-03-ESTADO-Y-RUTAS] Abre http://{addr} en tu navegador para ver el frontend Vue + Vuetify");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("No se pudo enlazar el puerto");

    axum::serve(listener, app)
        .await
        .expect("Error ejecutando el servidor HTTP");
}
