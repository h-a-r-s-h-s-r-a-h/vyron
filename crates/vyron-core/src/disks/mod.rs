//! Disks: what is mounted, what fills it, and what can go.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Session, json};
use crate::error::Result;
use crate::files::RemotePath;
use crate::metrics::sections;
use crate::ssh::Script;

/// What can be removed without losing anything of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Waste {
    /// Downloaded packages that are installed.
    Packages,
    /// Older entries of the journal.
    Journal,
    /// Compressed older versions of log files.
    Logs,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    List {
        #[serde(default)]
        root: bool,
    },
    /// What is in a folder, the largest first, and the largest files below it.
    Largest {
        path: RemotePath,
        #[serde(default)]
        root: bool,
    },
    /// How much could be won.
    Waste,
    Clean {
        what: Waste,
    },
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Mount {
    device: String,
    kind: String,
    folder: String,
    size: u64,
    used: u64,
    options: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Swap {
    name: String,
    size: u64,
    used: u64,
}

/// A file that was deleted, but a program still has it open.
#[derive(Debug, PartialEq, Eq, Serialize)]
struct Held {
    pid: u32,
    program: String,
    path: String,
    size: u64,
}

#[derive(Debug, Serialize)]
struct Disks {
    mounts: Vec<Mount>,
    swap: Vec<Swap>,
    held: Vec<Held>,
    /// As `lsblk` prints them.
    devices: String,
    /// As `fdisk -l` prints them; only root may see them.
    partitions: String,
    /// What is wrong in `/etc/fstab`. Nothing when it cannot be checked.
    fstab: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Item {
    path: String,
    size: u64,
    folder: bool,
}

/// `/proc/mounts` writes a space as `\040`.
fn unescape(text: &str) -> String {
    text.replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\134", "\\")
}

fn read(text: &str) -> Disks {
    let found = sections(text);
    let lines = |name: &str| found.get(name).map(Vec::as_slice).unwrap_or_default();
    let number = |word: Option<&str>| word.and_then(|w| w.parse::<u64>().ok()).unwrap_or(0);
    // Device, size, used, free, percent, folder: the folder may contain spaces.
    let sizes: Vec<(String, u64, u64)> = lines("sizes")
        .iter()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let (_, size, used) = (words.next()?, words.next(), words.next());
            let folder = words.skip(2).collect::<Vec<_>>().join(" ");
            Some((folder, number(size) * 1024, number(used) * 1024))
        })
        .collect();
    let mounts = lines("mounts")
        .iter()
        .filter_map(|line| {
            let words: Vec<&str> = line.split(' ').collect();
            let folder = unescape(words.get(1)?);
            let (_, size, used) = sizes.iter().find(|(name, ..)| *name == folder)?;
            Some(Mount {
                device: unescape(words[0]),
                kind: (*words.get(2)?).to_owned(),
                size: *size,
                used: *used,
                options: (*words.get(3)?).to_owned(),
                folder,
            })
        })
        .collect();
    let swap = lines("swap")
        .iter()
        .skip(1)
        .filter_map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            Some(Swap {
                name: (*words.first()?).to_owned(),
                size: number(words.get(2).copied()) * 1024,
                used: number(words.get(3).copied()) * 1024,
            })
        })
        .collect();
    let mut held: Vec<Held> = lines("held")
        .iter()
        .filter_map(|line| {
            let mut words = line.splitn(4, '|');
            Some(Held {
                pid: words.next()?.parse().ok()?,
                size: words.next()?.parse().ok()?,
                program: words.next()?.to_owned(),
                path: words.next()?.trim_end_matches(" (deleted)").to_owned(),
            })
        })
        .collect();
    held.sort_by_key(|held| std::cmp::Reverse(held.size));
    // The same file open twice counts once.
    held.dedup_by(|a, b| a.pid == b.pid && a.path == b.path);
    Disks {
        mounts,
        swap,
        held,
        devices: lines("devices").join("\n"),
        partitions: lines("partitions").join("\n"),
        fstab: found.get("fstab").map(|lines| lines.join("\n")),
    }
}

/// Lines of `size path`; `du` counts in kilobytes.
fn items(lines: &[&str], unit: u64, folder: bool, own: &str) -> Vec<Item> {
    let mut items: Vec<Item> = lines
        .iter()
        .filter_map(|line| {
            let (size, path) = line.split_once(['\t', ' '])?;
            let path = path.trim_start();
            (path.trim_end_matches('/') != own.trim_end_matches('/')).then(|| Item {
                path: path.replacen("//", "/", 1),
                size: size.parse::<u64>().unwrap_or(0) * unit,
                folder,
            })
        })
        .collect();
    items.sort_by_key(|item| std::cmp::Reverse(item.size));
    items
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        matches!(self, Self::Clean { .. })
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        match self {
            Self::List { root } => {
                let text = session
                    .job("Look at disks", Script::new(include_str!("list.sh")))
                    .root(root)
                    .text()
                    .await?;
                json(read(&text))
            }
            Self::Largest { path, root } => {
                path.check()?;
                let script = Script::default()
                    .set("p", &path)?
                    .text(include_str!("largest.sh"));
                let text = session
                    .job("Look for what is large", script)
                    .root(root)
                    .limit(900)
                    .text()
                    .await?;
                let found = sections(&text);
                let lines = |name: &str| found.get(name).map(Vec::as_slice).unwrap_or_default();
                let own = path.to_text();
                let mut inside = items(lines("folders"), 1024, true, &own);
                inside.extend(items(lines("here"), 1, false, &own));
                inside.sort_by_key(|item| std::cmp::Reverse(item.size));
                inside.truncate(200);
                json(serde_json::json!({
                    "inside": inside,
                    "files": items(lines("files"), 1, false, &own),
                    "hidden": lines("hidden").first().is_some_and(|count| *count != "0"),
                }))
            }
            Self::Waste => {
                let text = session
                    .job(
                        "Look for what can go",
                        Script::new(include_str!("waste.sh")),
                    )
                    .root(true)
                    .limit(300)
                    .text()
                    .await?;
                let sizes: Vec<Value> = text
                    .lines()
                    .filter_map(|line| {
                        let (what, size) = line.split_once(' ')?;
                        let size = size.parse::<u64>().ok()? * 1024;
                        Some(serde_json::json!({ "what": what, "size": size }))
                    })
                    .collect();
                json(sizes)
            }
            Self::Clean { what } => {
                let script = match what {
                    Waste::Packages => {
                        "if command -v apt-get >/dev/null 2>&1; then apt-get clean
elif command -v dnf >/dev/null 2>&1; then dnf -q clean packages
elif command -v apk >/dev/null 2>&1; then rm -f /var/cache/apk/*
else exit 1; fi"
                    }
                    Waste::Journal => "journalctl --rotate; journalctl -q --vacuum-size=100M",
                    Waste::Logs => {
                        r"find /var/log -xdev -type f \( -name '*.gz' -o -name '*.xz' -o -name '*.bz2' -o -name '*.zst' \) -exec rm -f {} +"
                    }
                };
                session
                    .job("Make room", Script::new(script))
                    .root(true)
                    .limit(600)
                    .done()
                    .await?;
                json(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_disks() {
        let found = read(
            "==> sizes <==\nFilesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 1000 400 600 40% /\n/dev/sdb1 2000 1 1999 1% /mnt/my disk\n==> mounts <==\n/dev/sda1 / ext4 rw,relatime 0 0\nproc /proc proc rw 0 0\n/dev/sdb1 /mnt/my\\040disk xfs ro 0 0\n==> swap <==\nFilename Type Size Used Priority\n/swapfile file 2048 1024 -2\n==> held <==\n7|100|nginx|/var/log/a b.log (deleted)\n8|900|java|/tmp/x (deleted)\n==> devices <==\nsda 10G\n",
        );
        let folders: Vec<_> = found.mounts.iter().map(|m| (&*m.folder, m.size)).collect();
        assert_eq!(folders, [("/", 1_024_000), ("/mnt/my disk", 2_048_000)]);
        assert_eq!(found.swap[0].used, 1_048_576);
        assert_eq!(found.held[0].program, "java");
        assert_eq!(found.held[1].path, "/var/log/a b.log");
        assert_eq!(found.fstab, None);
        let large = items(
            &["5\t/srv/a", "9\t/srv/b c", "20\t/srv/"],
            1024,
            true,
            "/srv",
        );
        assert_eq!(large[0].path, "/srv/b c");
        assert_eq!(large.len(), 2);
    }
}
