FROM node:26-trixie-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e AS node

# The version matches rust-toolchain.toml.
FROM rust:1.100.1-trixie@sha256:d8efef4176c256ac3b3a94cb964ce570e37906df5a818b4e8a0993a886b5932f AS builder

RUN apt-get update \
	&& apt-get install -y --no-install-recommends \
		build-essential \
		ca-certificates \
		clang \
		cmake \
		libssl-dev \
		pkg-config \
		perl \
	&& rm -rf /var/lib/apt/lists/*

WORKDIR /app/apps/server

COPY apps/server/Cargo.toml apps/server/Cargo.lock ./
COPY apps/server/src ./src
# No database reachable here, so the SQLx query macros read the committed metadata instead.
COPY apps/server/.sqlx ./.sqlx
COPY packages/crypto/core/Cargo.toml /app/packages/crypto/core/Cargo.toml
COPY packages/crypto/core/crates/bittery-crypto-core /app/packages/crypto/core/crates/bittery-crypto-core
COPY packages/crypto/kdf-policy.json /app/packages/crypto/kdf-policy.json

ENV SQLX_OFFLINE=true

RUN cargo build --release --locked

COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY LICENSE /app/LICENSE
COPY scripts/licenses.mjs /app/scripts/licenses.mjs
RUN node /app/scripts/licenses.mjs server "$(rustc --print host-tuple)" > /licenses.txt

FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979

RUN apt-get update \
	&& apt-get install -y --no-install-recommends ca-certificates wget \
	&& rm -rf /var/lib/apt/lists/*

WORKDIR /app

RUN groupadd --system --gid 10001 bittery \
	&& useradd --system --uid 10001 --gid 10001 --home-dir /home/bittery --create-home bittery \
	&& mkdir -p /app/migrations \
	&& chown -R 10001:10001 /app /home/bittery

COPY --from=builder --chown=10001:10001 /app/apps/server/target/release/bittery-server ./bittery-server
COPY --chown=10001:10001 apps/server/migrations ./migrations
COPY --from=builder /licenses.txt ./licenses.txt

ENV MIGRATIONS_FOLDER=/app/migrations
ENV NODE_ENV=production
ENV PORT=3000

USER 10001:10001

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
	CMD ["sh", "-c", "wget -q --spider http://localhost:${PORT:-3000}/healthz || exit 1"]

EXPOSE 3000

CMD ["./bittery-server"]
