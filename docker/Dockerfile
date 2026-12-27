# syntax=docker/dockerfile:1
ARG DISTRO=debian
FROM debian:bookworm-slim AS debian
FROM ubuntu:24.04 AS ubuntu
FROM archlinux:base AS arch
FROM fedora:43 AS fedora
FROM ${DISTRO} AS toolchain
WORKDIR /work
COPY docker/dependencies.sh /opt/ii/dependencies.sh
RUN bash /opt/ii/dependencies.sh
ENV PATH="/root/.cargo/bin:${PATH}"
COPY rust-toolchain.toml ./
COPY scripts/ci-install-rust.sh scripts/
RUN bash scripts/ci-install-rust.sh
FROM toolchain AS suite
ARG FEATURES=cli,output-capture
COPY . .
RUN cargo build --locked --features "$FEATURES" && \
    cargo test --locked --features "$FEATURES" --test system_tests --no-run && \
    install -m755 target/debug/ii /usr/local/bin/ii && \
    printf '%s' "$FEATURES" > /opt/ii/features
ENTRYPOINT ["bash", "/work/docker/run.sh"]
