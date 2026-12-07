# Native Rust deployment following the Standards container pattern.
FROM rust:1.100-slim-bookworm AS build
WORKDIR /app
COPY server ./server
# Bootstrap lockfile only; replace with committed lockfile and --locked before production.
RUN cargo build --release --manifest-path server/Cargo.toml && cp server/target/release/living-lab-server /server
FROM busybox:1.37.0-musl AS tools
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=tools /bin/busybox /bin/sh
COPY --from=tools /bin/busybox /bin/wget
COPY --from=build /server /server
ENV LISTEN_ADDR=0.0.0.0:8080
EXPOSE 8080
USER nonroot:nonroot
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 CMD ["/server", "healthcheck"]
ENTRYPOINT ["/server"]
