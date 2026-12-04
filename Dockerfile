FROM rust:1-slim AS build
WORKDIR /app
RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
COPY migrations ./migrations
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=build /app/target/release/analisa-kredit /usr/local/bin/analisa-kredit
COPY web/dist ./web/dist
COPY templates ./templates
ENV RUST_LOG=info
EXPOSE 8080
CMD ["analisa-kredit"]
