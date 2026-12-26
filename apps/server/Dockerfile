# The MusicMate server. Build from the repository's top folder:
#   docker build -f apps/server/Dockerfile .
FROM rust:1.100.1-bookworm AS build
# Use this image's Rust: rust-toolchain.toml would download the phone targets too.
ENV RUSTUP_TOOLCHAIN=1.100.1
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p musicmate-server

FROM debian:bookworm-slim
# Needed for safe connections to the database.
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=build /src/target/release/musicmate-server /usr/local/bin/
USER nobody
CMD ["musicmate-server"]
