# Make a release

Nothing here has been run yet: the project has no remote repository. Read the drafts carefully the first time.

## 1. Once: the repository

1. Create an empty, private repository on GitHub and push `main`.
2. **Settings → Secrets and variables → Actions:** add `RULE0_WORDS` with the content of your word list ([RULE0.md](RULE0.md)).
   Without it the check of words is skipped.
3. Wait for **ci**. It builds and starts the app on Linux, Windows and macOS. Fix what fails there first: Windows and macOS were
   never tried.

## 2. Every release

1. Set the version in `Cargo.toml` (`[workspace.package]`). It is the only place.
2. `pnpm check`, then commit and push. Wait for **ci**.
3. Tag and push the tag:

   ```sh
   git tag v0.1.0
   git push origin v0.1.0
   ```

4. The workflow **release** builds the installers and makes a **draft** with `SHA256SUMS.txt`.
5. Install the draft on each system and go through the quick start of the README.
6. Write the notes and press **Publish**.

## 3. Signing (needs your certificates)

Until then the builds are unsigned, and the README explains the warnings.

- **macOS:** the app is signed "ad hoc" (`signingIdentity: "-"`), which only makes it complete, not trusted. For a real signature you
  need an Apple Developer ID. Follow <https://v2.tauri.app/distribute/sign/macos/>: remove `signingIdentity` from
  `app/src-tauri/tauri.conf.json` and give the build step the variables named there.
- **Windows:** follow <https://v2.tauri.app/distribute/sign/windows/>.

## 4. Switch on updates of the app

The updater is built in and does nothing until it has a key and a place. Without them the app makes no request.

1. Make the keys. Keep the private one safe: without it, installed apps can never be updated again.

   ```sh
   pnpm --dir app tauri signer generate -w ~/.config/vyron-dev/update.key
   ```

2. Add the secrets `TAURI_SIGNING_PRIVATE_KEY` (the content of the file) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
3. In `app/src-tauri/tauri.conf.json`:

   ```json
   "bundle": { "createUpdaterArtifacts": true },
   "plugins": {
     "updater": {
       "pubkey": "the content of update.key.pub",
       "endpoints": ["https://github.com/OWNER/REPOSITORY/releases/latest/download/latest.json"]
     }
   }
   ```

   The address must be readable without a login, so a private repository does not work.
4. Make a release. The draft now also has `latest.json`.

**About VYRON** then shows **Check for updates**. It asks only when clicked. An update whose signature does not match is not installed.
