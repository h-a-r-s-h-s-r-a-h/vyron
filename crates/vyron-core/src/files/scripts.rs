//! The scripts behind the file actions. All run on GNU and on BusyBox.

use serde::Serialize;

use super::{Format, RemotePath};
use crate::core::failure;
use crate::error::{Error, ErrorCode, Result};
use crate::ssh::{Exit, Output, Script};

/// Exit codes with a meaning of our own. What the script printed names the object.
const EXISTS: i32 = 92;
const INTO_ITSELF: i32 = 93;
const CHANGED: i32 = 94;
const CANNOT_TRASH: i32 = 95;
const MISSING_TOOL: i32 = 96;

pub(super) fn changed() -> Error {
    Error::new(
        ErrorCode::FileChanged,
        "The file was changed on the server after you opened it.",
    )
}

pub(crate) fn check(action: &str, output: Output) -> Result<Vec<u8>> {
    let Exit::Code(code) = output.exit else {
        return Err(failure(action, &output));
    };
    let name = RemotePath::from_bytes(output.out.clone()).to_text();
    let name = name.trim_end_matches('\n');
    Err(match code {
        0 => return Ok(output.out),
        EXISTS => {
            Error::new(ErrorCode::Exists, format!("“{name}” already exists.")).with_detail(name)
        }
        INTO_ITSELF => Error::invalid_input("A folder cannot be put into itself."),
        CHANGED => changed(),
        CANNOT_TRASH => Error::new(
            ErrorCode::CannotTrash,
            format!("“{name}” cannot be moved to the trash. Nothing was deleted."),
        )
        .with_hint("It is on another disk, or you may not move it. You can delete it permanently."),
        MISSING_TOOL => Error::new(
            ErrorCode::NotFound,
            format!("The server has no program for this ({name})."),
        ),
        _ => failure(action, &output),
    })
}

#[derive(Debug, Serialize)]
pub(super) struct Properties {
    mode: String,
    owner: String,
    group: String,
    size: u64,
    accessed: i64,
    modified: i64,
    links: u64,
    inode: u64,
    kind: String,
    target: Option<RemotePath>,
    description: String,
}

pub(super) fn properties(path: &RemotePath) -> Result<Script> {
    Ok(Script::default().set("p", path)?.text(
        r#"stat -c '%a|%U|%G|%s|%X|%Y|%h|%i|%F' -- "$p" || exit 1
command -v file >/dev/null 2>&1 && file -b -- "$p" | head -n 1 | tr -d '\n'
echo
[ -L "$p" ] && readlink -- "$p"
true"#,
    ))
}

pub(super) fn parse_properties(out: &[u8]) -> Result<Properties> {
    let mut parts = out.splitn(3, |byte| *byte == b'\n');
    let stat = String::from_utf8_lossy(parts.next().unwrap_or_default());
    let description = String::from_utf8_lossy(parts.next().unwrap_or_default()).into_owned();
    let target = parts
        .next()
        .and_then(|target| target.strip_suffix(b"\n"))
        .map(RemotePath::from_bytes);
    let fields: Vec<&str> = stat.splitn(9, '|').collect();
    let [
        mode,
        owner,
        group,
        size,
        accessed,
        modified,
        links,
        inode,
        kind,
    ] = fields[..]
    else {
        return Err(Error::new(
            ErrorCode::Remote,
            "The properties could not be read.",
        ));
    };
    Ok(Properties {
        mode: mode.to_owned(),
        owner: owner.to_owned(),
        group: group.to_owned(),
        size: size.parse().unwrap_or(0),
        accessed: accessed.parse().unwrap_or(0),
        modified: modified.parse().unwrap_or(0),
        links: links.parse().unwrap_or(1),
        inode: inode.parse().unwrap_or(0),
        kind: kind.to_owned(),
        target,
        description,
    })
}

pub(super) fn checksums(path: &RemotePath) -> Result<Script> {
    Ok(Script::default().set("p", path)?.text(
        r#"if command -v sha256sum >/dev/null 2>&1; then sha256sum < "$p" && md5sum < "$p"
elif command -v openssl >/dev/null 2>&1; then
  openssl dgst -r -sha256 < "$p" && openssl dgst -r -md5 < "$p"
else printf 'sha256sum'; exit 96; fi"#,
    ))
}

pub(super) fn size(path: &RemotePath) -> Result<Script> {
    // Folders that may not be read make `du` fail, but the rest was counted.
    Ok(Script::new("du -sk -- ")
        .arg(path)?
        .text(" 2>/dev/null | tail -n 1"))
}

pub(super) fn create(path: &RemotePath, folder: bool) -> Result<Script> {
    let script = Script::default().set("p", path)?.text(
        r#"if [ -e "$p" ] || [ -L "$p" ]; then printf %s "${p##*/}"; exit 92; fi
"#,
    );
    Ok(script.text(if folder {
        r#"mkdir -- "$p""#
    } else {
        r#"set -C; : > "$p""#
    }))
}

pub(super) fn link(path: &RemotePath, target: &RemotePath) -> Result<Script> {
    Ok(Script::default().set("p", path)?.set("t", target)?.text(
        r#"if [ -e "$p" ] || [ -L "$p" ]; then printf %s "${p##*/}"; exit 92; fi
ln -s -- "$t" "$p""#,
    ))
}

pub(super) fn rename(from: &RemotePath, to: &RemotePath) -> Result<Script> {
    Ok(Script::default().set("a", from)?.set("b", to)?.text(
        r#"if [ -e "$b" ] || [ -L "$b" ]; then printf %s "${b##*/}"; exit 92; fi
mv -- "$a" "$b""#,
    ))
}

/// Finds a free name: `photo.jpg` becomes `photo (2).jpg`. Expects `$d` (folder) and `$n` (name).
const FREE_NAME: &str = r#"free() {
  case "$n" in ?*.*) stem="${n%.*}"; ext=".${n##*.}";; *) stem="$n"; ext="";; esac
  i=2; while [ -e "$d/$stem ($i)$ext" ] || [ -L "$d/$stem ($i)$ext" ]; do i=$((i+1)); done
  n="$stem ($i)$ext"
}
taken() { [ -e "$d/$n" ] || [ -L "$d/$n" ]; }
"#;

pub(super) fn copy(
    paths: &[RemotePath],
    to: &RemotePath,
    keep_both: bool,
    moving: bool,
) -> Result<Script> {
    Ok(Script::new(FREE_NAME)
        .set("d", to)?
        .set("both", if keep_both { "1" } else { "" })?
        .set("move", if moving { "1" } else { "" })?
        .list(paths)?
        .text(
            r#"d="${d%/}"
[ -d "$d/" ] || { echo "Not a folder: $d" >&2; exit 1; }
real=$(cd -- "$d/" && pwd -P) || exit 1
# Everything is checked first, so that a refusal changes nothing.
for p; do
  p="${p%/}"; n="${p##*/}"
  [ -e "$p" ] || [ -L "$p" ] || { echo "No such file or directory: $p" >&2; exit 1; }
  if [ -d "$p" ] && [ ! -L "$p" ]; then
    own=$(cd -- "$p" && pwd -P)
    case "$real/" in "$own"/*) exit 93;; esac
  fi
  if [ -z "$both" ] && taken; then printf %s "$n"; exit 92; fi
done
for p; do
  p="${p%/}"; n="${p##*/}"
  taken && free
  if [ -n "$move" ]; then mv -- "$p" "$d/$n"; else cp -a -- "$p" "$d/$n"; fi || exit 1
done"#,
        ))
}

pub(super) fn delete(paths: &[RemotePath]) -> Result<Script> {
    Script::new("rm -rf --").args(paths)
}

/// Each deletion gets a folder of its own with the item and the path it came from.
pub(super) fn trash(paths: &[RemotePath], home: &str, user: &str) -> Result<Script> {
    Ok(Script::default()
        .set("home", home)?
        .set("user", user)?
        .list(paths)?
        .text(
            r#"umask 077
t="$home/.vyron-trash"
mkdir -p -- "$t" || exit 1
disk=$(stat -c %d -- "$t") || exit 1
for p; do
  p="${p%/}"
  [ -e "$p" ] || [ -L "$p" ] || { echo "No such file or directory: $p" >&2; exit 1; }
  parent="${p%/*}/"
  if [ "$(stat -c %d -- "$p")" != "$disk" ] || [ ! -w "$parent" ]; then
    printf %s "${p##*/}"; exit 95
  fi
  case "$t/" in "$p"/*) printf %s "${p##*/}"; exit 95;; esac
done
stamp=$(date +%s); i=0
for p; do
  p="${p%/}"; i=$((i+1)); e="$t/$stamp-$$-$i"
  mkdir -- "$e" "$e/item" && printf %s "$p" > "$e/origin" && mv -- "$p" "$e/item/" || exit 1
  [ "$(id -u)" = 0 ] && chown "$user" "$t" "$e" "$e/item" "$e/origin"
done
true"#,
        ))
}

pub(super) fn check_trash_id(id: &str) -> Result<()> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return Err(Error::invalid_input("This is not an item of the trash."));
    }
    Ok(())
}

pub(super) fn list_trash() -> Script {
    Script::new(
        r#"cd ~/.vyron-trash 2>/dev/null || exit 0
for e in *; do
  [ -f "$e/origin" ] || continue
  printf '%s\0' "$e"; cat "$e/origin"; printf '\0'
  if [ -d "$e/item/$(o=$(cat "$e/origin"); printf %s "${o##*/}")" ]; then printf 'd\0'; else printf 'f\0'; fi
done"#,
    )
}

#[derive(Debug, Serialize)]
pub(super) struct Trashed {
    id: String,
    origin: RemotePath,
    deleted: i64,
    folder: bool,
}

pub(super) fn parse_trash(out: &[u8]) -> Vec<Trashed> {
    let fields: Vec<&[u8]> = out.split(|byte| *byte == 0).collect();
    let mut items: Vec<Trashed> = fields
        .as_chunks::<3>()
        .0
        .iter()
        .map(|item| {
            let id = String::from_utf8_lossy(item[0]).into_owned();
            Trashed {
                deleted: id
                    .split('-')
                    .next()
                    .and_then(|t| t.parse().ok())
                    .unwrap_or(0),
                origin: RemotePath::from_bytes(item[1]),
                folder: item[2] == b"d",
                id,
            }
        })
        .collect();
    items.reverse();
    items
}

pub(super) fn restore(home: &str, id: &str, name: Option<&RemotePath>) -> Result<Script> {
    Ok(Script::default()
        .set("home", home)?
        .set("id", id)?
        .set("name", name.map_or(&b""[..], RemotePath::bytes))?
        .text(
            r#"e="$home/.vyron-trash/$id"
o=$(cat "$e/origin"; printf x) || exit 1
o="${o%x}"
to="$o"; [ -n "$name" ] && to="${o%/*}/$name"
if [ -e "$to" ] || [ -L "$to" ]; then printf %s "${to##*/}"; exit 92; fi
mkdir -p -- "${to%/*}/" && mv -- "$e/item/${o##*/}" "$to" && rm -rf -- "$e""#,
        ))
}

pub(super) fn empty_trash(home: &str) -> Result<Script> {
    Ok(Script::default()
        .set("home", home)?
        .text(r#"rm -rf -- "${home:?}/.vyron-trash""#))
}

pub(super) fn set_mode(paths: &[RemotePath], mode: &str, recursive: bool) -> Result<Script> {
    let script = Script::new(if recursive { "chmod -R " } else { "chmod " });
    script.arg(mode)?.text(" --").args(paths)
}

pub(super) fn set_owner(paths: &[RemotePath], owner: &str, recursive: bool) -> Result<Script> {
    // -h changes a link itself, not a file somewhere else.
    let script = Script::new(if recursive {
        "chown -h -R "
    } else {
        "chown -h "
    });
    script.arg(owner)?.text(" --").args(paths)
}

pub(super) fn search_names(path: &RemotePath, text: &str) -> Result<Script> {
    let mut pattern = vec![b'*'];
    for byte in RemotePath::from_text(text).bytes() {
        if matches!(byte, b'*' | b'?' | b'[' | b']' | b'\\') {
            pattern.push(b'\\');
        }
        pattern.push(*byte);
    }
    pattern.push(b'*');
    // Starts at `path/.` so that a link to a folder is followed.
    Ok(Script::new("find ")
        .arg(path)?
        .text(r"/ -mindepth 1 \( -name .git -o -name node_modules -o -name vendor \) -prune -o -iname ")
        .arg(pattern)?
        .text(" -print0 2>/dev/null | head -c 400000"))
}

pub(super) fn search_content(
    path: &RemotePath,
    text: &str,
    regex: bool,
    ignore_case: bool,
) -> Result<Script> {
    if text.is_empty() {
        return Err(Error::invalid_input("Enter what to search for."));
    }
    Ok(Script::default()
        .set("p", path)?
        .set("q", text)?
        .set("kind", if regex { "" } else { "-F" })?
        .set("case", if ignore_case { "-i" } else { "" })?
        .text(
            r#"if command -v rg >/dev/null 2>&1; then
  rg --no-config --hidden --no-ignore -n --no-heading --color never --null --max-count 20 --max-filesize 5M \
    -g '!.git' -g '!node_modules' -g '!vendor' $kind $case -e "$q" -- "$p" 2>/dev/null
else
  [ -n "$kind" ] || kind=-E
  if echo x | grep -I x >/dev/null 2>&1; then text=-I; else text=; fi
  find "$p/" \( -name .git -o -name node_modules -o -name vendor \) -prune -o -type f -size -10240k \
    -exec grep -Hn -m 20 $text $kind $case -e "$q" -- {} + 2>/dev/null
fi | head -n 500 | cut -c 1-1500
true"#,
        ))
}

/// Names of text files with a text in them, each ended by a zero byte.
pub(super) fn files_with(
    path: &RemotePath,
    text: &str,
    ignore_case: bool,
    most: usize,
) -> Result<Script> {
    if text.is_empty() {
        return Err(Error::invalid_input("Enter what to search for."));
    }
    if text.contains('\n') {
        return Err(Error::invalid_input("The text has to be on one line."));
    }
    Ok(Script::default()
        .set("p", path)?
        .set("q", text)?
        .set("case", if ignore_case { "-i" } else { "" })?
        .text("most=")
        .number(u32::try_from(most).unwrap_or(u32::MAX))
        .text(
            r#"
find "$p/" \( -name .git -o -name node_modules -o -name vendor \) -prune -o -type f -size -10240k \
  -exec grep -l -F $case -e "$q" -- {} + 2>/dev/null | head -n "$most" | tr '\n' '\0'"#,
        ))
}

pub(super) fn archive(paths: &[RemotePath], format: Format, name: &RemotePath) -> Result<Script> {
    let folder = paths.first().map(RemotePath::parent).unwrap_or_default();
    if paths.iter().any(|path| path.parent() != folder) {
        return Err(Error::invalid_input("Choose items of one folder."));
    }
    // `./` keeps names that start with a dash from being read as options.
    let names = paths.iter().map(|path| [b"./", path.name()].concat());
    let script = Script::default()
        .set("o", name)?
        .list(names)?
        .in_folder(&folder)?
        .text(
            r#"if [ -e "./$o" ] || [ -L "./$o" ]; then printf %s "$o"; exit 92; fi
"#,
        );
    Ok(script.text(match format {
        Format::TarGz => r#"tar -czf "./$o" "$@" || { rm -f "./$o"; exit 1; }"#,
        Format::Zip => {
            r#"command -v zip >/dev/null 2>&1 || { printf zip; exit 96; }
zip -qry "./$o" "$@" || { rm -f "./$o"; exit 1; }"#
        }
    }))
}

/// Extracts into a new folder named after the archive and prints its path.
pub(super) fn extract(path: &RemotePath) -> Result<Script> {
    Ok(Script::new(FREE_NAME).set("p", path)?.text(
        r#"d="${p%/*}"; f="${p##*/}"
case "$f" in
  *.tar.gz) n="${f%.tar.gz}"; k=z;; *.tgz) n="${f%.tgz}"; k=z;;
  *.tar.bz2) n="${f%.tar.bz2}"; k=j;; *.tar.xz) n="${f%.tar.xz}"; k=J;;
  *.tar) n="${f%.tar}"; k=;; *.zip) n="${f%.zip}"; k=zip;;
  *.gz) n="${f%.gz}"; k=gz;;
  *) echo "Unknown kind of archive." >&2; exit 1;;
esac
taken && free
if [ "$k" = gz ]; then set -C; gzip -dc < "$p" > "$d/$n"
else
  mkdir -- "$d/$n" || exit 1
  if [ "$k" = zip ]; then
    command -v unzip >/dev/null 2>&1 || { rmdir -- "$d/$n"; printf unzip; exit 96; }
    unzip -q "$p" -d "$d/$n" >&2
  else tar "-x${k}f" "$p" -C "$d/$n"; fi
fi || { rm -rf -- "$d/$n"; exit 1; }
printf %s "$d/$n""#,
    ))
}

pub(super) fn content(path: &RemotePath, limit: usize) -> Result<Script> {
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    Script::new("head -c ").number(limit).text(" < ").arg(path)
}

/// First line: version, size, whether it can be written. Then the content.
pub(super) fn read(path: &RemotePath, limit: usize) -> Result<Script> {
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    Ok(Script::default()
        .set("p", path)?
        .text(
            r#"[ -d "$p" ] && { echo "This is a folder." >&2; exit 1; }
[ -f "$p" ] || [ ! -e "$p" ] || { echo "This is not a regular file." >&2; exit 1; }
v=$(cksum < "$p") || exit 1
if [ -w "$p" ]; then w=1; else w=0; fi
printf '%s|%s|%s\n' "$v" "$(wc -c < "$p" | tr -d ' ')" "$w"
head -c "#,
        )
        .number(limit)
        .text(r#" < "$p""#))
}

/// Replaces the file in one step when that keeps owner, mode and links; writes into it
/// otherwise. Prints the new version.
pub(super) fn write(path: &RemotePath, text: &str, version: Option<&str>) -> Result<Script> {
    Ok(Script::default()
        .set("p", path)?
        .set("v", version.unwrap_or(""))?
        .set("check", if version.is_some() { "1" } else { "" })?
        .set("text", text)?
        .text(
            r#"if [ -L "$p" ]; then p=$(readlink -f -- "$p") || exit 1; fi
if [ -n "$check" ]; then
  now=$( [ -e "$p" ] && cksum < "$p" )
  [ "$now" = "$v" ] || exit 94
fi
d="${p%/*}/"
if [ -e "$p" ]; then
  [ -f "$p" ] || { echo "This is not a regular file." >&2; exit 1; }
  if [ -w "$d" ] && [ "$(stat -c %h -- "$p")" = 1 ] && { [ "$(id -u)" = 0 ] || [ "$(stat -c %u -- "$p")" = "$(id -u)" ]; } \
    && t=$(mktemp "${d}.vyron-XXXXXX" 2>/dev/null); then
    trap 'rm -f -- "$t"' EXIT
    # The copy takes over mode, owner and access rules. A full disk is noticed here.
    cp -a -- "$p" "$t" && printf %s "$text" > "$t" && touch -- "$t" && mv -f -- "$t" "$p" || exit 1
  else
    printf %s "$text" > "$p" || exit 1
  fi
else
  printf %s "$text" > "$p" || exit 1
fi
cksum < "$p""#,
        ))
}
