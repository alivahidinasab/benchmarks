# BIN=default: `cargo build --release`. BIN=tuned: see the head of src/bin/tuned.rs.
FROM rust:1-slim-trixie AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
ARG BIN=default
ARG PROFILE=release
ARG RUSTFLAGS=""
ARG CARGO_ARGS=""
RUN rustc --version && RUSTFLAGS="$RUSTFLAGS" cargo build --profile "$PROFILE" --bin "$BIN" $CARGO_ARGS && cp "target/$PROFILE/$BIN" /claims

FROM debian:trixie-slim
COPY --from=build /claims /usr/local/bin/claims
EXPOSE 8080
CMD ["claims"]
