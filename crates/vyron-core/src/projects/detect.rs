//! Looks at a folder and proposes a project for it. See `docs/STACKS.md` for the sources of
//! the commands.

use std::collections::HashSet;

use serde::Serialize;
use serde_json::Value;

use super::Project;
use crate::core::Session;
use crate::error::Result;
use crate::files::RemotePath;
use crate::ssh::{Script, shown_word};
use crate::store::{Command, Step, Work};

#[derive(Debug, Serialize)]
pub(super) struct Proposal {
    /// `Laravel`, `Docker Compose` …
    stack: &'static str,
    project: Project,
}

const LOOK: &str = r#"say() { printf '%s=%s\n' "$1" "$2"; }
here=$(pwd -P)
say here "$here"
for f in package.json package-lock.json pnpm-lock.yaml yarn.lock compose.yaml compose.yml \
  docker-compose.yml docker-compose.yaml artisan composer.json config/horizon.php wp-config.php \
  Gemfile bin/rails manage.py requirements.txt pyproject.toml uv.lock ecosystem.config.js \
  ecosystem.config.cjs .env .env.example .venv/bin/python venv/bin/python env/bin/python; do
  [ -e "$f" ] && say file "$f"
done
say branch "$(git symbolic-ref --short -q HEAD 2>/dev/null)"
for unit in /etc/systemd/system/*.service; do
  [ -f "$unit" ] || continue
  grep -E '^(WorkingDirectory|ExecStart|ExecReload)=' "$unit" 2>/dev/null | while IFS= read -r line; do
    say unit "${unit##*/}|$line"
  done
done
if command -v systemctl >/dev/null 2>&1; then
  systemctl list-unit-files --type=service --no-legend 'php*fpm*' 2>/dev/null | while read -r name rest; do say fpm "$name"; done
fi
for folder in /etc/nginx/sites-enabled /etc/nginx/conf.d /etc/nginx/http.d; do
  [ -d "$folder" ] && grep -hE '^[[:space:]]*root[[:space:]]' "$folder"/* 2>/dev/null | while IFS= read -r line; do say root "$line"; done
done
if [ -f package.json ]; then printf 'package='; head -c 200000 package.json | tr '\n' ' '; echo; fi
true"#;

/// `pm2` is often found only by the login shell, which can print other things first.
const PM2: &str = r#"if command -v bash >/dev/null 2>&1; then bash -lic 'printf "\nVYRON-LIST\n"; pm2 jlist' 2>/dev/null
else printf '\nVYRON-LIST\n'; pm2 jlist 2>/dev/null; fi
true"#;

#[derive(Debug, Default)]
struct Facts {
    here: String,
    files: HashSet<String>,
    branch: String,
    /// Units that work in this folder, and whether they can reload.
    units: Vec<(String, bool)>,
    gunicorn: bool,
    fpm: Option<String>,
    nginx: bool,
    package: Value,
    pm2: Vec<String>,
    /// `docker compose` in the form that works here.
    compose: String,
    /// Before commands that need root; empty when logged in as root.
    sudo: &'static str,
}

/// Whether `text` names the folder or something in it.
fn mentions(text: &str, folder: &str) -> bool {
    text.match_indices(folder).any(|(start, _)| {
        text[start + folder.len()..]
            .chars()
            .next()
            .is_none_or(|c| matches!(c, '/' | ';' | '"' | '\'') || c.is_whitespace())
    })
}

impl Facts {
    fn parse(text: &str) -> Self {
        let mut facts = Self::default();
        let mut lines: Vec<(&str, &str)> = Vec::new();
        for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
            match name {
                "here" => value.clone_into(&mut facts.here),
                "file" => {
                    facts.files.insert(value.to_owned());
                }
                "branch" => value.clone_into(&mut facts.branch),
                "unit" => lines.extend(value.split_once('|')),
                "fpm" => facts.fpm = Some(value.trim_end_matches(".service").to_owned()),
                "root" => facts.nginx |= mentions(value, &facts.here),
                "package" => facts.package = serde_json::from_str(value).unwrap_or_default(),
                _ => {}
            }
        }
        for (unit, line) in &lines {
            let known = facts.units.iter().any(|(name, _)| name == unit);
            if !known && !line.starts_with("ExecReload") && mentions(line, &facts.here) {
                let reload = lines
                    .iter()
                    .any(|(name, line)| name == unit && line.starts_with("ExecReload"));
                facts.units.push(((*unit).to_owned(), reload));
            }
        }
        facts.gunicorn = lines.iter().any(|(unit, line)| {
            line.contains("gunicorn") && facts.units.iter().any(|(name, _)| name == unit)
        });
        facts
    }

    fn has(&self, file: &str) -> bool {
        self.files.contains(file)
    }

    /// The names of the apps `pm2` runs from this folder.
    fn read_pm2(&mut self, text: &str) {
        let list = text
            .split_once("VYRON-LIST")
            .and_then(|(_, list)| list.find('[').map(|start| &list[start..]));
        let apps: Vec<Value> = list
            .and_then(|list| serde_json::Deserializer::from_str(list).into_iter().next())
            .and_then(std::result::Result::ok)
            .unwrap_or_default();
        for app in &apps {
            let folder = app["pm2_env"]["pm_cwd"].as_str().unwrap_or_default();
            if let Some(name) = app["name"].as_str()
                && mentions(folder, &self.here)
                && !self.pm2.iter().any(|known| known == name)
            {
                self.pm2.push(name.to_owned());
            }
        }
    }
}

/// Collects the commands of one proposal.
struct Build<'a> {
    facts: &'a Facts,
    commands: Vec<Command>,
    pipeline: Vec<Step>,
    restart: String,
}

impl<'a> Build<'a> {
    fn new(facts: &'a Facts) -> Self {
        Self {
            facts,
            commands: Vec::new(),
            pipeline: vec![Step {
                work: Work::Pull,
                may_fail: false,
            }],
            restart: String::new(),
        }
    }

    fn button(&mut self, name: &str, icon: &str, script: impl Into<String>) -> &mut Command {
        let id = format!("c{}", self.commands.len() + 1);
        self.commands.push(Command {
            id,
            name: name.to_owned(),
            script: script.into(),
            icon: icon.to_owned(),
            color: String::new(),
            confirm: false,
            folder: String::new(),
            timeout_seconds: 0,
            pull_first: false,
            follow: false,
        });
        let last = self.commands.len() - 1;
        &mut self.commands[last]
    }

    /// A button that is also a step of the deploy.
    fn step(&mut self, name: &str, icon: &str, script: impl Into<String>) -> String {
        let id = self.button(name, icon, script).id.clone();
        self.pipeline.push(Step {
            work: Work::Command { id: id.clone() },
            may_fail: false,
        });
        id
    }

    fn restart(&mut self, name: &str, script: impl Into<String>) {
        self.restart = self.step(name, "refresh", script);
    }

    fn logs(&mut self, script: impl Into<String>) {
        self.button("Logs", "logs", script).follow = true;
    }

    /// Restart, status and logs of the unit that runs this folder.
    fn unit(&mut self) -> bool {
        let Some((unit, reload)) = self.facts.units.first() else {
            return false;
        };
        let (word, sudo) = (shown_word(unit), self.facts.sudo);
        if *reload {
            self.restart("Reload", format!("{sudo}systemctl reload {word}"));
            self.button(
                "Restart",
                "power",
                format!("{sudo}systemctl restart {word}"),
            );
        } else {
            self.restart("Restart", format!("{sudo}systemctl restart {word}"));
        }
        self.button(
            "Status",
            "status",
            format!("systemctl status --no-pager {word}"),
        );
        self.logs(format!("{sudo}journalctl -u {word} -n 200 -f"));
        true
    }

    /// For stacks whose service was not found. The script is empty, so the project cannot be
    /// saved before the user has filled it in.
    fn unknown_restart(&mut self) {
        self.restart("Restart", "");
    }

    fn done(self, stack: &'static str, server: &str, path: &str) -> Proposal {
        let facts = self.facts;
        let name = RemotePath::from_text(path);
        let name = String::from_utf8_lossy(name.name()).into_owned();
        Proposal {
            stack,
            project: Project {
                id: String::new(),
                name,
                server: server.to_owned(),
                path: path.to_owned(),
                account: None,
                ask_account: true,
                branch: facts.branch.clone(),
                env_files: vec![".env".to_owned()],
                logs: match stack {
                    // One file, or one for each day.
                    "Laravel" => vec!["storage/logs".to_owned()],
                    "Rails" => vec!["log/production.log".to_owned()],
                    _ => Vec::new(),
                },
                health: None,
                commands: self.commands,
                restart: self.restart,
                pipeline: if facts.branch.is_empty() {
                    let mut steps = self.pipeline;
                    steps.remove(0);
                    steps
                } else {
                    self.pipeline
                },
            },
        }
    }
}

fn compose(facts: &Facts) -> Build<'_> {
    let mut build = Build::new(facts);
    let compose = &facts.compose;
    build.step(
        "Pull images",
        "package",
        format!("{compose} pull --ignore-buildable"),
    );
    build.step(
        "Up",
        "play",
        format!("{compose} up -d --build --remove-orphans"),
    );
    build.restart = build
        .button("Restart", "refresh", format!("{compose} restart"))
        .id
        .clone();
    build.button("Status", "status", format!("{compose} ps --all"));
    build.logs(format!("{compose} logs -f --tail 200"));
    build
}

fn laravel(facts: &Facts) -> Build<'_> {
    let mut build = Build::new(facts);
    build.step(
        "Install",
        "package",
        "composer install --no-dev --optimize-autoloader",
    );
    build.step("Migrate", "database", "php artisan migrate --force");
    build.step("Optimize", "hammer", "php artisan optimize");
    if facts.has("config/horizon.php") {
        build.step(
            "Restart Horizon",
            "refresh",
            "php artisan horizon:terminate",
        );
    }
    let queue = "php artisan queue:restart";
    match &facts.fpm {
        Some(unit) => {
            build.step("Restart queue", "refresh", queue);
            build.restart(
                "Reload PHP",
                format!("{}systemctl reload {}", facts.sudo, shown_word(unit)),
            );
        }
        None => build.restart("Restart queue", queue),
    }
    build.button("Maintenance on", "pause", "php artisan down --retry=60");
    build.button("Maintenance off", "play", "php artisan up");
    build.button("Clear caches", "trash", "php artisan optimize:clear");
    build.button("Status", "status", "php artisan about");
    build.logs("tail -n 200 -F storage/logs/laravel.log");
    build
}

fn wordpress(facts: &Facts) -> Build<'_> {
    let mut build = Build::new(facts);
    match &facts.fpm {
        Some(unit) => build.restart(
            "Reload PHP",
            format!("{}systemctl reload {}", facts.sudo, shown_word(unit)),
        ),
        None => build.restart("Clear cache", "wp cache flush"),
    }
    build.button(
        "Update WordPress",
        "package",
        "wp core update && wp core update-db",
    );
    build.button("Update plugins", "package", "wp plugin update --all");
    build.button("Maintenance on", "pause", "wp maintenance-mode activate");
    build.button("Maintenance off", "play", "wp maintenance-mode deactivate");
    build.button(
        "Verify files",
        "status",
        "wp core verify-checksums && wp plugin verify-checksums --all",
    );
    build.logs("tail -n 200 -F wp-content/debug.log");
    build
}

fn rails(facts: &Facts) -> Build<'_> {
    let mut build = Build::new(facts);
    build.step("Install", "package", "bundle install");
    build.step(
        "Assets",
        "hammer",
        "RAILS_ENV=production bin/rails assets:precompile",
    );
    build.step(
        "Migrate",
        "database",
        "RAILS_ENV=production bin/rails db:migrate",
    );
    if !build.unit() {
        build.restart("Restart", "bundle exec pumactl phased-restart");
        build.logs("tail -n 200 -F log/production.log");
    }
    build
}

fn python(facts: &Facts) -> Build<'_> {
    let mut build = Build::new(facts);
    let python = [".venv/bin/python", "venv/bin/python", "env/bin/python"]
        .into_iter()
        .find(|path| facts.has(path))
        .unwrap_or("python3");
    if facts.has("uv.lock") {
        build.step("Install", "package", "uv sync --frozen --no-dev");
    } else if facts.has("requirements.txt") {
        build.step(
            "Install",
            "package",
            format!("{python} -m pip install -r requirements.txt"),
        );
    } else if facts.has("pyproject.toml") {
        build.step("Install", "package", format!("{python} -m pip install ."));
    }
    let django = facts.has("manage.py");
    if django {
        build.step("Migrate", "database", format!("{python} manage.py migrate"));
        build.step(
            "Static files",
            "hammer",
            format!("{python} manage.py collectstatic --noinput"),
        );
    }
    if !build.unit() {
        build.unknown_restart();
    }
    if django {
        build.button(
            "Check",
            "status",
            format!("{python} manage.py check --deploy"),
        );
    }
    build
}

fn node(facts: &Facts) -> Build<'_> {
    let mut build = Build::new(facts);
    let (install, run) = if facts.has("pnpm-lock.yaml") {
        ("pnpm install --frozen-lockfile", "pnpm run build")
    } else if facts.has("yarn.lock") {
        ("yarn install --frozen-lockfile", "yarn run build")
    } else if facts.has("package-lock.json") {
        ("npm ci", "npm run build")
    } else {
        ("npm install", "npm run build")
    };
    build.step("Install", "package", install);
    if facts.package["scripts"]["build"].is_string() {
        build.step("Build", "hammer", run);
    }
    let ecosystem = ["ecosystem.config.js", "ecosystem.config.cjs"]
        .into_iter()
        .find(|file| facts.has(file));
    if !facts.pm2.is_empty() {
        let names: Vec<String> = facts.pm2.iter().map(|name| shown_word(name)).collect();
        let names = names.join(" ");
        build.restart("Reload", format!("pm2 reload {names} --update-env"));
        build.button("Status", "status", "pm2 list");
        // `pm2 logs` follows one app, or all of them.
        let name = if facts.pm2.len() == 1 { &names } else { "" };
        build.logs(format!("pm2 logs {name} --lines 200").replace("  ", " "));
    } else if build.unit() {
    } else if let Some(file) = ecosystem {
        build.restart("Reload", format!("pm2 startOrReload {file} --update-env"));
        build.button("Status", "status", "pm2 list");
        build.logs("pm2 logs --lines 200");
    } else if facts.nginx {
        nginx(&mut build);
    } else {
        build.unknown_restart();
    }
    build
}

fn nginx(build: &mut Build<'_>) {
    let sudo = build.facts.sudo;
    let reload = format!("{sudo}nginx -t && {sudo}systemctl reload nginx");
    build.restart("Reload nginx", reload);
    build.logs(format!(
        "{sudo}tail -n 100 -F /var/log/nginx/access.log /var/log/nginx/error.log"
    ));
}

/// Every stack that fits, the most telling first.
fn proposals(facts: &Facts, server: &str, path: &str) -> Vec<Proposal> {
    let mut found = Vec::new();
    let mut add = |stack, build: Build<'_>| found.push(build.done(stack, server, path));
    if [
        "compose.yaml",
        "compose.yml",
        "docker-compose.yml",
        "docker-compose.yaml",
    ]
    .iter()
    .any(|file| facts.has(file))
    {
        add("Docker Compose", compose(facts));
    }
    if facts.has("artisan") && facts.has("composer.json") {
        add("Laravel", laravel(facts));
    }
    if facts.has("wp-config.php") {
        add("WordPress", wordpress(facts));
    }
    if facts.has("Gemfile") && facts.has("bin/rails") {
        add("Rails", rails(facts));
    }
    if facts.has("manage.py") {
        add("Django", python(facts));
    } else if facts.has("requirements.txt") || facts.has("pyproject.toml") {
        add("Python", python(facts));
    }
    if facts.has("package.json") {
        add("Node", node(facts));
    }
    if !facts.units.is_empty() {
        let mut build = Build::new(facts);
        build.unit();
        add("systemd service", build);
    }
    if facts.nginx {
        let mut build = Build::new(facts);
        nginx(&mut build);
        add("Static site behind nginx", build);
    }
    let mut empty = Build::new(facts);
    empty.unknown_restart();
    add("Empty project", empty);
    found
}

pub(super) async fn detect(session: &Session, path: &RemotePath) -> Result<Vec<Proposal>> {
    path.check()?;
    let probe = session.probe().await?;
    let script = Script::new(LOOK).in_folder(path)?;
    let text = session.job("Look for a project", script).text().await?;
    let mut facts = Facts::parse(&text);
    facts.sudo = if probe.uid == 0 { "" } else { "sudo " };
    let docker = match session.server().container_command.as_str() {
        "" if probe.has("docker") && !probe.docker_direct && probe.uid != 0 => "sudo docker",
        "" if !probe.has("docker") && probe.has("podman") => "podman",
        "" => "docker",
        chosen => chosen,
    }
    .to_owned();
    facts.compose = format!("{docker} compose");
    if facts.has("package.json") && probe.has("pm2") {
        // A list with the environment of every app, so it is not written to the log.
        let job = session.job("List the apps of pm2", Script::new(PM2));
        facts.read_pm2(&job.text().await?);
    }
    Ok(proposals(&facts, &session.id(), &path.to_text()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str, pm2: &str) -> Vec<Proposal> {
        let mut facts = Facts::parse(text);
        facts.sudo = "sudo ";
        facts.compose = "docker compose".into();
        facts.read_pm2(pm2);
        proposals(&facts, "s", "/srv/shop")
    }

    fn scripts(proposal: &Proposal) -> Vec<&str> {
        let commands = &proposal.project.commands;
        commands.iter().map(|c| c.script.as_str()).collect()
    }

    #[test]
    fn node_with_pm2_uses_the_names_of_its_apps() {
        let text = "here=/srv/shop\nfile=package.json\nfile=package-lock.json\nbranch=main\npackage={ \"scripts\": { \"build\": \"vite\" } }\n";
        let pm2 = "Welcome [1]\nVYRON-LIST\n[{\"name\":\"shop web\",\"pm2_env\":{\"pm_cwd\":\"/srv/shop\"}},{\"name\":\"other\",\"pm2_env\":{\"pm_cwd\":\"/srv/shop2\"}}]\nbye";
        let found = found(text, pm2);
        assert_eq!(found[0].stack, "Node");
        assert_eq!(
            scripts(&found[0]),
            [
                "npm ci",
                "npm run build",
                "pm2 reload 'shop web' --update-env",
                "pm2 list",
                "pm2 logs 'shop web' --lines 200",
            ]
        );
        // Pull, install, build, reload.
        assert_eq!(found[0].project.pipeline.len(), 4);
        found[0].project.clone().validate().unwrap();
    }

    #[test]
    fn units_belong_to_the_folder_they_work_in() {
        let text = "here=/srv/shop\nfile=manage.py\nfile=requirements.txt\nfile=venv/bin/python\nbranch=\n\
            unit=other.service|WorkingDirectory=/srv/shop2\n\
            unit=shop.service|WorkingDirectory=/srv/shop\nunit=shop.service|ExecReload=/bin/kill -HUP $MAINPID\n";
        let found = found(text, "");
        assert_eq!(found[0].stack, "Django");
        let all = scripts(&found[0]);
        assert!(all.contains(&"venv/bin/python -m pip install -r requirements.txt"));
        assert!(all.contains(&"sudo systemctl reload shop.service"));
        // Without a repository nothing is pulled.
        assert!(
            found[0]
                .project
                .pipeline
                .iter()
                .all(|s| s.work != Work::Pull)
        );
        assert_eq!(found[1].stack, "systemd service");
    }

    #[test]
    fn every_proposal_can_be_saved_or_says_what_is_missing() {
        let text = "here=/srv/shop\nbranch=main\nfile=compose.yaml\nfile=artisan\nfile=composer.json\nfile=wp-config.php\nfile=Gemfile\nfile=bin/rails\nfile=package.json\nfpm=php8.4-fpm.service\nroot=  root /srv/shop/public;\nunit=shop.service|ExecStart=/srv/shop/run\n";
        let found = found(text, "");
        assert_eq!(found.len(), 8);
        for proposal in &found {
            let result = proposal.project.clone().validate();
            assert_eq!(
                result.is_ok(),
                proposal.stack != "Empty project",
                "{}",
                proposal.stack
            );
        }
    }
}
