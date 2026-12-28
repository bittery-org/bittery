# Bittery in one container: the Server, the web app and PostgreSQL (ADR 0020).
#
# It puts the two images of a release together, so nothing is built twice:
#
#     docker build -f deploy/container/Dockerfile --build-arg SERVER=… --build-arg WEB=… .
ARG SERVER
ARG WEB
FROM ${WEB} AS web

FROM ${SERVER}

USER root

# The packages of PostgreSQL itself, where updates arrive first. The key is in the repository, so nobody can swap it.
COPY deploy/container/postgresql.asc /usr/share/keyrings/postgresql.asc
RUN echo "deb [signed-by=/usr/share/keyrings/postgresql.asc] https://apt.postgresql.org/pub/repos/apt trixie-pgdg main" \
		> /etc/apt/sources.list.d/postgresql.list \
	&& mkdir -p /etc/postgresql-common \
	&& echo "create_main_cluster = false" > /etc/postgresql-common/createcluster.conf \
	&& apt-get update \
	&& apt-get install -y --no-install-recommends libnss-wrapper postgresql-18 tini \
	&& rm -rf /var/lib/apt/lists/* \
	&& ln -s /app/bittery-server /usr/local/bin/bittery \
	&& install -d -o 10001 -g 10001 -m 700 /data

COPY --from=web /app/recipient /app/web/recipient
COPY --from=web /usr/share/nginx/html /app/web/files
COPY --from=web /etc/nginx/headers.json /app/web/headers.json
COPY deploy/container/start.sh /usr/local/bin/start-bittery

ENV PATH=/usr/lib/postgresql/18/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
ENV BITTERY_DATA_DIR=/data
ENV BITTERY_WEB_DIR=/app/web
ENV DATABASE_MAX_CONNECTIONS=5
ENV WEB_APP_URL=http://localhost:3000

USER 10001:10001

# A new database or the repair of one after a crash can take a while on a small computer.
HEALTHCHECK --interval=30s --timeout=5s --start-period=5m --start-interval=2s --retries=3 \
	CMD ["sh", "-c", "case \"${BITTERY_HTTPS_URL:-}\" in *[![:space:]]*) wget -q --no-check-certificate --spider https://127.0.0.1:${PORT:-3000}/healthz ;; *) wget -q --spider http://127.0.0.1:${PORT:-3000}/healthz ;; esac"]

ENTRYPOINT ["tini", "--", "start-bittery"]
CMD []
