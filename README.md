![Blood Browser — a real browser on the Blood engine](docs/header.webp)

# Blood Browser

**A real browser on the [Blood](https://blood-lang.org) engine. No Chromium.**

![Blood engine](https://img.shields.io/badge/engine-Blood-8a0303)
![version](https://img.shields.io/badge/version-v1.4-blue)
![platform](https://img.shields.io/badge/platform-macOS-lightgrey)
![license MIT](https://img.shields.io/badge/license-MIT-green)

> [Blood](https://blood-lang.org) — a stupidly fast language for building
> anything. memory-safe with typed effects and built-in verification.
> no garbage collector.

Blood Browser takes the headless Blood Browser engine and gives it a
window: tabs, bookmarks, history, find in page — the everyday browser
furniture, running on an engine that isn't Chromium, WebKit or Gecko.
Pages render through the engine's own service; clicks and typing replay
into the page, and the picture you see is the page the engine sees.

![Blood Browser GUI](docs/screenshot.png)

## What works (v1.4)

- **Tabs** — multiple pages, per-tab history, Cmd+T / Cmd+W, switch/new/close
- **Session restore** — tabs persist and re-render on start
- **Bookmarks** — star button (Cmd+D), bookmarks bar, persisted to disk
- **History** — visits logged and deduped, History panel (Cmd+Y)
- **Find in page** — Cmd+F bar with count, next/prev, highlight marks
- **Keyboard shortcuts** — Cmd+L, Cmd+R, Cmd+[/], Cmd+D, Cmd+Y, Cmd+F
- **Address-bar search** — bare words go to DuckDuckGo HTML
- **Cookies** persist between pages

The full iteration list, in priority order with ship status, is in
[FEATURES.md](FEATURES.md).

## How it's put together

| Piece | What it is |
|---|---|
| `bundle/` | The shipping form: one self-contained Rust binary. It embeds the Blood Browser engine, extracts it on first run, keeps it alive as a warm local service (named session, cookie jar, HTTP cache), and serves the GUI on `127.0.0.1:18731`. No Python, no separate install. |
| `app/` | The macOS app shell (Swift) that hosts the GUI as Blood Browser.app. |
| `server.py` | The original development shell, stdlib-only Python. Drives `blood-browser render --json` with a replayed action list and a persistent cookie jar on `127.0.0.1:18710`. |
| `probes/` | Small test scripts used to prove engine behaviour (find, actions, rendering) while building the features. |

## Build and run

You need the Blood Browser engine binary first (`blood-browser`, from the
Blood project). The bundle embeds it at compile time:

```sh
# place the engine binary next to main.rs, then:
cd bundle && cargo build --release
```

Development shell, no build step:

```sh
BLOOD_BROWSER=/path/to/blood-browser python3 server.py
# GUI on http://127.0.0.1:18710
```

## Limits, honestly

The engine is pre-alpha, and this browser inherits its edges:

- **No logins, no secrets.** The engine's TLS is unaudited, so Blood
  Browser is for reading and scraping, never accounts or passwords.
- **No extensions** — the engine has no extension API.
- **No media playback or WebRTC** — the engine has no audio/video.
- **No sync accounts.**
- Renders are honest but not instant; it will not beat Chrome in a race.
  It will show you pages Chrome's ecosystem can't be bothered with,
  in a binary you can read end to end.

## About

Built on the Blood Browser engine from the [Blood](https://blood-lang.org)
project (Blood is **early pre-alpha**). Independent project, not
affiliated with Anomaly or the Blood team.
