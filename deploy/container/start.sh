#!/bin/sh
set -eu

if [ "$BITTERY_DATA_DIR" != /data ]; then
	echo "In this image the data is always in /data. Choose the place for it with a volume, for example: -v bittery:/data" >&2
	exit 1
fi

# Docker would throw away together with the container what is not somewhere else, for example at an update.
if ! mountpoint -q /data && ! bittery keeps-nothing 2> /dev/null; then
	echo "Bittery needs a place that stays for its data. Start it with a volume or a folder, for example: -v bittery:/data" >&2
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
