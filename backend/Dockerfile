# syntax=docker/dockerfile:1
FROM rust:1.93.1-bookworm AS pdf-tools
RUN cargo install ironpress --version 1.7.0 --locked

FROM rust:1.93.1-bookworm AS development
RUN apt-get update \
    && apt-get install -y --no-install-recommends libicu-dev libssl-dev pkg-config \
    && rm -rf /var/lib/apt/lists/*
ENV RUST_ICU_MAJOR_VERSION_NUMBER=72
COPY --from=pdf-tools /usr/local/cargo/bin/ironpress /usr/local/bin/ironpress
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src \
    && printf 'fn main() {}\n' > src/main.rs \
    && cargo fetch --locked
COPY build.rs ./
COPY migrations ./migrations
COPY src ./src
COPY tests ./tests
COPY assets ./assets
EXPOSE 3000
CMD ["cargo", "run", "--locked"]

FROM development AS builder
RUN cargo build --locked --release

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl libicu72 libssl3 \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/backend /app/backend
COPY --from=pdf-tools /usr/local/cargo/bin/ironpress /usr/local/bin/ironpress
ENV BACKEND_HOST=0.0.0.0 BACKEND_PORT=3000
USER 65532:65532
EXPOSE 3000
CMD ["/app/backend"]
