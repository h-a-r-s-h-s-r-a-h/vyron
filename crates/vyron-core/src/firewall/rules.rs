//! What a rule means, as far as it matters for the SSH port.

use std::net::IpAddr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Verdict {
    Allow,
    Deny,
    Reject,
    /// Allowed, but not too often in a short time.
    Limit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Rule {
    /// The rule as its program writes it; also what is deleted.
    pub id: String,
    pub verdict: Verdict,
    /// Only traffic to the server is checked for the SSH port.
    pub incoming: bool,
    /// `22`, `80,443`, `6000:6007`, the name of an application, or empty for all.
    pub port: String,
    /// `tcp`, `udp`, or empty for both.
    pub protocol: String,
    /// Empty for everybody.
    pub from: String,
    /// Which address or network card of the server; empty for all.
    pub to: String,
    pub comment: String,
    /// The ports of an application.
    pub opens: Vec<String>,
}

/// How this computer reaches the server, as the server sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Login {
    pub from: Option<IpAddr>,
    pub port: u16,
}

impl Login {
    /// Reads `SSH_CONNECTION`: address and port of the client, then of the server.
    pub(super) fn parse(text: &str, port: u16) -> Self {
        let words: Vec<&str> = text.split_whitespace().collect();
        Self {
            from: words
                .first()
                .and_then(|word| word.split('%').next()?.parse().ok()),
            port: words
                .get(3)
                .and_then(|word| word.parse().ok())
                .unwrap_or(port),
        }
    }
}

/// `22/tcp`, `80,443/tcp`, `6000:6007`, `1000-2000/udp`
fn contains(ports: &str, protocol: &str, port: u16) -> bool {
    let (ports, own) = ports.split_once('/').unwrap_or((ports, protocol));
    (own.is_empty() || own == "tcp")
        && ports.split(',').any(|part| {
            let (first, last) = part.split_once([':', '-']).unwrap_or((part, part));
            matches!((first.parse::<u16>(), last.parse::<u16>()), (Ok(first), Ok(last)) if (first..=last).contains(&port))
        })
}

fn in_network(address: IpAddr, network: &str) -> bool {
    let (base, length) = network.split_once('/').unwrap_or((network, ""));
    let same = |a: &[u8], b: &[u8]| {
        let bits = length.parse().unwrap_or(a.len() * 8);
        let (whole, rest) = (bits / 8, bits % 8);
        a.len() == b.len()
            && bits <= a.len() * 8
            && a[..whole] == b[..whole]
            && (rest == 0 || (a[whole] ^ b[whole]) >> (8 - rest) == 0)
    };
    match (address, base.parse()) {
        (IpAddr::V4(a), Ok(IpAddr::V4(b))) => same(&a.octets(), &b.octets()),
        (IpAddr::V6(a), Ok(IpAddr::V6(b))) => same(&a.octets(), &b.octets()),
        _ => false,
    }
}

impl Rule {
    const fn lets_in(&self) -> bool {
        self.incoming && matches!(self.verdict, Verdict::Allow | Verdict::Limit)
    }

    /// Whether the login of this computer falls under the rule.
    fn concerns(&self, login: &Login) -> bool {
        let port = if self.opens.is_empty() {
            self.port.is_empty() || contains(&self.port, &self.protocol, login.port)
        } else {
            self.opens
                .iter()
                .any(|ports| contains(ports, "", login.port))
        };
        self.incoming
            && port
            && (self.from.is_empty()
                || login
                    .from
                    .is_some_and(|address| in_network(address, &self.from)))
    }

    /// Lets this login in for certain. A rule for one address or card of the server may not.
    pub(super) fn admits(&self, login: &Login) -> bool {
        self.lets_in() && self.to.is_empty() && self.concerns(login)
    }

    /// May let this login in, or may shut it out.
    pub(super) fn matters(&self, login: &Login) -> bool {
        self.concerns(login)
    }
}

/// `any` is what ufw writes for everything.
fn place(word: &str) -> String {
    if matches!(word, "any" | "anywhere") {
        String::new()
    } else {
        word.to_owned()
    }
}

/// Splits like a shell, for the names and comments in quotes.
pub(super) fn words(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    for c in text.chars() {
        match (quote, c) {
            (Some(open), c) if c == open => quote = None,
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None, c) if c.is_whitespace() => found.extend(word.take()),
            _ => word.get_or_insert_default().push(c),
        }
    }
    found.extend(word);
    found
}

/// A line of `ufw show added`, such as `ufw allow from 10.0.0.0/8 to any port 22 proto tcp`.
pub(super) fn ufw(line: &str, apps: &[(String, Vec<String>)]) -> Option<Rule> {
    let id = line.strip_prefix("ufw ")?.trim();
    let mut rest = words(id).into_iter().peekable();
    let mut incoming = true;
    if rest.next_if_eq("route").is_some() {
        incoming = false;
    }
    let verdict = match rest.next()?.as_str() {
        "allow" => Verdict::Allow,
        "deny" => Verdict::Deny,
        "reject" => Verdict::Reject,
        "limit" => Verdict::Limit,
        _ => return None,
    };
    let mut rule = Rule {
        id: id.to_owned(),
        verdict,
        incoming,
        port: String::new(),
        protocol: String::new(),
        from: String::new(),
        to: String::new(),
        comment: String::new(),
        opens: Vec::new(),
    };
    let mut to_server = true;
    while let Some(word) = rest.next() {
        let mut next = || rest.next().unwrap_or_default();
        match word.as_str() {
            "in" => {}
            "out" => rule.incoming = false,
            "on" => rule.to = next(),
            "log" | "log-all" => {}
            "proto" => rule.protocol = next(),
            "comment" => rule.comment = next(),
            "from" => {
                to_server = false;
                rule.from = place(&next());
            }
            "to" => {
                to_server = true;
                let place = place(&next());
                if !place.is_empty() {
                    rule.to = place;
                }
            }
            // The port of the other side says nothing about who may come in.
            "port" | "app" if !to_server => {
                rule.to = format!("from port {}", next());
            }
            "port" | "app" => rule.port = next(),
            _ => match word.split_once('/') {
                Some((port, protocol)) => {
                    rule.port = port.to_owned();
                    rule.protocol = protocol.to_owned();
                }
                None => rule.port = word,
            },
        }
    }
    if let Some((_, ports)) = apps.iter().find(|(name, _)| *name == rule.port) {
        rule.opens.clone_from(ports);
    }
    Some(rule)
}

/// The services, ports and rich rules of a zone of firewalld.
pub(super) fn firewalld(lines: &[&str], apps: &[(String, Vec<String>)]) -> Vec<Rule> {
    let base = |id: String, port: &str, protocol: &str| Rule {
        id,
        verdict: Verdict::Allow,
        incoming: true,
        port: port.to_owned(),
        protocol: protocol.to_owned(),
        from: String::new(),
        to: String::new(),
        comment: String::new(),
        opens: Vec::new(),
    };
    let mut rules = Vec::new();
    for line in lines {
        let line = line.trim();
        if let Some(names) = line.strip_prefix("services: ") {
            for name in names.split_whitespace() {
                let mut rule = base(format!("service={name}"), name, "");
                if let Some((_, ports)) = apps.iter().find(|(app, _)| app == name) {
                    rule.opens.clone_from(ports);
                }
                rules.push(rule);
            }
        } else if let Some(ports) = line.strip_prefix("ports: ") {
            for word in ports.split_whitespace() {
                let (port, protocol) = word.split_once('/').unwrap_or((word, ""));
                rules.push(base(format!("port={word}"), port, protocol));
            }
        } else if line.starts_with("rule ") {
            let value = |name: &str| {
                let start = line.find(name)? + name.len();
                line[start..].split('"').next()
            };
            let mut rule = base(
                format!("rich-rule={line}"),
                value(" port port=\"")
                    .or_else(|| value("service name=\""))
                    .unwrap_or_default(),
                value("protocol=\"").unwrap_or_default(),
            );
            rule.from = value("address=\"").unwrap_or_default().to_owned();
            rule.verdict = if line.ends_with(" reject") {
                Verdict::Reject
            } else if line.ends_with(" drop") {
                Verdict::Deny
            } else {
                Verdict::Allow
            };
            rules.push(rule);
        }
    }
    rules
}

#[cfg(test)]
mod tests {
    use super::*;

    fn login() -> Login {
        Login::parse("10.1.2.3 51000 172.17.0.2 22", 2222)
    }

    #[test]
    fn rules_that_let_ssh_in() {
        let apps = [("OpenSSH".to_owned(), vec!["22/tcp".to_owned()])];
        for (line, admits) in [
            ("ufw allow 22/tcp", true),
            ("ufw limit 22", true),
            ("ufw allow OpenSSH", true),
            ("ufw allow 20:25/tcp comment 'some ports'", true),
            ("ufw allow proto tcp from any to any port 80,22", true),
            ("ufw allow from 10.0.0.0/8 to any port 22 proto tcp", true),
            ("ufw allow from 10.1.2.3", true),
            ("ufw allow from 10.1.2.0/23 to any port 22", true),
            ("ufw allow from 10.1.4.0/23 to any port 22", false),
            ("ufw allow from 192.168.0.0/16 to any port 22", false),
            ("ufw allow 22/udp", false),
            ("ufw deny 22", false),
            ("ufw allow out 22", false),
            ("ufw allow in on eth0 to any port 22", false),
            ("ufw route allow 22", false),
            ("ufw allow 2222", false),
        ] {
            let rule = ufw(line, &apps).unwrap();
            assert_eq!(rule.admits(&login()), admits, "{rule:?}");
        }
        let card = ufw("ufw allow in on eth0 to any port 22", &apps).unwrap();
        assert!(card.matters(&login()));
        let named = ufw("ufw allow 80/tcp comment 'web, for all'", &apps).unwrap();
        assert_eq!(named.comment, "web, for all");
        assert_eq!(ufw("Added user rules (see 'ufw status'):", &apps), None);
        assert_eq!(login().port, 22);
        assert_eq!(Login::parse("", 2222).port, 2222);
    }

    #[test]
    fn zones_of_firewalld() {
        let apps = [("ssh".to_owned(), vec!["22/tcp".to_owned()])];
        let rules = firewalld(
            &[
                "public (default, active)",
                "  services: dhcpv6-client ssh",
                "  ports: 8080/tcp 9000-9010/udp",
                "  rich rules: ",
                "\trule family=\"ipv4\" source address=\"10.0.0.0/8\" port port=\"22\" protocol=\"tcp\" reject",
            ],
            &apps,
        );
        let ids: Vec<_> = rules.iter().map(|rule| rule.id.as_str()).collect();
        assert_eq!(
            ids[..4],
            [
                "service=dhcpv6-client",
                "service=ssh",
                "port=8080/tcp",
                "port=9000-9010/udp"
            ]
        );
        assert!(rules[1].admits(&login()) && !rules[0].admits(&login()));
        assert!(rules[4].matters(&login()) && !rules[4].admits(&login()));
        assert_eq!(
            (&*rules[4].from, rules[4].verdict),
            ("10.0.0.0/8", Verdict::Reject)
        );
    }
}
