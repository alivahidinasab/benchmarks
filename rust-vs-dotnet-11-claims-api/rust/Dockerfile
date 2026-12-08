# Rust, release build (axum + tokio + sqlx)
FROM rust:1-slim-trixie AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
ARG FEATURES=""
RUN cargo build --release --features "$FEATURES"

FROM debian:trixie-slim
COPY --from=build /src/target/release/claims /usr/local/bin/claims
EXPOSE 8080
CMD ["claims"]
