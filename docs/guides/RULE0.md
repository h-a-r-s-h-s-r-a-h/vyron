# Rule 0: the banned-words scan

The owner keeps a private list of words that must never appear anywhere in this
repository: not in code, comments, docs, file names, commit messages, branch or
tag names, package metadata, or metadata embedded in images.

This guide explains how that rule is enforced and what to do when the scan fails.

## What is enforced

| Where | Check |
|---|---|
| Staged files (names and full contents, including binary files) | no banned word |
| Commit message | no banned word, and **no trailers of any kind** (`Something-by:`, `Refs:` and similar lines at the end of a message are refused) |
| Whole working tree | no banned word in any file git would track |
| Whole history | no banned word in any commit message, author or committer field, branch or tag name, historic path, or historic file content |

Lockfiles (`Cargo.lock`, `pnpm-lock.yaml`) are the one tolerated place: a
third-party package whose published name contains a listed word is reported as
a warning, not a failure. Prefer another dependency when one exists.

## One-time setup on a new machine

1. Get the word list from the owner. It is deliberately **not** in the repository.
2. Save it outside the repository:

   ```sh
   mkdir -p ~/.config/vyron-dev
   chmod 700 ~/.config/vyron-dev
   # put the list here, one regular expression per line:
   $EDITOR ~/.config/vyron-dev/rule0-words.txt
   chmod 600 ~/.config/vyron-dev/rule0-words.txt
   ```

   On Windows the default location is `%USERPROFILE%\.config\vyron-dev\rule0-words.txt`.
   To keep it somewhere else, set the environment variable `VYRON_RULE0_WORDS` to its full path.

3. Turn on the commit hooks (once per clone):

   ```sh
   git config core.hooksPath scripts/hooks
   ```

From now on every `git commit` runs the scan on what is staged and on the message.

## Format of the word list

- One JavaScript regular expression per line, matched without regard to case.
- Blank lines and lines starting with `#` are ignored.
- Use `\b` word boundaries so that a short word does not match inside a longer one.

Never copy the list, or any line of it, into the repository, an issue, a commit
message or CI logs.

## Running the scan by hand

```sh
node scripts/rule0-scan.mjs --staged      # what is about to be committed
node scripts/rule0-scan.mjs --tree        # every file git would track
node scripts/rule0-scan.mjs --history     # every commit, author, ref and file version
node scripts/rule0-scan.mjs --message path/to/message.txt
```

Exit code `0` means clean, `1` means a hit was found, `2` means the scan could not run
(for example the word list is missing).

The combined check command (`pnpm check`, which arrives with the app scaffold in milestone 0) runs `--tree` together with all other checks.

## When the scan fails

1. Read the output. Each line names the file and line number (or the commit) and the matched text.
2. Fix it:
   - **A file:** reword or remove the text, stage the file again, commit again.
   - **A file name:** rename the file.
   - **An image:** strip its metadata with
     `node scripts/brand/strip-png-metadata.mjs in.png out.png` (see [BRAND.md](BRAND.md)).
   - **A commit message:** rewrite the message. Remove any trailer lines.
   - **A dependency name in a lockfile:** this is a warning. Look for an alternative package and record the outcome in `docs/DECISIONS.md`.
3. If the hit is already **in history** (the `--history` scan fails), the affected commits must be
   rewritten before any other work continues:

   ```sh
   # example: fix the message of an older commit
   git rebase -i <commit-before-the-bad-one>     # mark the commit as "reword"
   # example: remove a file version from every commit
   git filter-repo --path path/to/file --invert-paths   # needs git-filter-repo
   ```

   Then run `node scripts/rule0-scan.mjs --history` again until it is clean, and add a line
   to `docs/PROGRESS.md` saying that history was cleaned and when. Do not repeat the removed text.

## Never bypass the hooks

Do not commit with `--no-verify`. If the hooks block a commit and you believe the hit is a
false positive, ask the owner to adjust the private list instead.

## Commit identity

Commits are made only under the repository owner's existing git identity. Do not pass
`--author`, and do not change `user.name` or `user.email` for this repository.

## In CI

The workflow reads the list from the repository secret `RULE0_WORDS` and runs
`node scripts/rule0-scan.mjs --tree` and `--history`. When the secret is not configured
(for example on a fork) the scan prints a warning and is skipped; it never prints the list.
