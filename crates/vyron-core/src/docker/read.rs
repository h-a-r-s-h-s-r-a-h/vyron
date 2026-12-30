//! Reading what Docker and Podman print. Podman follows Docker with small differences.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Container {
    pub id: String,
    pub name: String,
    pub image: String,
    pub image_id: String,
    pub created: String,
    /// `running`, `exited`, `paused`, `restarting`, `created`, `dead`
    pub state: String,
    /// `healthy`, `unhealthy` or `starting`, when it has a health check.
    pub health: Option<String>,
    pub exit: i64,
    pub out_of_memory: bool,
    pub error: String,
    pub started: String,
    pub finished: String,
    pub restarts: i64,
    pub ports: Vec<Port>,
    pub networks: Vec<String>,
    pub mounts: Vec<Mount>,
    /// The compose stack and service it belongs to.
    pub stack: Option<String>,
    pub service: Option<String>,
    pub restart_policy: String,
    /// Limits; 0 is none.
    pub memory_limit: f64,
    pub cpu_limit: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Port {
    /// `80/tcp`
    pub inside: String,
    pub address: String,
    pub port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Mount {
    /// `volume`, `bind`, `tmpfs`
    pub kind: String,
    pub name: Option<String>,
    pub source: String,
    pub target: String,
    pub writable: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Stack {
    pub name: String,
    pub folder: String,
    pub files: Vec<String>,
    pub env_files: Vec<String>,
    /// `running`, `partly`, `stopped`, or `new` when nothing was created yet.
    pub state: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Stats {
    pub id: String,
    /// Percent of one processor.
    pub cpu: f64,
    /// Bytes.
    pub memory: f64,
    pub memory_limit: f64,
    pub received: f64,
    pub sent: f64,
    pub read: f64,
    pub written: f64,
    pub processes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Image {
    pub id: String,
    pub repository: Option<String>,
    pub tag: Option<String>,
    pub size: f64,
    pub created: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Volume {
    pub name: String,
    pub driver: String,
    pub folder: String,
    pub created: String,
    pub stack: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Network {
    pub id: String,
    pub name: String,
    pub driver: String,
    pub subnets: Vec<String>,
    pub internal: bool,
    pub stack: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Usage {
    pub kind: String,
    pub total: u32,
    pub active: u32,
    pub size: f64,
    pub reclaimable: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Table {
    pub titles: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// A field under one of several names.
fn field<'a>(value: &'a Value, names: &[&str]) -> &'a Value {
    names
        .iter()
        .map(|name| &value[*name])
        .find(|value| !value.is_null())
        .unwrap_or(&Value::Null)
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn some_text(value: &Value) -> Option<String> {
    Some(text(value)).filter(|text| !text.is_empty())
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

/// `1.707MiB`, `12.7MB`, `8.75 MB`, `0B`
pub(super) fn bytes(text: &str) -> f64 {
    let text = text.trim();
    let end = text
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(end);
    let unit = unit.trim().to_ascii_lowercase();
    let step: f64 = if unit.contains('i') { 1024.0 } else { 1000.0 };
    let power = match unit.chars().next() {
        Some('k') => 1,
        Some('m') => 2,
        Some('g') => 3,
        Some('t') => 4,
        _ => 0,
    };
    number.parse::<f64>().unwrap_or(0.0) * step.powi(power)
}

const PROJECT: &str = "com.docker.compose.project";

fn stack_of(labels: &Value) -> Option<String> {
    some_text(&labels[PROJECT])
}

fn container(value: &Value) -> Container {
    let state = &value["State"];
    let labels = &value["Labels"];
    let ports = value["Ports"].as_object().into_iter().flatten();
    let mut ports: Vec<Port> = ports
        .flat_map(|(inside, places)| {
            list(places).iter().map(|place| Port {
                inside: inside.clone(),
                address: text(&place["HostIp"]),
                port: text(&place["HostPort"]).parse().unwrap_or(0),
            })
        })
        .collect();
    // Every port is listed again for IPv6.
    ports.sort_by(|a, b| (a.port, &a.inside, &a.address).cmp(&(b.port, &b.inside, &b.address)));
    ports.dedup_by(|b, a| {
        a.port == b.port && a.inside == b.inside && a.address == "0.0.0.0" && b.address == "::"
    });
    Container {
        id: text(&value["Id"]),
        name: text(&value["Name"]).trim_start_matches('/').to_owned(),
        image: text(&value["ImageName"]),
        image_id: text(&value["Image"])
            .trim_start_matches("sha256:")
            .to_owned(),
        created: text(&value["Created"]),
        state: text(&state["Status"]).to_lowercase(),
        health: some_text(&field(state, &["Health", "Healthcheck"])["Status"])
            .filter(|status| status != "none"),
        exit: state["ExitCode"].as_i64().unwrap_or(0),
        out_of_memory: state["OOMKilled"].as_bool().unwrap_or(false),
        error: text(&state["Error"]),
        started: text(&state["StartedAt"]),
        finished: text(&state["FinishedAt"]),
        restarts: value["RestartCount"].as_i64().unwrap_or(0),
        ports,
        networks: value["Networks"]
            .as_object()
            .map(|networks| networks.keys().cloned().collect())
            .unwrap_or_default(),
        mounts: list(&value["Mounts"])
            .iter()
            .map(|mount| Mount {
                kind: text(&mount["Type"]),
                name: some_text(&mount["Name"]),
                source: text(&mount["Source"]),
                target: text(&mount["Destination"]),
                writable: mount["RW"].as_bool().unwrap_or(true),
            })
            .collect(),
        stack: stack_of(labels),
        service: some_text(&labels["com.docker.compose.service"]),
        restart_policy: some_text(&value["RestartPolicy"]["Name"])
            .unwrap_or_else(|| "no".to_owned()),
        memory_limit: value["Memory"].as_f64().unwrap_or(0.0),
        cpu_limit: value["NanoCpus"].as_f64().unwrap_or(0.0) / 1e9,
    }
}

fn split_paths(value: &Value) -> Vec<String> {
    text(value)
        .split(',')
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A container that ran once and ended well is as it should be, unless it has to stay up.
fn is_fine(container: &Container) -> bool {
    match container.state.as_str() {
        "running" => container.health.as_deref() != Some("unhealthy"),
        "exited" => {
            container.exit == 0 && matches!(container.restart_policy.as_str(), "no" | "on-failure")
        }
        _ => false,
    }
}

/// The answer of `list.sh`: one container per line.
pub(super) fn containers(text: &str) -> (Vec<Container>, Vec<Stack>) {
    let mut found = Vec::new();
    let mut stacks: BTreeMap<String, Stack> = BTreeMap::new();
    for value in text
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
    {
        let container = container(&value);
        if let Some(name) = &container.stack {
            let labels = &value["Labels"];
            let label = |name: &str| &labels[format!("{PROJECT}.{name}")];
            stacks.entry(name.clone()).or_insert_with(|| Stack {
                name: name.clone(),
                folder: self::text(label("working_dir")),
                files: split_paths(label("config_files")),
                env_files: split_paths(label("environment_file")),
                state: "stopped",
            });
        }
        found.push(container);
    }
    for stack in stacks.values_mut() {
        let own = || {
            found
                .iter()
                .filter(|container| container.stack.as_ref() == Some(&stack.name))
        };
        let runs =
            own().any(|container| matches!(container.state.as_str(), "running" | "restarting"));
        stack.state = match (runs, own().all(is_fine)) {
            (true, true) => "running",
            (true, false) => "partly",
            (false, _) => "stopped",
        };
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    (found, stacks.into_values().collect())
}

/// Lines with fields between tabs.
fn rows<const N: usize>(text: &str) -> impl Iterator<Item = [&str; N]> {
    text.lines().filter_map(|line| {
        let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
        fields.try_into().ok()
    })
}

pub(super) const STATS: &str =
    "{{.ID}}\t{{.CPUPerc}}\t{{.MemUsage}}\t{{.NetIO}}\t{{.BlockIO}}\t{{.PIDs}}";

pub(super) fn stats(text: &str) -> Vec<Stats> {
    let pair = |text: &str| {
        let (a, b) = text.split_once('/').unwrap_or((text, ""));
        (bytes(a), bytes(b))
    };
    rows(text)
        .map(|[id, cpu, memory, network, disk, processes]| {
            let (memory, memory_limit) = pair(memory);
            let (received, sent) = pair(network);
            let (read, written) = pair(disk);
            Stats {
                id: id.to_owned(),
                cpu: cpu.trim_end_matches('%').parse().unwrap_or(0.0),
                memory,
                memory_limit,
                received,
                sent,
                read,
                written,
                processes: processes.parse().unwrap_or(0),
            }
        })
        .collect()
}

pub(super) const IMAGES: &str = "{{.ID}}\t{{.Repository}}\t{{.Tag}}\t{{.Size}}\t{{.CreatedAt}}";

pub(super) fn images(text: &str) -> Vec<Image> {
    let named = |name: &str| (name != "<none>" && !name.is_empty()).then(|| name.to_owned());
    rows(text)
        .map(|[id, repository, tag, size, created]| Image {
            id: id.trim_start_matches("sha256:").to_owned(),
            repository: named(repository),
            tag: named(tag),
            size: bytes(size),
            created: created.to_owned(),
        })
        .collect()
}

pub(super) fn volumes(value: &Value) -> Vec<Volume> {
    list(value)
        .iter()
        .map(|volume| Volume {
            name: text(&volume["Name"]),
            driver: text(&volume["Driver"]),
            folder: text(&volume["Mountpoint"]),
            created: text(&volume["CreatedAt"]),
            stack: stack_of(&volume["Labels"]),
        })
        .collect()
}

pub(super) fn networks(value: &Value) -> Vec<Network> {
    list(value)
        .iter()
        .map(|network| {
            let ranges = match &network["IPAM"]["Config"] {
                Value::Null => &network["subnets"],
                config => config,
            };
            Network {
                id: text(field(network, &["Id", "id"])),
                name: text(field(network, &["Name", "name"])),
                driver: text(field(network, &["Driver", "driver"])),
                subnets: list(ranges)
                    .iter()
                    .filter_map(|range| some_text(field(range, &["Subnet", "subnet"])))
                    .collect(),
                internal: field(network, &["Internal", "internal"])
                    .as_bool()
                    .unwrap_or(false),
                stack: stack_of(field(network, &["Labels", "labels"])),
            }
        })
        .collect()
}

/// `docker system df`, one JSON object per line.
pub(super) fn usage(text: &str) -> Vec<Usage> {
    let count = |value: &Value| self::text(value).parse().unwrap_or(0);
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .map(|value| Usage {
            kind: self::text(&value["Type"]),
            total: count(&value["TotalCount"]),
            active: count(&value["Active"]),
            size: bytes(&self::text(&value["Size"])),
            // `1.2GB (40%)`
            reclaimable: bytes(
                self::text(&value["Reclaimable"])
                    .split(' ')
                    .next()
                    .unwrap_or_default(),
            ),
        })
        .collect()
}

/// `docker top`: a line of titles, then one line per program. The last field has spaces.
pub(super) fn table(text: &str) -> Table {
    let mut lines = text.lines();
    let titles: Vec<String> = lines
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let count = titles.len();
    let rows = lines
        .map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            let (head, tail) = words.split_at(words.len().min(count.saturating_sub(1)));
            let mut row: Vec<String> = head.iter().map(|word| (*word).to_owned()).collect();
            row.push(tail.join(" "));
            row
        })
        .collect();
    Table { titles, rows }
}
