# What one visitor's run happens in: the published test, built from this commit and its own lock
# file. No toolchain, no secret. Build from the repository root.
FROM rust:1.100-slim-bookworm AS build
WORKDIR /app
COPY experiments/BL-004 ./
RUN cargo build --release --locked && cp target/release/bl-004 /bl-004
FROM busybox:1.37.0-musl AS tools
FROM gcr.io/distroless/cc-debian12:nonroot
# Wrangler's local containers start a command through a shell, so the image has one.
COPY --from=tools /bin/busybox /bin/sh
COPY --from=tools /bin/busybox /bin/sleep
COPY --from=build /bl-004 /bl-004
USER nonroot:nonroot
# Waits, then stops by itself. The Worker runs the test beside it and stops it sooner.
CMD ["/bin/sleep", "90"]
