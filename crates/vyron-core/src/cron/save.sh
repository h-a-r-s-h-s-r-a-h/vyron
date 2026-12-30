# Expects: before, text (without the last line break).
[ "$(crontab -l 2>/dev/null)" = "$before" ] || exit 94
printf '%s\n' "$text" | crontab -
