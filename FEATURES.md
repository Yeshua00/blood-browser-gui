# Blood Browser — feature iteration list
Yeshua's order 2026-12-25: adapt the features of the top open source browsers
(Firefox / Chromium class) to the Blood engine, top priority first, work down.
Each item ships only after it is verified live on the Mini.

## P0 — core browsing
- [x] Tabs: multiple pages, per-tab history, switch/new/close, Cmd+T / Cmd+W — shipped v1.2, verified (service API cycle + app screenshot)
- [x] Session restore: tabs persist to ~/.cache/blood-gui/tabs.json, restored + re-rendered on service start — shipped v1.2, verified across a service restart

## P1 — everyday features
- [x] Bookmarks: star button (Cmd+D), bookmarks bar, persisted to bookmarks.json — shipped v1.3, verified add/remove/persist across restart
- [x] History: visits logged (500 cap, deduped), History panel (Cmd+Y) with clickable rows, persisted to history.json — shipped v1.3, verified
- [x] Find in page: Cmd+F bar, count, next/prev, yellow marks + red current — shipped v1.4. Count comes from the render data script (works on every page incl. blood-lang.org: 20 hits); marks/jump ride actions, so they stick on normal pages (Wikipedia: 348 hits, marks visible) but not on pages whose own JS rebuilds the DOM (blood-lang.org wipes them — count still right)
- [x] Keyboard shortcuts: Cmd+L, Cmd+R, Cmd+[/], Cmd+T/W, Cmd+D, Cmd+Y, Cmd+F — shipped v1.2–v1.4 (Navigate menu)
- [x] Address-bar search: bare words go to DuckDuckGo HTML — shipped v1.2 (app + web GUI)

## P2 — depth
- [ ] Downloads: save a link/page target to ~/Downloads
- [ ] Zoom: viewport width steps (page re-render at width)
- [ ] Reader mode: clean text view of the page (engine markdown)
- [ ] View source

## Not adaptable to this engine (honest list)
- Extensions (no extension API in Blood Browser)
- Logins / password manager / autofill (TLS unaudited — standing rule: no secrets)
- Media playback, WebRTC (engine has no audio/video)
- Sync accounts
