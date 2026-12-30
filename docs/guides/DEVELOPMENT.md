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

Run them with `pnpm --dir app e2e`, or only some of them with `pnpm --dir app e2e docker`. On Linux they run in a network of
their own, because Chrome gives up loading a page when a container starts on the same computer.

## Measure speed and memory

See [PERFORMANCE.md](../PERFORMANCE.md). Do it on a quiet computer, after changes to transfers, terminals or metrics.

## Commit

1. `pnpm check`
2. Update the documents your change affects, in the same commit.
3. `git commit` with a Conventional Commits subject (`feat: …`, `fix: …`, `docs: …`), no trailers. The hooks scan the
   change and the message ([RULE0.md](RULE0.md)).

## Add a request the interface can make

1. Add a variant to the `Request` of its area in `crates/vyron-core` (for example `core/session.rs`), say in `changes()`
   whether it changes the server, and answer it in `handle()`. A new area is one more line in `Core::call`.
2. Test it through `Core::call`, like `crates/vyron-core/tests/servers.rs` does.
3. Call it from the interface with `serverCall(server, area, { do: '…' })` or `appCall`, and add an answer to
   `app/src/lib/ipc/mock-core.ts`.

Only something that is no request (a stream, a file dialog) needs a command of its own: write it in
`app/src-tauri/src/commands.rs`, list it in `lib.rs` and `build.rs`, and grant it in `capabilities/main.json`.

## Interface rules

- Colours only through tokens (`app/src/lib/design/tokens.css`). `pnpm contrast` enforces it.
- Components import from `$lib/design` and call the core only through `$lib/ipc`. Lint enforces it.
- Text from servers is rendered as text, never as HTML.
- A control whose feature does not exist yet calls `notBuiltYet()`. None may remain at release:
  `grep -rn notBuiltYet app/src`.
