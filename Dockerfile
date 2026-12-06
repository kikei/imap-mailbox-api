# Build a static (musl) binary, then ship it alone in an empty image.
# TLS roots are compiled in (webpki-roots), so no CA bundle is needed.

FROM docker.io/library/rust:1.100.1-alpine3.24 AS build
RUN apk add --no-cache gcc musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked \
 && cp target/release/imap-mailbox-api /imap-mailbox-api

FROM scratch
COPY --from=build /imap-mailbox-api /imap-mailbox-api
USER 65534:65534
ENV LISTEN_ADDR=0.0.0.0:8642
EXPOSE 8642
ENTRYPOINT ["/imap-mailbox-api"]
