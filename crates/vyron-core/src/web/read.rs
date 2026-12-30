//! Reading what the scripts of this folder print.

use serde::Serialize;

use super::Kind;
use crate::calendar::openssl_time;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(super) struct Site {
    pub path: String,
    pub enabled: bool,
    /// Can be switched on and off.
    pub switchable: bool,
    pub names: Vec<String>,
    pub listens: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(super) struct WebServer {
    pub kind: Kind,
    pub version: String,
    pub sites: Vec<Site>,
    /// Files with settings for the whole server.
    pub files: Vec<String>,
    /// Certificates that the sites use.
    pub certificates: Vec<String>,
}

fn add(list: &mut Vec<String>, value: &str) {
    if !value.is_empty() && !list.iter().any(|known| known == value) {
        list.push(value.to_owned());
    }
}

pub(super) fn servers(text: &str) -> Vec<WebServer> {
    let mut found: Vec<WebServer> = Vec::new();
    for line in text.lines() {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let rest = rest.trim();
        if word == "server" {
            let (kind, version) = rest.split_once(' ').unwrap_or((rest, ""));
            if let Some(kind) = Kind::from_word(kind) {
                found.push(WebServer {
                    kind,
                    version: version.trim().to_owned(),
                    sites: Vec::new(),
                    files: Vec::new(),
                    certificates: Vec::new(),
                });
            }
            continue;
        }
        let Some(server) = found.last_mut() else {
            continue;
        };
        match word {
            "file" => server.files.push(rest.to_owned()),
            "certificate" => add(&mut server.certificates, rest.trim_matches('"')),
            "site" => {
                let mut parts = rest.splitn(3, ' ');
                server.sites.push(Site {
                    enabled: parts.next() == Some("1"),
                    switchable: parts.next() == Some("1"),
                    path: parts.next().unwrap_or_default().to_owned(),
                    names: Vec::new(),
                    listens: Vec::new(),
                });
            }
            "name" => {
                // Caddy has all its sites in one file.
                if server.sites.is_empty()
                    && let Some(path) = server.files.first()
                {
                    server.sites.push(Site {
                        path: path.clone(),
                        enabled: true,
                        switchable: false,
                        names: Vec::new(),
                        listens: Vec::new(),
                    });
                }
                if let Some(site) = server.sites.last_mut() {
                    for name in rest.split([' ', ',', '\t']) {
                        add(&mut site.names, name);
                    }
                }
            }
            "listen" => {
                if let Some(site) = server.sites.last_mut() {
                    add(&mut site.listens, rest);
                }
            }
            _ => {}
        }
    }
    found
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(super) struct Certificate {
    pub path: String,
    pub names: Vec<String>,
    pub issuer: String,
    /// Seconds since 1970. Nothing when the file could not be read.
    pub expires: Option<i64>,
    /// Renewed by certbot.
    pub certbot: bool,
    /// Why it cannot be trusted or read. Empty when all is well.
    pub problem: String,
}

/// The name in `CN = Example CA` or `/CN=Example CA`.
fn common_name(text: &str) -> &str {
    let after = |key: &str| Some(text.split_once(key)?.1);
    let part = after("CN = ")
        .or_else(|| after("CN="))
        .or_else(|| after("O = "))
        .or_else(|| after("O="))
        .unwrap_or(text);
    part.split([',', '/']).next().unwrap_or(part).trim()
}

pub(super) fn certificates(text: &str) -> Vec<Certificate> {
    let mut found: Vec<Certificate> = Vec::new();
    for line in text.lines() {
        if let Some(path) = line
            .strip_prefix("==> ")
            .and_then(|rest| rest.strip_suffix(" <=="))
        {
            found.push(Certificate {
                path: path.to_owned(),
                names: Vec::new(),
                issuer: String::new(),
                expires: None,
                certbot: path.starts_with("/etc/letsencrypt/live/"),
                problem: String::new(),
            });
            continue;
        }
        let Some(one) = found.last_mut() else {
            continue;
        };
        let line = line.trim();
        if let Some(date) = line.strip_prefix("notAfter=") {
            one.expires = openssl_time(date);
        } else if let Some(subject) = line.strip_prefix("subject=") {
            add(&mut one.names, common_name(subject));
        } else if let Some(issuer) = line.strip_prefix("issuer=") {
            common_name(issuer).clone_into(&mut one.issuer);
        } else if line.starts_with("DNS:") || line.starts_with("IP Address:") {
            for name in line.split(", ") {
                add(
                    &mut one.names,
                    name.split_once(':').map_or(name, |(_, name)| name),
                );
            }
        } else if let Some(answer) = line.strip_prefix("verify=") {
            if !answer.starts_with("0 ") {
                let words = answer.split_once('(').map_or(answer, |(_, words)| words);
                one.problem = words.trim_end_matches(')').to_owned();
            }
        } else if line == "missing" {
            "The file is missing.".clone_into(&mut one.problem);
        } else if one.expires.is_none() && one.problem.is_empty() && !line.starts_with("X509v3") {
            line.clone_into(&mut one.problem);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_and_their_sites() {
        let found = servers(
            "server nginx 1.26.3\nfile /etc/nginx/nginx.conf\nsite 1 1 /etc/nginx/sites-available/a b\nname example.com www.example.com\nlisten 443 ssl\nlisten 80\nlisten 80\ncertificate /etc/ssl/a.pem\nsite 0 1 /etc/nginx/conf.d/x.conf.disabled\nserver caddy v2.10\nfile /etc/caddy/Caddyfile\nname a.example, b.example \n",
        );
        assert_eq!(found.len(), 2);
        let site = &found[0].sites[0];
        assert_eq!(site.path, "/etc/nginx/sites-available/a b");
        assert_eq!(site.names, ["example.com", "www.example.com"]);
        assert_eq!(site.listens, ["443 ssl", "80"]);
        assert!(!found[0].sites[1].enabled);
        assert_eq!(found[0].certificates, ["/etc/ssl/a.pem"]);
        assert_eq!(found[1].sites[0].names, ["a.example", "b.example"]);
    }

    #[test]
    fn certificates_are_read() {
        let found = certificates(
            "==> /etc/letsencrypt/live/x/fullchain.pem <==\nnotAfter=Jan  1 00:00:01 1971 GMT\nsubject=CN = example.com\nissuer=C = US, O = Let's Encrypt, CN = R13\nX509v3 Subject Alternative Name: \n    DNS:example.com, DNS:www.example.com\n==> /etc/ssl/gone.pem <==\nmissing\n==> /etc/ssl/bad.pem <==\nCould not read certificate from /etc/ssl/bad.pem\nUnable to load certificate\n==> served <==\nnotAfter=Jan  1 00:00:01 1971 GMT\nverify=18 (self-signed certificate)\n",
        );
        assert_eq!(found[0].names, ["example.com", "www.example.com"]);
        assert_eq!((&*found[0].issuer, found[0].certbot), ("R13", true));
        assert_eq!(found[0].expires, Some(31_536_001));
        assert_eq!(found[1].problem, "The file is missing.");
        assert!(found[2].problem.starts_with("Could not read"));
        assert_eq!(found[3].problem, "self-signed certificate");
    }
}
