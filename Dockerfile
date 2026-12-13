FROM node:22-alpine AS frontend-builder
WORKDIR /frontend
COPY frontend/package*.json ./
RUN npm ci
COPY frontend ./
RUN npm run build

FROM rust:1.86-bookworm AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock* ./
COPY src ./src
COPY migrations ./migrations
COPY migrations_sqlite ./migrations_sqlite
COPY --from=frontend-builder /static ./static

RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app

COPY --from=builder /app/target/release/tienda-facturas /usr/local/bin/tienda-facturas
COPY --from=builder /app/static ./static

EXPOSE 8080
CMD ["tienda-facturas"]
