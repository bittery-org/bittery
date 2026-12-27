#!/bin/sh
set -eu

# Whether each of these is set. The Server takes blanks for nothing, too.
are_set() {
	for name in "$@"; do
		[ -n "$(printenv "$name" | tr -d '[:space:]')" ] || return 1
	done
}

# Docker would throw away together with the container what is not somewhere else, for example at an update.
if ! are_set DATABASE_URL BITTERY_STORAGE_ENDPOINT JWT_SECRET BITTERY_DOOR_KEY && ! mountpoint -q /data; then
	echo "Bittery needs a place that stays for its data. Start it with a volume or a folder, for example: -v bittery:/data" >&2
	exit 1
fi

if [ "$(id -u)" = 0 ] && ! are_set DATABASE_URL; then
	echo "Bittery and its database do not run as root. Leave out --user, or name the user that owns your folder, for example: --user 1000:1000" >&2
	exit 1
fi

# Whoever keeps the data in a folder of their own may run the container as its owner: `--user 1000:1000`. The image has
# no such user, and PostgreSQL makes no database for somebody without a name.
if ! getent passwd "$(id -u)" > /dev/null; then
	names="$(mktemp -d)"
	echo "bittery:x:$(id -u):$(id -g):Bittery:/tmp:/bin/sh" > "$names/passwd"
	echo "bittery:x:$(id -g):" > "$names/group"
	export LD_PRELOAD=libnss_wrapper.so NSS_WRAPPER_PASSWD="$names/passwd" NSS_WRAPPER_GROUP="$names/group"
fi

exec bittery "$@"
