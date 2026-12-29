# Daily development

## Commands (run in the project folder)

| Command | What it does |
|---|---|
| `pnpm dev` | The desktop app with live reload |
| `VITE_IPC_MOCK=1 pnpm ui` | Only the interface, in a browser at <http://127.0.0.1:1420>, with a pretend backend |
| `pnpm check` | Every check that must pass before a commit |
| `pnpm check:quick` | The same without browser tests and the desktop shell |
| `cargo test -p vyron-core` | Core tests only |
| `pnpm --dir app format` | Format the interface code |
| `cargo fmt --all` | Format the Rust code |

A check that cannot run on your machine is listed as `SKIPPED` with the reason. Skipped is not passed.

If you run browser tests by hand, do not run the container tests at the same time: starting a container changes the
network interfaces, the browser drops its requests (`ERR_NETWORK_CHANGED`) and a page can stay blank. `pnpm check` takes
care of the order.

Browser tests need a browser once: `pnpm --dir app exec playwright install chromium`. To use an installed Chrome
instead, set `VYRON_BROWSER_CHANNEL=chrome`. Screenshots are saved in `app/test-results/`; look at them.

## Commit

1. `pnpm check`
2. Update the documents your change affects, in the same commit.
3. `git commit` with a Conventional Commits subject (`feat: …`, `fix: …`, `docs: …`), no trailers. The hooks scan the
   change and the message ([RULE0.md](RULE0.md)).

## Add a command the interface can call

1. Write the logic and its test in `crates/vyron-core`.
2. Add a thin function in `app/src-tauri/src/commands.rs` and list it in `generate_handler!` in `lib.rs`.
3. Add its name to `COMMANDS` in `app/src-tauri/build.rs`.
4. Grant it to the main window in `app/src-tauri/capabilities/main.json` (`app_info` becomes `allow-app-info`).
5. Add a typed function in `app/src/lib/ipc/` and an answer in `app/src/lib/ipc/mock.ts`.

Forgetting step 3 or 4 makes the call fail; that is the intended safe default.

## Interface rules

- Colours only through tokens (`app/src/lib/design/tokens.css`). `pnpm contrast` enforces it.
- Components import from `$lib/design` and call the core only through `$lib/ipc`. Lint enforces it.
- Text from servers is rendered as text, never as HTML.
- A control whose feature does not exist yet calls `notBuiltYet()`. None may remain at release:
  `grep -rn notBuiltYet app/src`.
