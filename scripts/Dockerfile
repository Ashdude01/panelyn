FROM rust:1.100.1-alpine
RUN apk add --no-cache musl-dev git \
    && rustup component add rustfmt clippy \
    && cargo install cargo-deny --locked
WORKDIR /work
