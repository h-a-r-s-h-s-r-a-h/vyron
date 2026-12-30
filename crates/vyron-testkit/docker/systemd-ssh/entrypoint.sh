#!/bin/sh
# See docker/debian-ssh/entrypoint.sh for how the keep-alive works. Here systemd has to be the
# first program, so another one waits for the end of standard input and asks it to stop.
exec 3<&0
ssh-keygen -A >/dev/null 2>&1
( cat <&3 >/dev/null; kill -s RTMIN+3 1 ) &
exec 3<&- /sbin/init </dev/null
