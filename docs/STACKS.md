# Stack playbooks

What each common web stack needs at four moments (deploy, restart, logs, debug), how VYRON recognises
the stack on a server, and which command buttons it proposes when you choose **Create project from this folder**.

- Researched on 29 December 2026 from each project's **official** deployment documentation (linked per row).
- The "How VYRON detects it" column is VYRON's own rule, not something the linked page states.
- Proposed commands are only a starting point: every button can be edited or removed in the project settings.
- Prefer the zero-downtime reload over a hard restart wherever the stack offers one. Those are marked **(graceful)**.
- "Preset in v1" says whether "Create project" proposes buttons for this stack in v1.

## How to add or change a preset

1. Find the stack's official deployment page and add or correct its rows here, with the link.
2. Change the preset in `crates/vyron-core/src/projects/` (`detect.rs`) and its test.
3. Run the preset detection test against a fixture folder (`cargo test -p vyron-core detect`).
4. Update `docs/COMMAND_COVERAGE.md` if a new command gained a button.

## Application stacks

### Node with PM2 — preset in v1

Detected by: `package.json` in the folder and a working `pm2` (checked through the login shell).

| Moment | Commands | Source |
|---|---|---|
| Deploy | `npm ci` · `npm run build` · first time: `pm2 start ecosystem.config.js --env production`, `pm2 startup`, `pm2 save` | <https://pm2.keymetrics.io/docs/usage/startup/> |
| Restart | `pm2 reload <app> --update-env` **(graceful in cluster mode)** · hard: `pm2 restart <app>` | <https://pm2.keymetrics.io/docs/usage/cluster-mode/> |
| Logs | `pm2 logs <app> --lines 200` · `pm2 flush` · files in `~/.pm2/logs` | <https://pm2.keymetrics.io/docs/usage/log-management/> |
| Debug | `pm2 list` · `pm2 describe <app>` | <https://pm2.keymetrics.io/docs/usage/quick-start/> |

### Node, Go, Rust or Java as a systemd service — preset in v1 (one generic "systemd service" preset)

Detected by: a systemd unit whose `WorkingDirectory` or `ExecStart` points into the folder.

| Moment | Commands | Source |
|---|---|---|
| Deploy | build step for the language (`npm ci && npm run build`, `go build`, `cargo build --release`, copy the `.jar`) · `sudo systemctl restart <unit>` | <https://expressjs.com/en/advanced/best-practice-performance/>, <https://docs.spring.io/spring-boot/how-to/deployment/installing.html> |
| Restart | `sudo systemctl restart <unit>` · `sudo systemctl reload <unit>` only when the unit defines `ExecReload=` **(graceful)** | <https://man7.org/linux/man-pages/man5/systemd.service.5.html> |
| Logs | `journalctl -u <unit> -n 200 -f` | <https://man7.org/linux/man-pages/man1/journalctl.1.html> |
| Debug | `systemctl status <unit>` · listening ports · process limits · for Spring Boot: `curl localhost:<port>/actuator/health` | <https://docs.spring.io/spring-boot/reference/actuator/endpoints.html> |

### Laravel — preset in v1

Detected by: an `artisan` file and `composer.json`.

| Moment | Commands | Source |
|---|---|---|
| Deploy | `composer install --no-dev --optimize-autoloader` · `php artisan migrate --force` · `php artisan optimize` · first time: `php artisan storage:link` | <https://laravel.com/docs/deployment> |
| Restart | `php artisan queue:restart` · `php artisan horizon:terminate` (when Horizon is configured) · reload PHP-FPM after `php-fpm -t` **(graceful)** | <https://laravel.com/docs/queues>, <https://laravel.com/docs/horizon> |
| Maintenance | `php artisan down --retry=60` · `php artisan up` | <https://laravel.com/docs/configuration> |
| Logs | `tail -f storage/logs/laravel.log` (pinned as a project log) | <https://laravel.com/docs/logging> |
| Debug | `php artisan about` · `php artisan migrate:status` · `php artisan optimize:clear` · `php artisan queue:failed` · `php artisan schedule:list` | <https://laravel.com/docs/deployment>, <https://laravel.com/docs/scheduling> |

The PHP-FPM service name differs per distribution and PHP version (for example `php8.3-fpm`, `php-fpm`).
VYRON looks the unit up on the server instead of guessing.

### WordPress — preset in v1

Detected by: `wp-config.php` in the folder. Buttons that need `wp` appear only when WP-CLI exists.

| Moment | Commands | Source |
|---|---|---|
| Update | `wp core update` · `wp core update-db` · `wp plugin update --all` · `wp theme update --all` | <https://developer.wordpress.org/cli/commands/core/update/> |
| Maintenance | `wp maintenance-mode activate` · `wp maintenance-mode deactivate` · `wp cache flush` | <https://developer.wordpress.org/cli/commands/maintenance-mode/> |
| Backup | `wp db export` | <https://developer.wordpress.org/cli/commands/search-replace/> |
| Logs | `tail -f wp-content/debug.log` (exists only when `WP_DEBUG_LOG` is on) | <https://developer.wordpress.org/advanced-administration/debug/debug-wordpress/> |
| Debug | `wp core verify-checksums` · `wp plugin verify-checksums --all` · `wp db check` | <https://developer.wordpress.org/cli/commands/core/verify-checksums/> |

`wp search-replace` is not proposed as a button: it rewrites the database. Run it in the terminal, with `--dry-run` first.

### Django with Gunicorn — preset in v1

Detected by: `manage.py`, or `requirements.txt` / `pyproject.toml` together with a unit that runs `gunicorn`.

| Moment | Commands | Source |
|---|---|---|
| Deploy | install into the virtual environment · `python manage.py migrate` · `python manage.py collectstatic --noinput` | <https://docs.djangoproject.com/en/6.1/howto/deployment/checklist/> |
| Restart | `sudo systemctl reload <gunicorn unit>` (sends HUP: new workers start, old ones finish) **(graceful)** · hard: `sudo systemctl restart <unit>` | <https://gunicorn.org/signals/> |
| Logs | `journalctl -u <gunicorn unit> -n 200 -f` | <https://gunicorn.org/deploy/> |
| Debug | `python manage.py check --deploy` · `python manage.py showmigrations` · `systemctl status <unit>` | <https://docs.djangoproject.com/en/6.1/howto/deployment/checklist/> |

### FastAPI with Uvicorn — preset in v1 (uses the generic systemd preset plus a Python install step)

Detected by: `requirements.txt` or `pyproject.toml` together with a unit that runs `uvicorn` or `fastapi`.

| Moment | Commands | Source |
|---|---|---|
| Deploy | install into the virtual environment · restart the service | <https://fastapi.tiangolo.com/deployment/server-workers/> |
| Restart | `sudo systemctl restart <unit>` · HUP to the master restarts workers one at a time **(graceful)** | <https://uvicorn.dev/deployment/> |
| Logs / debug | `journalctl -u <unit> -n 200 -f` · behind a proxy check `--proxy-headers` | <https://uvicorn.dev/deployment/> |

### Celery workers — roadmap preset (commands work today as custom buttons)

| Moment | Commands | Source |
|---|---|---|
| Restart | `sudo systemctl restart celery` (TERM is a warm shutdown: running tasks finish) | <https://docs.celeryq.dev/en/stable/userguide/workers.html> |
| Logs | `tail -f /var/log/celery/*.log` | <https://docs.celeryq.dev/en/stable/userguide/daemonizing.html> |
| Debug | `celery -A <proj> status` · `celery -A <proj> inspect active` | <https://docs.celeryq.dev/en/stable/userguide/monitoring.html> |

### Ruby on Rails with Puma — preset in v1

Detected by: `Gemfile` and `bin/rails`.

| Moment | Commands | Source |
|---|---|---|
| Deploy | `bundle install` · `RAILS_ENV=production bin/rails assets:precompile` · `bin/rails db:migrate` | <https://guides.rubyonrails.org/asset_pipeline.html> |
| Restart | `pumactl phased-restart` (cluster mode without `preload_app!`) **(graceful)** · otherwise `sudo systemctl restart puma` | <https://puma.io/docs/restart/> |
| Logs | `tail -f log/production.log` | <https://guides.rubyonrails.org/command_line.html> |
| Debug | `bin/rails about` · `systemctl status puma` | <https://puma.io/docs/deployment/systemd/> |

### Static site behind nginx — preset in v1

Detected by: an nginx site whose `root` points into the folder.

| Moment | Commands | Source |
|---|---|---|
| Deploy | build step if there is one · `sudo nginx -t && sudo systemctl reload nginx` **(graceful)** | <https://nginx.org/en/docs/beginners_guide.html> |
| Logs / debug | access and error log of that site · `curl -I http://localhost/` | same |

### Docker Compose — preset in v1

Detected by: `compose.yaml`, `compose.yml`, `docker-compose.yml` or `docker-compose.yaml`.

| Moment | Commands | Source |
|---|---|---|
| Deploy | `docker compose pull` · `docker compose up -d --build --remove-orphans` | <https://docs.docker.com/compose/how-tos/production/> |
| Restart | `docker compose restart` · one service: `docker compose up --no-deps -d <service>` | same |
| Logs | `docker compose logs -f --tail 200` | <https://docs.docker.com/reference/cli/docker/compose/logs/> |
| Debug | `docker compose ps --all` · `docker compose config -q` · `docker compose top` | <https://docs.docker.com/reference/cli/docker/compose/ps/> |

## Web servers

| Server | Test and reload **(graceful)** | Logs | Debug | Source |
|---|---|---|---|---|
| nginx | `nginx -t && nginx -s reload` (or `systemctl reload nginx`) | `nginx -s reopen` after rotation | `nginx -T` (full merged config) · `nginx -V` | <https://nginx.org/en/docs/control.html>, <https://nginx.org/en/docs/switches.html> |
| Apache | `apachectl configtest` · `apachectl -k graceful` | error log; raise `LogLevel` | `httpd -S` (sites) · `httpd -M` (modules) | <https://httpd.apache.org/docs/2.4/stopping.html>, <https://httpd.apache.org/docs/2.4/programs/httpd.html> |
| Caddy | `caddy validate` · `systemctl reload caddy` | `journalctl -u caddy -f` | `caddy adapt --config <file>` · `caddy list-modules` | <https://caddyserver.com/docs/running>, <https://caddyserver.com/docs/command-line> |
| PHP-FPM | `php-fpm -t` · `systemctl reload <php-fpm unit>` | its pool log | status page when enabled | <https://raw.githubusercontent.com/php/php-src/master/sapi/fpm/php-fpm.service.in> |

VYRON never reloads a web server when its test fails.

## Data stores

| Store | Health | Connections and slow queries | Size | Safe backup | Source |
|---|---|---|---|---|---|
| MySQL / MariaDB | `mysqladmin ping` | `SHOW FULL PROCESSLIST;` · slow query log | sum of `data_length + index_length` per schema in `information_schema.TABLES` | `mysqldump --single-transaction` | <https://dev.mysql.com/doc/refman/8.4/en/mysqladmin.html>, <https://dev.mysql.com/doc/refman/8.4/en/slow-query-log.html> |
| PostgreSQL | `pg_isready` | `pg_stat_activity` · `pg_stat_statements` | `pg_database_size()` | `pg_dump -Fc` (does not block other users) | <https://www.postgresql.org/docs/current/app-pg-isready.html>, <https://www.postgresql.org/docs/current/app-pgdump.html> |
| MongoDB | `mongosh --eval 'db.runCommand({ping:1})'` | `db.serverStatus().connections` · `db.currentOp()` | `db.stats()` | `mongodump --gzip --archive=<file>` | <https://www.mongodb.com/docs/manual/reference/command/serverStatus/>, <https://www.mongodb.com/docs/database-tools/mongodump/> |
| Redis | `redis-cli ping` | `INFO` (`connected_clients`) · `SLOWLOG GET 10` | `DBSIZE` · `used_memory_human` | `BGSAVE`, then copy `dump.rdb` | <https://redis.io/docs/latest/commands/info/>, <https://redis.io/docs/latest/operate/oss_and_stack/management/persistence/> |

In v1: MySQL/MariaDB and PostgreSQL get Adminer, backup, restore and quick info; MongoDB and Redis get a tunnel
and read-only quick info. Passwords are passed through an environment variable inside the script sent on
standard input, never as a command-line argument.

## Not verified

- The exact PHP-FPM unit name per distribution (VYRON looks it up at run time).
- The MySQL pages loaded only in part; the MySQL rows were cross-checked against the MariaDB documentation.
- The proposals are tested against descriptions of folders, and the search itself on Debian and Alpine. The frameworks are
  not installed on the test servers, so `composer`, `artisan`, `npm`, `pm2` and the others were not run.
