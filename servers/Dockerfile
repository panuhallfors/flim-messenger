# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# One image for each server (decisions 007, 008, 022, 027):
#   docker build -f servers/Dockerfile --build-arg SERVICE=relay -t relay:<version> .
# The context is the repository root, because the transcription service uses
# the shared library in core/flim-brief. The program runs as a user without
# rights, and its file system is read-only when it runs (the manifests say so).

FROM rust:1.98-bookworm AS build
ARG SERVICE
RUN apt-get update && apt-get install -y --no-install-recommends cmake clang && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY servers/${SERVICE} servers/${SERVICE}
# flim-brief takes its version and edition from the workspace's manifest.
COPY core/Cargo.toml core/Cargo.toml
COPY core/flim-brief core/flim-brief
COPY servers/flim-postgres servers/flim-postgres
# The link helper builds Signal's root certificates into the program.
COPY core/vendor/libsignal-service-rs/certs core/vendor/libsignal-service-rs/certs
WORKDIR /src/servers/${SERVICE}
RUN cargo build --release --locked && cp target/release/${SERVICE} /out

# Its Debian may be newer than the build image's, never older: a program built
# against a newer C library does not start.
FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /out /server
USER 10001:10001
ENTRYPOINT ["/server"]
