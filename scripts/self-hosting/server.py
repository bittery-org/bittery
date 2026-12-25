"""Stands in for the Server and the web app in try.sh. It asks a real database, and like the real Server it
refuses one that a newer release has changed."""

import json, os, subprocess, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

RELEASE = int(os.environ["STAND_IN_RELEASE"])
DATABASE = os.environ.get("DATABASE_URL")


def ask(sql):
    command = ["psql", DATABASE, "-qtA", "-v", "ON_ERROR_STOP=1", "-c", sql]
    return subprocess.run(command, capture_output=True, text=True)


class Answers(BaseHTTPRequestHandler):
    def answer(self, status, body):
        self.send_response(status)
        self.end_headers()
        self.wfile.write(json.dumps(body).encode())

    def do_HEAD(self):
        self.do_GET()

    def do_GET(self):
        if self.path != "/api/v1/auth/registration-status":
            return self.answer(200, {"status": "ok"})
        if self.headers.get("Bittery-Door") != os.environ["BITTERY_DOOR_KEY"]:
            return self.answer(403, {"code": "SERVER_CLOSED"})
        if ask("SELECT count(*) FROM person").returncode:
            return self.answer(500, {})
        self.answer(200, {"allowPublicSignup": False})

    def log_message(self, *_):
        pass


if DATABASE:
    ask(
        """CREATE TABLE IF NOT EXISTS release (number integer NOT NULL);
        INSERT INTO release SELECT 1 WHERE NOT EXISTS (SELECT 1 FROM release);
        CREATE TABLE IF NOT EXISTS person (name text NOT NULL);
        CREATE TABLE IF NOT EXISTS session (id text NOT NULL);
        CREATE TABLE IF NOT EXISTS sync_history (id text NOT NULL DEFAULT gen_random_uuid()::text);
        INSERT INTO sync_history SELECT gen_random_uuid()::text WHERE NOT EXISTS (SELECT 1 FROM sync_history)"""
    )
    if int(ask("SELECT number FROM release").stdout or 99) > RELEASE:
        sys.exit("a newer release has changed this database")
    ask(f"UPDATE release SET number = {RELEASE}")
ThreadingHTTPServer(("", 3000 if DATABASE else 8080), Answers).serve_forever()
