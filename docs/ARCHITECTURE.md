# Architecture

```
app/src (Svelte)  →  app/src/lib/ipc (typed calls)  →  app/src-tauri (thin shell)  →  crates/vyron-core (all logic)
```

| Part | Responsibility | Must not |
|---|---|---|
| `crates/vyron-core` | Everything the app does | depend on Tauri or the interface |
| `crates/vyron-testkit` | Throw-away servers for tests | be used outside tests |
| `app/src-tauri` | Translate commands and streams, windows, packaging | contain logic |
| `app/src/lib/ipc` | The only place that calls the core | be bypassed (lint rule) |
| `app/src/lib/design` | Tokens and base components | know about features |
| `app/src/features/<name>` | One folder per feature | import another feature's internals |

## Errors

Every failure has the shape `{ code, message, hint, detail }` (`vyron-core/src/error.rs`, `lib/ipc/errors.ts`).

## Who may call the core

Every command is listed in `app/src-tauri/build.rs` and granted to the window labelled `main` in
`capabilities/main.json`. No other window appears in any capability, so none can call anything.
Two tests in `app/src-tauri/src/lib.rs` prove both halves.

## Layout

Title bar, server rail (240 px or 56 px), main area, dock. Widths: 1280 and up full, 1024–1279 icons only, 800–1023 narrow.
Dock panels stay mounted while hidden, so terminals will keep running.

This document grows with each milestone.
