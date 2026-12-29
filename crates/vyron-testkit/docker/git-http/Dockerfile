# Git over HTTPS with basic auth for the VYRON test rig. Test use only.
#   alpha.git  - only user "alice"
#   beta.git   - only user "bob"
#   shared.git - any valid user
#   public.git - no login needed
FROM debian:13-slim
LABEL vyron-test=1

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
 && apt-get install -y --no-install-recommends apache2 apache2-utils git openssl ca-certificates curl \
 && rm -rf /var/lib/apt/lists/* \
 && a2dismod -f -q mpm_event \
 && a2enmod -q mpm_prefork cgi ssl env alias auth_basic authn_file authz_user \
 && a2dissite -q 000-default

RUN git config --system user.name 'Test Rig' \
 && git config --system user.email 'rig@vyron.test' \
 && git config --system init.defaultBranch main \
 && git config --system safe.directory '*'

# Every repository starts with: two commits on main, tag v1.0.0, branch feature/login.
RUN set -eu; \
    for repo in alpha beta shared public; do \
      git init -q --bare "/srv/git/$repo.git"; \
      git -C "/srv/git/$repo.git" config http.receivepack true; \
      work=$(mktemp -d); \
      git clone -q "/srv/git/$repo.git" "$work" 2>/dev/null; \
      cd "$work"; \
      printf '# %s\n' "$repo" > README.md; git add -A; git commit -qm "initial commit"; \
      printf 'v1\n' > version.txt; git add -A; git commit -qm "add version file"; \
      git tag v1.0.0; \
      git push -q origin main --tags; \
      git switch -qc feature/login; \
      printf 'login\n' > login.txt; git add -A; git commit -qm "add login"; \
      git push -q origin feature/login; \
      cd /; rm -rf "$work"; \
    done; \
    chown -R www-data:www-data /srv/git

RUN htpasswd -bc /etc/apache2/git.htpasswd alice tok-alice-1111aaaa >/dev/null 2>&1 \
 && htpasswd -b  /etc/apache2/git.htpasswd bob   tok-bob-2222bbbb   >/dev/null 2>&1

COPY git.conf /etc/apache2/sites-available/git.conf
COPY entrypoint.sh /usr/local/bin/rig-entrypoint
COPY rig-add-commit.sh /usr/local/bin/rig-add-commit
RUN a2ensite -q git && chmod +x /usr/local/bin/rig-entrypoint /usr/local/bin/rig-add-commit

EXPOSE 443
ENTRYPOINT ["/usr/local/bin/rig-entrypoint"]
