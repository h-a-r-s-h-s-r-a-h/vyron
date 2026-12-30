//! What a server is like today: asked once per connection, and again when the user wants.

use serde::Serialize;

use super::sections;
use crate::core::Session;
use crate::error::Result;
use crate::ssh::Script;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Facts {
    pub addresses: Vec<String>,
    /// Lines of `who`.
    pub users: Vec<String>,
    /// Packages with a newer version, as far as the server knows without asking the network.
    pub updates: Option<usize>,
    /// Nothing when the packages do not say which updates are about security.
    pub security: Option<usize>,
    pub reboot: bool,
    pub failed_units: Vec<String>,
    /// Names of sites on this server and when their certificates end, in seconds since 1970.
    pub certificates: Vec<Expiry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Expiry {
    pub name: String,
    pub expires: i64,
}

fn word(line: &str, index: usize) -> Option<&str> {
    line.split_whitespace().nth(index)
}

impl Facts {
    pub(super) fn parse(text: &str) -> Self {
        let found = sections(text);
        let lines = |name: &str| found.get(name).map(Vec::as_slice).unwrap_or_default();
        let addresses = lines("addresses").iter().flat_map(|line| {
            let after = line
                .split_once(" inet6 ")
                .or_else(|| line.split_once(" inet "));
            match after {
                Some((_, rest)) => rest.split(['/', ' ']).take(1).collect::<Vec<_>>(),
                None => line.split_whitespace().collect(),
            }
        });
        let (tool, packages) = lines("updates")
            .split_first()
            .map_or(("", &[][..]), |(tool, rest)| (*tool, rest));
        let (updates, security) = match tool {
            "apt" => {
                let packages: Vec<_> = packages.iter().filter(|line| line.contains('/')).collect();
                let urgent =
                    |line: &&&&str| word(line, 0).is_some_and(|name| name.contains("-security"));
                (
                    Some(packages.len()),
                    Some(packages.iter().filter(urgent).count()),
                )
            }
            "dnf" => {
                // Replaced packages are listed again below this line.
                let is_package = |line: &&&str| line.split_whitespace().count() == 3;
                let new = packages
                    .iter()
                    .take_while(|line| !line.starts_with("Obsoleting"));
                (
                    Some(new.filter(is_package).count()),
                    Some(lines("security").iter().filter(is_package).count()),
                )
            }
            "apk" => (
                Some(packages.iter().filter(|line| line.contains(" < ")).count()),
                None,
            ),
            _ => (None, None),
        };
        Self {
            addresses: addresses.map(str::to_owned).collect(),
            users: lines("users")
                .iter()
                .map(|line| (*line).to_owned())
                .collect(),
            updates,
            security,
            reboot: lines("reboot").contains(&"yes"),
            certificates: lines("certificates")
                .iter()
                .filter_map(|line| {
                    let (name, date) = line.split_once(' ')?;
                    Some(Expiry {
                        name: name.to_owned(),
                        expires: crate::calendar::openssl_time(date)?,
                    })
                })
                .collect(),
            failed_units: lines("units")
                .iter()
                .filter_map(|line| word(line, 0).map(str::to_owned))
                .collect(),
        }
    }
}

pub(super) async fn load(session: &Session) -> Result<Facts> {
    let text = session
        .job(
            "Look for updates and problems",
            Script::new(include_str!("facts.sh")),
        )
        .limit(60)
        .text()
        .await?;
    Ok(Facts::parse(&text))
}
