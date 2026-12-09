<div align="center">

# nomanga

**A cross-platform manga reader with a sandboxed, WebAssembly extension system.**

[**Documentation: notreallyuri.github.io/nomanga**](https://notreallyuri.github.io/nomanga)

[Install nomanga](https://notreallyuri.github.io/nomanga/docs/install) ·
[Installing extensions](https://notreallyuri.github.io/nomanga/docs/extensions) ·
[Writing a source](https://notreallyuri.github.io/nomanga/docs/writing-a-source) ·
[Architecture](https://notreallyuri.github.io/nomanga/docs/architecture)

</div>

Sources — the sites manga is fetched from — are not baked into the app. They ship as WebAssembly plugins running inside an [Extism](https://extism.org) sandbox with an explicit allow-list of hostnames each extension may reach. The desktop app uses Tauri v2 and Leptos; everything below the UI is Rust.

> **Status:** early but usable. The engine, extension ABI (`v5`–`v6`), host, SQLite persistence, library, multi-layout reader, offline downloads, history, backups, and folder sync are all in place. nomanga ships with no built-in sources; see [Installing extensions](https://notreallyuri.github.io/nomanga/docs/extensions) to add repositories or local `.wasm` plugins.

<div align="center">
<img src="docs/src/screens/library.webp" alt="The library screen" width="820">
</div>

## Features

- **Library** — shelves with drag-to-reorder, private (hidden from *All*) and default categories, per-shelf sort, custom accents/icons, and bulk category editing. Optional Argon2 password lock with selectable relock policies.
- **Reader** — single-page, double-page, and vertical-scroll (webtoon) layouts, zoom behaviors, reading direction, page scrubber, and one-chapter prefetching. Settings resolve through **Global → Source → Manga** overrides.
- **Browse & search** — per-source homepage feeds and filtered search with multi-select and sort controls.
- **Downloads** — persistent offline download queue with pause, per-chapter cancel, and atomic storage.
- **History & updates** — grouped reading history, exact-page resume, and background update checks with desktop notifications.
- **Backup & sync** — gzipped JSON backups (`Merge` and `Replace`) plus folder-based sync between devices with `pre-pull` / `post-push` shell hooks.
- **Sandboxed sources** — every extension runs in WebAssembly and may only contact the hosts declared upfront, checked on both initial requests and HTTP redirects.

<div align="center">
<img src="docs/src/screens/reader.webp" alt="The reader" width="820">
</div>

## Quick start

Prerequisites: a Rust toolchain (`edition = "2024"`), `wasm32-unknown-unknown`, `trunk`, `tauri-cli`, and the [Tauri v2 system dependencies](https://tauri.app/start/prerequisites/) for your OS.

```sh
rustup target add wasm32-unknown-unknown
cd client-leptos
SQLX_OFFLINE=true cargo tauri dev
```

Then open **Settings → Extensions** and add a repository to get sources — see [Installing extensions](https://notreallyuri.github.io/nomanga/docs/extensions).

Prebuilt bundles and `nomanga-cli` binaries are published on [Releases](https://github.com/notreallyuri/nomanga/releases); see [Building & packaging](https://notreallyuri.github.io/nomanga/docs/building) for platform notes including Arch's PKGBUILD.

## Documentation

Full guides and reference documentation live in the [docs site](docs/README.md) and online at **<https://notreallyuri.github.io/nomanga>**:

- [Installing nomanga](https://notreallyuri.github.io/nomanga/docs/install) — installers, Arch PKGBUILD, SmartScreen & Gatekeeper notes
- [Installing extensions](https://notreallyuri.github.io/nomanga/docs/extensions) — repository catalogs, deep links, and sandbox guarantees
- [Writing a source](https://notreallyuri.github.io/nomanga/docs/writing-a-source) — step by step, from `cargo new` to a `.wasm`
- [Publishing a repository](https://notreallyuri.github.io/nomanga/docs/publishing) — static index format, GitHub Pages, baked icons
- [CLI reference](https://notreallyuri.github.io/nomanga/docs/cli) — running extensions and building catalogs without the app
- [Architecture](https://notreallyuri.github.io/nomanga/docs/architecture) — crates, ABI compatibility, transport boundary, and SQLite

## License

Copyright 2026 notreallyuri

Licensed under [Apache-2.0](LICENSE). That covers the app and every crate in the workspace, including `nomanga-core` and `nomanga-sdk` — so any source you build against the SDK can carry whatever license you choose.

## Tech stack

Rust (workspace, edition 2024) · [Extism](https://extism.org) (WASM host/PDK) · [Tauri v2](https://tauri.app) · [Leptos](https://leptos.dev) (CSR WASM) + Tailwind CSS v4 · [sqlx](https://github.com/launchbadge/sqlx) + SQLite · `scraper` for HTML parsing.
