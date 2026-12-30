//! Which databases a server has.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Deserializer;

use crate::core::Session;
use crate::docker::Place;
use crate::error::Result;
use crate::store::Engine;

pub(super) const ENGINES: [(u16, Engine); 4] = [
    (3306, Engine::Mysql),
    (5432, Engine::Postgres),
    (27017, Engine::Mongo),
    (6379, Engine::Redis),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Found {
    pub engine: Engine,
    /// Empty for a service of the server.
    pub container: String,
    pub image: String,
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Deserialize)]
struct Published {
    #[serde(rename = "HostPort")]
    port: String,
}

#[derive(Debug, Deserialize)]
struct Network {
    #[serde(rename = "IPAddress")]
    address: Option<String>,
}

type Ports = BTreeMap<String, Option<Vec<Published>>>;
type Networks = BTreeMap<String, Network>;

/// Reads one container. Also returns the ports it has on the server.
fn container(line: &str) -> Option<(Vec<Found>, Vec<u16>)> {
    // Four values of JSON after each other; names may contain spaces.
    let mut values = Deserializer::from_str(line).into_iter::<serde_json::Value>();
    let name = values.next()?.ok()?;
    let image = values.next()?.ok()?;
    let ports: Ports = serde_json::from_value(values.next()?.ok()?).unwrap_or_default();
    let networks: Networks = serde_json::from_value(values.next()?.ok()?).unwrap_or_default();
    let address = networks
        .into_values()
        .filter_map(|network| network.address)
        .find(|address| !address.is_empty());
    let published = |port: u16| -> Vec<u16> {
        ports
            .get(&format!("{port}/tcp"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|published| published.port.parse().ok())
            .collect()
    };
    let mut found = Vec::new();
    let mut taken = Vec::new();
    for (port, engine) in ENGINES {
        if !ports.contains_key(&format!("{port}/tcp")) {
            continue;
        }
        let on_server = published(port);
        // The address inside works everywhere but in engines that run without rights.
        let (host, port) = match (&address, on_server.first()) {
            (Some(address), _) => (address.clone(), port),
            (None, Some(published)) => ("127.0.0.1".to_owned(), *published),
            (None, None) => (String::new(), port),
        };
        taken.extend(on_server);
        found.push(Found {
            engine,
            container: name.as_str()?.trim_start_matches('/').to_owned(),
            image: image.as_str()?.to_owned(),
            host,
            port,
        });
    }
    Some((found, taken))
}

/// Returns what was found, and why containers could not be looked at.
fn parse(text: &str) -> (Vec<Found>, Option<String>) {
    let mut found = Vec::new();
    let mut taken = BTreeSet::new();
    let mut own = BTreeSet::new();
    let mut refused = None;
    for line in text.lines() {
        match line.split_once(' ') {
            Some(("port" | "socket", port)) => own.extend(port.parse::<u16>().ok()),
            Some(("refused", why)) => refused = Some(why.trim().to_owned()),
            Some(("container", rest)) => {
                if let Some((databases, ports)) = container(rest) {
                    found.extend(databases);
                    taken.extend(ports);
                }
            }
            _ => {}
        }
    }
    found.sort_by(|a: &Found, b: &Found| a.container.cmp(&b.container));
    let services = ENGINES
        .iter()
        .filter(|(port, _)| own.contains(port) && !taken.contains(port))
        .map(|(port, engine)| Found {
            engine: *engine,
            container: String::new(),
            image: String::new(),
            host: "127.0.0.1".to_owned(),
            port: *port,
        });
    let all = services.chain(found).collect();
    (all, refused)
}

pub(super) async fn find(
    session: &Session,
    place: Place,
    containers: bool,
) -> Result<(Vec<Found>, Option<String>)> {
    let script = place
        .script("")
        .set("containers", if containers { "yes" } else { "no" })?
        .text(include_str!("find.sh"));
    let text = session
        .job("Look for databases", script)
        .root(containers && place.root)
        .limit(30)
        .text()
        .await?;
    Ok(parse(&text))
}

/// Quick info about one database server.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub(super) struct Info {
    pub version: String,
    pub uptime: u64,
    pub connections: u64,
    pub most_connections: u64,
    pub databases: Vec<Size>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(super) struct Size {
    pub name: String,
    /// Unknown when this user may not look into it.
    pub bytes: Option<u64>,
}

pub(super) fn info(text: &str) -> Info {
    let mut info = Info::default();
    for line in text.lines() {
        let mut columns = line.split('\t');
        let (name, value) = (columns.next(), columns.next().unwrap_or_default());
        let number = value.parse().unwrap_or_default();
        match name {
            Some("version") => value.clone_into(&mut info.version),
            Some("Uptime") => info.uptime = number,
            Some("Threads_connected") => info.connections = number,
            Some("most") => info.most_connections = number,
            Some("database") => info.databases.push(Size {
                name: value.to_owned(),
                bytes: columns.next().and_then(|size| size.parse().ok()),
            }),
            _ => {}
        }
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services_and_containers_are_told_apart() {
        let text = r#"port 3306
port 5432
socket 3306
container "/shop db" "postgres:18" {"5432/tcp":[{"HostIp":"0.0.0.0","HostPort":"5432"}]} {"shop":{"IPAddress":"172.18.0.2"}}
container "/cache" "redis:8" {"6379/tcp":null} {"none":{"IPAddress":""}}
container "/rootless" "mysql:8" {"3306/tcp":[{"HostIp":"","HostPort":"33060"}]} {}
container "/web" "nginx" {"80/tcp":null} {"a":{"IPAddress":"172.18.0.3"}}
"#;
        let (found, refused) = parse(text);
        assert_eq!(refused, None);
        let brief: Vec<_> = found
            .iter()
            .map(|f| (f.engine, f.container.as_str(), f.host.as_str(), f.port))
            .collect();
        assert_eq!(
            brief,
            [
                // 5432 belongs to the container that published it.
                (Engine::Mysql, "", "127.0.0.1", 3306),
                (Engine::Redis, "cache", "", 6379),
                (Engine::Mysql, "rootless", "127.0.0.1", 33060),
                (Engine::Postgres, "shop db", "172.18.0.2", 5432),
            ]
        );
        let (_, refused) = parse("refused permission denied while trying to connect");
        assert!(refused.unwrap().contains("permission denied"));
    }

    #[test]
    fn info_is_read() {
        let info = info(
            "version\t8.4.3\nmost\t151\nThreads_connected\t2\nUptime\t99\ndatabase\tshop\t4096\ndatabase\tother\t\n",
        );
        assert_eq!((info.connections, info.most_connections), (2, 151));
        assert_eq!((info.version.as_str(), info.uptime), ("8.4.3", 99));
        assert_eq!(info.databases[0].bytes, Some(4096));
        assert_eq!(info.databases[1].bytes, None);
    }
}
