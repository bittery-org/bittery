#!/bin/sh
# Prints flags for rustc. It writes the place of every source file into what it builds, and whoever gets an app
# would read the name of whoever built it. The last one that fits counts.
repository=$(cd "$(dirname "$0")/../../.." && pwd)
echo "--remap-path-prefix=$HOME=home --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$repository=bittery"
