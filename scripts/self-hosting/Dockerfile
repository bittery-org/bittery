FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends python3 postgresql-client wget && rm -rf /var/lib/apt/lists/*
COPY server.py /server.py
ARG RELEASE
ENV STAND_IN_RELEASE=$RELEASE
# Nothing here has to be finished first.
STOPSIGNAL SIGKILL
CMD ["python3", "/server.py"]
