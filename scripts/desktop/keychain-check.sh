#!/bin/sh
# Tests the vault key against a real, throw-away system keychain.
# usage: node scripts/desktop/run.mjs dbus-run-session scripts/desktop/keychain-check.sh
set -eu
export XDG_DATA_HOME; XDG_DATA_HOME=$(mktemp -d)
printf 'test' | gnome-keyring-daemon --unlock --components=secrets >/dev/null
cargo test -p vyron-core the_real_keychain -- --ignored
