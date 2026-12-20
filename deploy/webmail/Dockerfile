FROM node:22-bookworm-slim AS ui
WORKDIR /build/webmail-ui
COPY webmail-ui/package.json webmail-ui/package-lock.json ./
RUN npm ci
COPY webmail-ui/ ./
RUN npm run build
FROM rust:1.97-bookworm AS rust
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY webmail ./webmail
RUN cargo build --locked --release -p litterkeep-webmail --bin litterkeep-webmail
FROM debian:bookworm-slim
RUN useradd --system --home-dir /nonexistent --shell /usr/sbin/nologin webmail
COPY --from=rust /build/target/release/litterkeep-webmail /usr/local/bin/litterkeep-webmail
COPY --from=ui /build/webmail-ui/dist /srv/webmail
USER webmail
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/litterkeep-webmail"]
