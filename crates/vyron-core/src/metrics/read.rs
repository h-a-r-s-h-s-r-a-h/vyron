//! Reads what the scripts print: files and tables under `==> name <==` headings.

use std::collections::{BTreeMap, HashMap};

/// The lines under each heading. A heading that comes twice counts once, so that text of a
/// program cannot replace what was read before.
pub(crate) fn sections(text: &str) -> HashMap<&str, Vec<&str>> {
    let mut found: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut lines: Vec<&str> = Vec::new();
    let mut name = "";
    let mut keep = |name, lines: Vec<_>| {
        found.entry(name).or_insert(lines);
    };
    for line in text.split('\n') {
        if let Some(heading) = line
            .strip_prefix("==> ")
            .and_then(|rest| rest.strip_suffix(" <=="))
        {
            keep(name, std::mem::take(&mut lines));
            name = heading;
        } else if !line.is_empty() {
            lines.push(line);
        }
    }
    keep(name, lines);
    found
}

pub(crate) fn number<T: std::str::FromStr + Default>(text: Option<&str>) -> T {
    text.and_then(|text| text.trim().parse().ok())
        .unwrap_or_default()
}

/// Counters of one disk since the start of the server.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Disk {
    pub operations: f64,
    pub read: f64,
    pub written: f64,
    pub waited: f64,
    pub busy: f64,
}

/// Counters of one network card.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Card {
    pub received: f64,
    pub sent: f64,
    pub errors: f64,
    pub drops: f64,
}

/// A mounted file system.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Mount {
    pub path: String,
    pub device: String,
    pub kind: String,
    /// Bytes.
    pub size: f64,
    pub used: f64,
    pub available: f64,
    /// As `df` counts it: without what is reserved for root.
    pub percent: f64,
    pub inodes: f64,
    pub inodes_used: f64,
    /// Hours until it is full at the present pace.
    pub hours_left: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Raid {
    pub name: String,
    pub level: String,
    /// `[UU]`: one letter per disk.
    pub disks: String,
    pub healthy: bool,
    /// `recovery = 12.6%`
    pub activity: Option<String>,
}

/// The slow part of a reading.
#[derive(Debug, Clone, Default)]
pub(super) struct Slow {
    pub mounts: Vec<Mount>,
    pub zombies: u32,
    pub stuck: u32,
    /// Bytes of a memory page.
    pub page: f64,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Reading {
    pub uptime: f64,
    /// user, nice, system, idle, iowait, irq, softirq, steal; the first entry is the total.
    pub cpu: Vec<[f64; 8]>,
    pub running: u32,
    pub blocked: u32,
    pub load: [f64; 3],
    /// Bytes.
    pub memory: HashMap<String, f64>,
    pub kernel: HashMap<String, f64>,
    pub disks: BTreeMap<String, Disk>,
    pub cards: BTreeMap<String, Card>,
    pub tcp: HashMap<String, f64>,
    /// Share of the last ten seconds in which something waited: CPU, memory, disks.
    pub pressure: Option<[f64; 3]>,
    pub open_files: Option<(f64, f64)>,
    pub max_processes: Option<f64>,
    pub processes: f64,
    pub connections: Option<(f64, f64)>,
    pub raids: Vec<Raid>,
    pub slow: Option<Slow>,
}

fn floats(line: &str) -> impl Iterator<Item = f64> {
    line.split_whitespace().map(|word| number(Some(word)))
}

/// Whether a block device is a disk, and not a part of one or something on top of one.
fn is_disk(name: &str, all: &[&str]) -> bool {
    const LAYERS: [&str; 7] = ["loop", "ram", "zram", "dm-", "md", "sr", "fd"];
    let part_of = |disk: &&str| {
        name.strip_prefix(*disk).is_some_and(|rest| {
            let digits = if disk.ends_with(|c: char| c.is_ascii_digit()) {
                rest.strip_prefix('p').unwrap_or_default()
            } else {
                rest
            };
            !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
        })
    };
    !LAYERS.iter().any(|layer| name.starts_with(layer)) && !all.iter().any(part_of)
}

/// Tables whose first line has the names and whose second line has the values.
fn pairs(lines: &[&str], table: &str, into: &mut HashMap<String, f64>) {
    let mut rows = lines.iter().filter_map(|line| line.strip_prefix(table));
    if let (Some(names), Some(values)) = (rows.next(), rows.next()) {
        into.extend(
            names
                .split_whitespace()
                .map(str::to_owned)
                .zip(floats(values)),
        );
    }
}

/// File systems that hold no files of their own.
fn is_pseudo(kind: &str, device: &str, path: &str) -> bool {
    const KINDS: [&str; 14] = [
        "tmpfs", "devtmpfs", "squashfs", "proc", "sysfs", "efivarfs", "devfs", "ramfs", "cgroup",
        "cgroup2", "iso9660", "udf", "nsfs", "autofs",
    ];
    // Inside a container the root is an overlay, and single files are mounted into /etc.
    KINDS.contains(&kind)
        || (KINDS.contains(&device) || device == "shm")
        || (path != "/" && (kind == "overlay" || device == "overlay"))
        || ["/etc/", "/proc/", "/sys/", "/dev/", "/snap/"]
            .iter()
            .any(|start| path.starts_with(start))
}

/// One line of `df -P`: device, perhaps the type, size, used, free, percent, path.
struct Row<'a> {
    device: &'a str,
    kind: &'a str,
    numbers: [f64; 3],
    path: &'a str,
}

fn df<'a>(lines: &[&'a str]) -> Vec<Row<'a>> {
    let typed = lines.first().is_some_and(|line| line.contains(" Type "));
    let row = |line: &'a str| {
        let mut rest = line;
        let mut word = || {
            let start = rest.trim_start();
            let (word, after) = start.split_once(char::is_whitespace)?;
            rest = after;
            Some(word)
        };
        let device = word()?;
        let kind = if typed { word()? } else { "" };
        let numbers = [
            number(Some(word()?)),
            number(Some(word()?)),
            number(Some(word()?)),
        ];
        word()?;
        Some(Row {
            device,
            kind,
            numbers,
            path: rest.trim_start(),
        })
    };
    lines.iter().skip(1).filter_map(|line| row(line)).collect()
}

fn mounts(disks: &[&str], inodes: &[&str]) -> Vec<Mount> {
    let inodes = df(inodes);
    let mut found: Vec<Mount> = Vec::new();
    for row in df(disks) {
        let [size, used, available] = row.numbers.map(|blocks| blocks * 1024.0);
        if size == 0.0 || is_pseudo(row.kind, row.device, row.path) {
            continue;
        }
        let [inodes, inodes_used, _] = inodes
            .iter()
            .find(|entry| entry.path == row.path)
            .map(|entry| entry.numbers)
            .unwrap_or_default();
        let mount = Mount {
            path: row.path.to_owned(),
            device: row.device.to_owned(),
            kind: row.kind.to_owned(),
            size,
            used,
            available,
            percent: if used + available > 0.0 {
                used / (used + available) * 100.0
            } else {
                0.0
            },
            inodes,
            inodes_used,
            hours_left: None,
        };
        // The same file system in several places counts once, at the shortest path.
        match found.iter_mut().find(|known| known.device == mount.device) {
            Some(known) if known.path.len() > mount.path.len() => *known = mount,
            Some(_) => {}
            None => found.push(mount),
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

fn raids(lines: &[&str]) -> Vec<Raid> {
    let mut found: Vec<Raid> = Vec::new();
    for line in lines {
        if let Some((name, rest)) = line.split_once(" : ")
            && name.starts_with("md")
        {
            found.push(Raid {
                name: name.to_owned(),
                level: rest
                    .split_whitespace()
                    .find(|word| word.starts_with("raid") || *word == "linear")
                    .unwrap_or_default()
                    .to_owned(),
                healthy: rest.starts_with("active") && !rest.contains("(F)"),
                ..Raid::default()
            });
        } else if let Some(raid) = found.last_mut() {
            if let Some(disks) = line
                .split_whitespace()
                .last()
                .filter(|word| word.starts_with('[') && word.contains(['U', '_']))
            {
                disks.clone_into(&mut raid.disks);
                raid.healthy &= !disks.contains('_');
            }
            if let Some(activity) = line
                .split("] ")
                .last()
                .filter(|_| line.contains("% ("))
                .and_then(|text| text.split(" (").next())
            {
                raid.activity = Some(activity.trim().to_owned());
            }
        }
    }
    found
}

impl Reading {
    /// Nothing when the server has no `/proc` that can be read.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let found = sections(text);
        let lines = |name: &str| found.get(name).map(Vec::as_slice).unwrap_or_default();
        let first = |name: &str| lines(name).first().copied();
        let mut reading = Self {
            uptime: number(first("/proc/uptime")?.split_whitespace().next()),
            ..Self::default()
        };
        for line in lines("/proc/stat") {
            let mut words = line.split_whitespace();
            let name = words.next().unwrap_or_default();
            if name.starts_with("cpu") {
                let mut times = [0.0; 8];
                for (time, word) in times.iter_mut().zip(words) {
                    *time = number(Some(word));
                }
                reading.cpu.push(times);
            } else if name == "procs_running" {
                reading.running = number(words.next());
            } else if name == "procs_blocked" {
                reading.blocked = number(words.next());
            }
        }
        for line in lines("/proc/meminfo") {
            if let Some((name, value)) = line.split_once(':') {
                let value: f64 = number(value.split_whitespace().next());
                reading.memory.insert(name.to_owned(), value * 1024.0);
            }
        }
        for line in lines("/proc/vmstat") {
            if let Some((name, value)) = line.split_once(' ') {
                reading.kernel.insert(name.to_owned(), number(Some(value)));
            }
        }
        if let Some(line) = first("/proc/loadavg") {
            let mut words = line.split_whitespace();
            for load in &mut reading.load {
                *load = number(words.next());
            }
            reading.processes = number(words.next().and_then(|word| word.split('/').nth(1)));
        }
        reading.read_devices(lines("/proc/diskstats"), lines("/proc/net/dev"));
        pairs(lines("/proc/net/snmp"), "Tcp:", &mut reading.tcp);
        pairs(lines("/proc/net/netstat"), "TcpExt:", &mut reading.tcp);
        let pressure = |name| {
            first(name)?
                .split_whitespace()
                .find_map(|word| word.strip_prefix("avg10=")?.parse().ok())
        };
        reading.pressure = pressure("/proc/pressure/cpu").map(|cpu| {
            [
                cpu,
                pressure("/proc/pressure/memory").unwrap_or(0.0),
                pressure("/proc/pressure/io").unwrap_or(0.0),
            ]
        });
        reading.open_files = first("/proc/sys/fs/file-nr").map(|line| {
            let values: Vec<f64> = floats(line).collect();
            (
                values.first().copied().unwrap_or(0.0),
                values.last().copied().unwrap_or(0.0),
            )
        });
        reading.max_processes = first("/proc/sys/kernel/pid_max").map(|line| number(Some(line)));
        reading.connections = first("/proc/sys/net/netfilter/nf_conntrack_count")
            .zip(first("/proc/sys/net/netfilter/nf_conntrack_max"))
            .map(|(count, max)| (number(Some(count)), number(Some(max))));
        reading.raids = raids(lines("/proc/mdstat"));
        if found.contains_key("states") {
            let count = |letter| {
                let count = lines("states")
                    .iter()
                    .filter(|line| **line == letter)
                    .count();
                u32::try_from(count).unwrap_or(u32::MAX)
            };
            reading.slow = Some(Slow {
                mounts: mounts(lines("disks"), lines("inodes")),
                zombies: count("Z"),
                stuck: count("D"),
                page: first("page").map_or(4096.0, |line| number(Some(line))),
            });
        }
        Some(reading)
    }

    fn read_devices(&mut self, disks: &[&str], cards: &[&str]) {
        let rows: Vec<Vec<&str>> = disks
            .iter()
            .map(|line| line.split_whitespace().collect())
            .collect();
        let names: Vec<&str> = rows.iter().filter_map(|row| row.get(2).copied()).collect();
        for row in &rows {
            let Some(name) = row.get(2).filter(|name| is_disk(name, &names)) else {
                continue;
            };
            let at = |index: usize| -> f64 { number(row.get(index).copied()) };
            let disk = Disk {
                operations: at(3) + at(7),
                // A sector is always 512 bytes here.
                read: at(5) * 512.0,
                written: at(9) * 512.0,
                waited: at(6) + at(10),
                busy: at(12),
            };
            // Slots without a disk never did anything.
            if disk.operations > 0.0 {
                self.disks.insert((*name).to_owned(), disk);
            }
        }
        for (name, rest) in cards.iter().filter_map(|line| line.split_once(':')) {
            let name = name.trim();
            let values: Vec<f64> = floats(rest).collect();
            if name == "lo" || name.starts_with("veth") || values.len() < 12 {
                continue;
            }
            self.cards.insert(
                name.to_owned(),
                Card {
                    received: values[0],
                    sent: values[8],
                    errors: values[2] + values[10],
                    drops: values[3] + values[11],
                },
            );
        }
    }

    pub(super) fn memory(&self, name: &str) -> f64 {
        self.memory.get(name).copied().unwrap_or(0.0)
    }

    /// Memory that can still be had. Kernels before 3.14 do not say.
    pub(super) fn available(&self) -> f64 {
        self.memory.get("MemAvailable").copied().unwrap_or_else(|| {
            self.memory("MemFree") + self.memory("Buffers") + self.memory("Cached")
        })
    }
}

/// Cards whose traffic also passes through another card.
pub(super) fn is_virtual_card(name: &str) -> bool {
    [
        "docker", "br-", "virbr", "tun", "tap", "wg", "cni", "flannel", "cali", "lxc",
    ]
    .iter()
    .any(|start| name.starts_with(start))
}
