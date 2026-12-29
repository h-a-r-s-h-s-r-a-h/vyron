#!/bin/sh
# Adds one commit to a repository on the test git server and prints its hash.
# usage: rig-add-commit <repo> <branch> <file> <content> <message>
set -eu
repo=$1 branch=$2 file=$3 content=$4 message=$5
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git clone -q --branch "$branch" "/srv/git/$repo.git" "$work"
printf '%s\n' "$content" > "$work/$file"
git -C "$work" add -A
git -C "$work" commit -qm "$message"
git -C "$work" push -q origin "$branch"
git -C "$work" rev-parse HEAD
