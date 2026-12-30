//! Paths on a server. File names on Linux are bytes and need not be valid text, but the
//! interface works with text. Bytes that are not text travel as characters of a private range
//! and come back as the same bytes.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::{Error, Result};

/// `U+EF00 + byte` stands for a byte that is not valid text (only 0x80 to 0xFF occur).
const ESCAPE: u32 = 0xEF00;

#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub(crate) struct RemotePath(Vec<u8>);

fn is_escape(c: char) -> bool {
    (ESCAPE + 0x80..=ESCAPE + 0xFF).contains(&(c as u32))
}

fn escape(bytes: &[u8], out: &mut String) {
    out.extend(
        bytes
            .iter()
            .filter_map(|byte| char::from_u32(ESCAPE + u32::from(*byte))),
    );
}

impl RemotePath {
    pub(crate) fn from_bytes(bytes: impl Into<Vec<u8>>) -> Self {
        Self(bytes.into())
    }

    pub(crate) fn from_text(text: &str) -> Self {
        let mut bytes = Vec::with_capacity(text.len());
        for c in text.chars() {
            if is_escape(c) {
                bytes.push((c as u32 - ESCAPE).to_le_bytes()[0]);
            } else {
                bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            }
        }
        Self(bytes)
    }

    pub(crate) fn to_text(&self) -> String {
        let mut text = String::with_capacity(self.0.len());
        for chunk in self.0.utf8_chunks() {
            for c in chunk.valid().chars() {
                // A real character of the private range would come back as one byte.
                if is_escape(c) {
                    escape(c.encode_utf8(&mut [0; 4]).as_bytes(), &mut text);
                } else {
                    text.push(c);
                }
            }
            escape(chunk.invalid(), &mut text);
        }
        text
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.0
    }

    pub(crate) fn is_absolute(&self) -> bool {
        self.0.starts_with(b"/")
    }

    /// The last part of the path.
    pub(crate) fn name(&self) -> &[u8] {
        let trimmed = trim_end(&self.0);
        trimmed.rsplit(|byte| *byte == b'/').next().unwrap_or(b"")
    }

    pub(crate) fn parent(&self) -> Self {
        let trimmed = trim_end(&self.0);
        match trimmed.iter().rposition(|byte| *byte == b'/') {
            None | Some(0) => Self(b"/".to_vec()),
            Some(end) => Self(trimmed[..end].to_vec()),
        }
    }

    pub(crate) fn join(&self, name: &[u8]) -> Self {
        let mut path = trim_end(&self.0).to_vec();
        path.push(b'/');
        path.extend_from_slice(name);
        Self(path)
    }

    /// Refuses what no script should ever receive as a place to change.
    pub(crate) fn check(&self) -> Result<()> {
        if !self.is_absolute() || self.0.contains(&0) {
            return Err(Error::invalid_input("This is not a full path."));
        }
        Ok(())
    }

    /// Additionally refuses folders without which the server is lost.
    pub(crate) fn check_removable(&self) -> Result<()> {
        self.check()?;
        let parts: Vec<&[u8]> = self
            .0
            .split(|byte| *byte == b'/')
            .filter(|part| !part.is_empty() && *part != b".")
            .collect();
        let system: [&[u8]; 20] = [
            b"bin", b"boot", b"dev", b"etc", b"home", b"lib", b"lib32", b"lib64", b"media", b"mnt",
            b"opt", b"proc", b"root", b"run", b"sbin", b"srv", b"sys", b"tmp", b"usr", b"var",
        ];
        let refused = match parts.as_slice() {
            [] => true,
            [only] => system.contains(only),
            _ => parts.contains(&&b".."[..]),
        };
        if refused {
            return Err(
                Error::invalid_input("VYRON does not delete or move this folder.")
                    .with_hint("It belongs to the system. Use a terminal if you are sure."),
            );
        }
        Ok(())
    }
}

fn trim_end(path: &[u8]) -> &[u8] {
    let end = path
        .iter()
        .rposition(|byte| *byte != b'/')
        .map_or(0, |last| last + 1);
    &path[..end]
}

/// A single name: no folder, not empty.
pub(crate) fn check_name(name: &RemotePath) -> Result<()> {
    if name.0.is_empty()
        || name.0.iter().any(|b| matches!(b, 0 | b'/'))
        || matches!(&name.0[..], b"." | b"..")
    {
        return Err(Error::invalid_input("This name cannot be used.")
            .with_hint("A name must not be empty and must not contain a slash."));
    }
    Ok(())
}

impl AsRef<[u8]> for RemotePath {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for RemotePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.to_text())
    }
}

impl Serialize for RemotePath {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_text())
    }
}

impl<'de> Deserialize<'de> for RemotePath {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        String::deserialize(deserializer).map(|text| Self::from_text(&text))
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn any_name_survives_the_interface(bytes in prop::collection::vec(1_u8.., 0..40)) {
            let path = RemotePath::from_bytes(bytes.clone());
            prop_assert_eq!(RemotePath::from_text(&path.to_text()).0, bytes);
        }

        #[test]
        fn any_text_survives(text in "\\PC{0,20}") {
            let path = RemotePath::from_bytes(text.clone().into_bytes());
            prop_assert_eq!(RemotePath::from_text(&path.to_text()).0, text.into_bytes());
        }
    }

    #[test]
    fn parts() {
        let path = RemotePath::from_text("/a/b c/");
        assert_eq!(path.name(), b"b c");
        assert_eq!(path.parent().to_text(), "/a");
        assert_eq!(path.parent().parent().to_text(), "/");
        assert_eq!(RemotePath::from_text("/").join(b"x").to_text(), "/x");
    }

    #[test]
    fn system_folders_are_not_deleted() {
        for refused in [
            "/",
            "",
            "//",
            "/etc",
            "/etc/",
            "/./usr",
            "relative",
            "/srv/../etc",
            "/a/..",
        ] {
            assert!(
                RemotePath::from_text(refused).check_removable().is_err(),
                "{refused:?}"
            );
        }
        for fine in ["/data", "/srv/app", "/home/me", "/tmp/..x"] {
            RemotePath::from_text(fine).check_removable().unwrap();
        }
    }
}
