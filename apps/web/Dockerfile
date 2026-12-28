FROM node:26-trixie-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e AS js-base

RUN npm install -g pnpm@12.29.0

# ============================================================
# Stage 1: WASM builder
# ============================================================
# The version matches rust-toolchain.toml.
FROM rust:1.100.1-trixie@sha256:d8efef4176c256ac3b3a94cb964ce570e37906df5a818b4e8a0993a886b5932f AS wasm-builder

COPY --from=js-base /usr/local/bin /usr/local/bin
COPY --from=js-base /usr/local/lib/node_modules /usr/local/lib/node_modules

WORKDIR /build

COPY rust-toolchain.toml ./
RUN rustup toolchain install

# Copy the locked tools of the build and the Rust workspaces.
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY packages/crypto/wasm/package.json packages/crypto/wasm/package.json
COPY packages/crypto/core packages/crypto/core
COPY packages/client-runtime packages/client-runtime
COPY packages/crypto/kdf-policy.json packages/crypto/kdf-policy.json
COPY scripts/licenses.mjs scripts/licenses.mjs
RUN pnpm install --frozen-lockfile --ignore-scripts --filter @bittery/crypto-wasm

RUN CI=true packages/crypto/core/build-wasm.sh

# Who has built it already passes the folder on: --build-context wasm=packages/crypto/wasm/generated
FROM scratch AS wasm
COPY --from=wasm-builder /build/packages/crypto/wasm/generated /

# ============================================================
# Stage 2: JS builder — install deps and build Vite SPA
# ============================================================
FROM js-base AS js-builder

WORKDIR /app

# Copy entire repo (filtered by .dockerignore)
COPY . .

# The crypto workspace manifests are tracked so pnpm can resolve them before generation.
RUN mkdir -p packages/crypto/core && echo '{"name":"@bittery/crypto-core","version":"0.0.0","private":true}' > packages/crypto/core/package.json

RUN pnpm install --frozen-lockfile --ignore-scripts

# Copy WASM build output from stage 1 (overwrites stub)
COPY --from=wasm / packages/crypto/wasm/generated

# Fail fast if translation keys drift across locales.
RUN pnpm run i18n:check

RUN pnpm run i18n:generate

# Build the web app (Vite inlines VITE_* env vars at build time)
RUN cd apps/web && pnpm run build
RUN node scripts/licenses.mjs web > apps/web/dist/client/licenses.txt
RUN find apps/web/dist/client -type f \( -name '*.js' -o -name '*.css' -o -name '*.wasm' \) -exec gzip -9 -k {} +

# Render nginx config with CSP hashes for inline bootstrap scripts.
RUN node apps/web/scripts/render-nginx-config.mjs

# ============================================================
# Stage 3: Runtime — nginx to serve static files
# ============================================================
FROM nginxinc/nginx-unprivileged:1.31-alpine@sha256:b5047b9b76845eac124358373c6852377c52e4b05834a47647e955dd91cb8f1e

# Remove default nginx config
USER root
RUN rm /etc/nginx/conf.d/default.conf

COPY --from=js-builder --chown=101:101 /app/apps/web/.generated/nginx.conf /etc/nginx/conf.d/default.conf
COPY --chown=101:101 apps/web/nginx-headers.conf /etc/nginx/headers.conf
# The one container takes the web app and these from here.
COPY --from=js-builder --chown=101:101 /app/apps/web/dist/recipient /app/recipient
COPY --from=js-builder --chown=101:101 /app/apps/web/.generated/headers.json /etc/nginx/headers.json
COPY --from=js-builder --chown=101:101 /app/apps/web/dist/client /usr/share/nginx/html
USER 101:101

# Probe 127.0.0.1, never `localhost`. This image ships busybox wget, which only
# tries the *first* address getaddrinfo returns — for `localhost` that is [::1].
# nginx listens on IPv4 only here: replacing the packaged default.conf makes
# /docker-entrypoint.d/10-listen-on-ipv6-by-default.sh skip its patch ("config
# differs from the packaged version"), so no `listen [::]:8080` is ever added.
# The result was a container stuck `unhealthy` forever. Adding an IPv6 listener
# instead would turn a bad health flag into a failed startup wherever the
# container has no IPv6 stack, so the probe is pinned to IPv4 instead.
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
  CMD wget -q --spider http://127.0.0.1:8080/nginx-health || exit 1

EXPOSE 8080
