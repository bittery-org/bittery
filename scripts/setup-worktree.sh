#!/usr/bin/env bash
# Bootstraps a fresh git worktree so all checks can run:
#   1. copies the gitignored env files (root .env, apps/*/.env, ...) from the
#      main checkout, for each one missing here, without storage, mail and payments
#   2. installs JS dependencies (the tracked WASM package manifest makes the
#      workspace resolvable before generated bindings exist)
#   3. builds @bittery/crypto-wasm when its generated binary is absent
#   4. gives the worktree its own database, cloned from the dev one, so
#      branches with diverging migrations don't share a schema
set -euo pipefail

PG_CONTAINER=bittery-postgres
SOURCE_DB=bittery

cd "$(dirname "$0")/.."

# Locate the main checkout (the worktree that owns the shared .git dir).
main_checkout="$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")"

# Copy every gitignored env file the main checkout has — the root .env plus the
# per-app ones (apps/web/.env, apps/desktop/.env.production, ...). Restricting the list to
# ignored-but-untracked files keeps committed templates like .env.example out of
# it; those already came with the checkout.
if [[ "$main_checkout" != "$PWD" ]]; then
	while IFS= read -r env_file; do
		[[ -n "$env_file" && ! -e "$env_file" ]] || continue
		mkdir -p "$(dirname "$env_file")"
		# Whatever leads to a real service stays behind, so that a trial in a worktree never reaches one.
		sed -E '/^(BITTERY_STORAGE_|SMTP_|STRIPE_)/d' "$main_checkout/$env_file" >"$env_file"
		echo "setup-worktree: copied $env_file from $main_checkout"
	done < <(git -C "$main_checkout" ls-files --others --ignored --exclude-standard \
		-- ':(glob)**/.env' ':(glob)**/.env.*' ':(glob,exclude)**/node_modules/**')
fi

pnpm install --prefer-offline

if [[ ! -f packages/crypto/wasm/generated/wasm-bindgen/index_bg.wasm ]]; then
	packages/crypto/core/build-wasm.sh
fi

# ---------------------------------------------------------------------------
# 4. Per-worktree database
# ---------------------------------------------------------------------------
# The main checkout keeps using the plain dev database; only linked worktrees
# get a clone. Nothing below runs for the main checkout.
if [[ "$main_checkout" == "$PWD" ]]; then
	echo "setup-worktree: main checkout, keeping the shared '$SOURCE_DB' database"
	echo "setup-worktree: done"
	exit 0
fi

if [[ ! -f .env ]]; then
	echo "setup-worktree: no .env, skipping database setup" >&2
	echo "setup-worktree: done"
	exit 0
fi

psql_db() {
	docker exec -i "$PG_CONTAINER" psql -U postgres -d postgres -tAc "$1"
}

if ! docker exec "$PG_CONTAINER" pg_isready -U postgres >/dev/null 2>&1; then
	echo "setup-worktree: Postgres container '$PG_CONTAINER' is not running." >&2
	echo "                Start it with 'pnpm db:start', then re-run this script." >&2
	exit 1
fi

# Name the database after the branch, sanitised to a legal identifier. A hash
# of the absolute worktree Git directory keeps colliding slugs and duplicate
# worktrees distinct. The helper enforces PostgreSQL's 63-character limit.
branch="$(git branch --show-current || true)"
[[ -n "$branch" ]] || branch="$(basename "$PWD")"
worktree_git_dir="$(git rev-parse --path-format=absolute --git-dir)"
worktree_db="$(scripts/worktree-db-name.sh "$branch" "$worktree_git_dir")"

if [[ "$(psql_db "SELECT 1 FROM pg_database WHERE datname = '$worktree_db'")" == "1" ]]; then
	echo "setup-worktree: reusing existing database '$worktree_db'"
else
	# Deliberately dump-and-restore rather than CREATE DATABASE ... TEMPLATE:
	# TEMPLATE needs zero sessions on the source, and the dev server holds an
	# idle pool open more or less permanently. pg_dump reads a consistent
	# snapshot from a live database instead.
	psql_db "CREATE DATABASE \"$worktree_db\"" >/dev/null
	if ! docker exec "$PG_CONTAINER" sh -c \
		"pg_dump -U postgres '$SOURCE_DB' | psql -q -v ON_ERROR_STOP=1 -U postgres -d '$worktree_db'" >/dev/null; then
		echo "setup-worktree: failed to copy '$SOURCE_DB' into '$worktree_db'." >&2
		psql_db "DROP DATABASE IF EXISTS \"$worktree_db\"" >/dev/null || true
		exit 1
	fi
	echo "setup-worktree: created '$worktree_db' as a copy of '$SOURCE_DB'"
fi

# Point this worktree's .env at its own database, preserving the credentials,
# host and any query string from the URL we copied out of the main checkout.
current_url="$(sed -n 's/^DATABASE_URL=//p' .env | head -n1 | sed -e 's/^"//' -e 's/"$//')"
if [[ -z "$current_url" ]]; then
	echo "setup-worktree: no DATABASE_URL in .env, leaving it alone" >&2
else
	base="${current_url%%\?*}"
	query="${current_url#"$base"}"
	worktree_url="${base%/*}/${worktree_db}${query}"

	tmp_env="$(mktemp)"
	awk -v url="$worktree_url" '/^DATABASE_URL=/ { print "DATABASE_URL=\"" url "\""; next } { print }' .env >"$tmp_env"
	mv "$tmp_env" .env
	echo "setup-worktree: .env now points at '$worktree_db'"

	# The clone carries the main branch's migration history. If this branch is
	# behind, sqlx will refuse to run against applied-but-missing versions.
	if ! DATABASE_URL="$worktree_url" pnpm db:migrate; then
		echo "setup-worktree: migrations failed against '$worktree_db'." >&2
		echo "                If this branch predates migrations already applied on the" >&2
		echo "                template, drop it and start clean:" >&2
		echo "                  docker exec $PG_CONTAINER psql -U postgres -c 'DROP DATABASE \"$worktree_db\"'" >&2
		echo "                  docker exec $PG_CONTAINER psql -U postgres -c 'CREATE DATABASE \"$worktree_db\"'" >&2
		echo "                  pnpm setup:worktree" >&2
		exit 1
	fi
fi

echo "setup-worktree: done"
