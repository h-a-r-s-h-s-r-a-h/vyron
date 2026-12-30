# Compose files near the usual places and in the folders of the projects.
{
  for folder; do printf '%s\n' "$folder"; done
  for folder in "$HOME" /opt /srv /var/www /root /home/*; do
    [ -d "$folder" ] && [ -r "$folder" ] && find "$folder" -maxdepth 3 \( -name node_modules -o -name vendor -o -name '.?*' \) -prune -o -type d -print 2>/dev/null
  done
} | sort -u | head -n 5000 | while IFS= read -r folder; do
  for name in compose.yaml compose.yml docker-compose.yaml docker-compose.yml; do
    if [ -f "$folder/$name" ]; then printf '%s\n' "$folder/$name"; break; fi
  done
done
true
