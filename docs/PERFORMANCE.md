# Performance

Measured on 30 December 2026 on one computer: Linux x86-64, 16 cores, 15 GB, with other programs running. Windows and macOS were
not measured.

| What | Budget | Measured | |
|---|---|---|---|
| Start to a window with content | 1.5 s | 0.42 to 0.48 s; 1.4 s the first time | met |
| Memory of the core, 3 servers connected | 60 MB | 13.5 MB by itself; 58 MB private in the app | met, see below |
| Whole app, one terminal | 250 MB | 464 MB, see below | **missed** |
| Click to visible change | 100 ms | below 100 ms for every view | met |
| Folder of 1,000 entries | 300 ms | 12 ms, first time 18 ms | met |
| Keystroke, compared with `ssh` | 10 ms more | 4 ms there and back, `ssh` 16 ms | met |
| Upload of 200 MB | 70% of `scp` | 82% (157 to 172 MB/s) | met |
| Download of 200 MB | 70% of `scp` | 110 to 121% | met |
| Metrics on the server, every 2 s | 1% of one core | 0.25% | met |
| Installer | 25 MB | `.deb` 8.0 MB, `.rpm` 8.7 MB | met |
| Installer, AppImage | 25 MB | 95 MB | **missed** |

The servers were containers on the same computer. Over a real network its delay is added, the same as for `ssh`.
The click was measured in Chrome with made-up servers, so without the time a server needs.

## What is missed, and the plan

**Memory of the whole app.** Proportional memory, so shared libraries count once:

| | Nothing open | One terminal | … after 200,000 lines |
|---|---|---|---|
| App with the core | 104 MB | 104 MB | 104 MB |
| Network process of the web engine | 23 MB | 23 MB | 23 MB |
| Page | 257 MB | 337 MB | 387 MB |
| Together | 384 MB | 464 MB | 514 MB |

The same web engine needs 122 MB for an **empty** page, so an empty app already takes about 250 MB in this measurement. It ran on a
virtual screen without a graphics card, where a program draws what the card would draw. That costs memory too: a terminal uses it for
its canvas. A real desktop also shares the libraries with other programs.

Done so far: the logo is decoded at the size it is shown (it cost 50 MB), and views load when they are opened (the script at the start
went from 1.14 MB to 0.34 MB). Next:

1. Measure on a real desktop, on Windows and on macOS. The numbers above may be too high.
2. Load the terminal library only with the first terminal.
3. Offer drawing terminals without the graphics card on computers that have none.

**Size of the AppImage.** It contains the web engine, so that it runs on any Linux. The packages use the one of the system. Plan:
none; recommend `.deb` and `.rpm`, and keep the AppImage for other systems.

## Measure again

On a quiet computer:

```sh
# the core against test servers
cargo test --release -p vyron-core --test performance -- --ignored --nocapture --test-threads 1

# start and memory of the app
node scripts/desktop/run.mjs pnpm --dir app tauri build --bundles deb
node scripts/desktop/run.mjs xvfb-run -a -s "-screen 0 1280x800x24" dbus-run-session \
  scripts/desktop/measure.sh target/desktop/release/vyron-app

# clicks and scrolling
pnpm --dir app e2e --grep @timing
```

The numbers of `scp` change by a factor of two between runs, so compare only numbers of the same run. The last two rounds of
uploads are in the table.
