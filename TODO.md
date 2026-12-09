# TODO

## Open

### Release blockers

What stands between `release-prep` and tagging `v0.1.0`. The client port and
the React removal are done (see *Done → Client*); everything left is either a
credential only the owner can make or a pipeline that has never run.

- [ ] Exercise `update-manifest` with a throwaway pre-release tag (e.g.
  `v0.1.0-rc.1`). The manual run (2026-12-09, run 48356597916) built and signed
  all three platforms — both `.sig` files verify against the pubkey with
  minisign — but `create-release`, the release upload and `update-manifest`
  only run on a `v*` tag, so `latest.json` has never been generated. It expects
  exactly one `*-setup.exe.sig` and one `*.app.tar.gz.sig`, which matches what
  the run produced.
- [x] The Tauri CLI comes from `cargo binstall` (prebuilt) instead of a
  ~9-minute source build on every leg.
- [ ] Confirm the macOS fix. Under `cargo tauri build --target
  universal-apple-darwin`, trunk's wasm build failed within seconds, twice,
  with its error truncated — while the same cargo build run directly passed.
  CI now runs `trunk build --release` itself and passes `beforeBuildCommand:""`
  to Tauri, as the flake does. Root cause unconfirmed (suspect: an env var the
  Tauri CLI sets for the universal target leaking into the wasm build).
- [ ] Run the Leptos client on macOS — the one platform it has never run on.
  Linux (Arch) and Windows ran local Leptos builds before the 2026-12-09
  changes; those changes are not OS-specific apart from self-update. The
  universal `.dmg` from run 48356597916 is the build to try.
- [ ] Self-update has never run anywhere. It compiles on its real targets (CI,
  2026-12-09), but the first real test is installing one release and updating
  to the next, so it needs two published releases.
- [x] Arch package builds, installs and resolves every library in an
  `archlinux:base-devel` container (2026-12-09, after the `pkgver()` fallback
  and `!lto` fixes).
- [x] `create-release` fails a tag that disagrees with `tauri.conf.json`'s
  `version` (or a workspace version that disagrees with it); a pre-release tag
  is checked on its base and marks the draft as a pre-release.

### App self-update

Distinct from everything else filed under "Updates", which all means *library*
updates — checking sources for new chapters. This section is the app updating
itself. Keep the words apart in UI copy too.

Implemented on `release-prep` (2026-12-09), following the decided platform
split: Windows + macOS get `tauri-plugin-updater`, behind
`#[cfg(any(target_os = "windows", target_os = "macos"))]` and a target-specific
dependency, so the Linux binary carries no updater at all. Commands live in
`client/src-tauri/src/commands/self_update.rs` (`self_update_supported`,
`app_version`, `check_self_update`, `install_self_update`); the UI store is
`client/src/services/self_update.rs`. `update_on_startup` now has its consumer:
a silent background `check()` once settings load, surfacing an "Install and
restart" toast. Settings → System shows the running version everywhere, and the
switch plus a "Check for updates" button only where supported.
`createUpdaterArtifacts` is set in `tauri.windows.conf.json` and
`tauri.macos.conf.json`, not the base config, so Linux and AUR builds need no
signing key. No capability grants the updater to the webview — the UI only
calls the app's own commands — and `tauri-plugin-process` is not needed since
`app.restart()` covers relaunch.

- [ ] Download progress. Install shows only a "Downloading the update…" notice.
- [ ] Decide the AUR shape (below) — Linux "delegates to pacman" only once
  pacman can see a package.

Prerequisite on the Linux side: "pacman handles it" is only true for a package
pacman can see, and `packaging/arch/PKGBUILD` currently lives in this repo and
nowhere else, so updating means re-running `makepkg -si` from a fresh clone.
Needs a decision when published: `nomanga-git` tracks `main` and recompiles
wasmtime on every commit and always looks newer than any tag, versus a
`nomanga-bin` tracking release tags — friendlier, and cheap since CI already
builds the binary (a plain tarball, or extracted from the `.deb`, which is the
usual AUR pattern for Tauri apps).

### Cloudflare bypass

Gated as **experimental** since 2026-12-09: `experimental_cloudflare_bypass` in
`SystemSettings`, off by default on every platform, toggled under Settings →
System → Experimental. With it off, `solve_challenge` refuses and a source that
declares a challenge shows a hint pointing at the setting instead of the Verify
button. On Linux the toggle carries a warning that the check window can render
blank, especially under Wayland.

NatoManga no longer needs this — the source moved to `manganato.gg`, which
answers the app's own client ungated. What remains open is the general
capability, for the next source that puts a managed challenge in front of a
page the app has to read.

- [ ] Make it work on Linux (WebKitGTK). The challenge window can paint black
  under Wayland; until it reliably solves there, it stays experimental.
- [ ] Finish the bypass. The harvesting path is **built**, end to end, and
  unproven against a real gate:
  - `Challenge { url, cookies }` is an optional field on `SourceInfo`
    (`packages/core/src/extension/source.rs`), additive at ABI 6 — an ABI 5
    extension emits none and reads as `None`, which is why `ABI_MIN_SUPPORTED`
    stayed at 5.
  - `solve_challenge` / `cancel_challenge`
    (`client/src-tauri/src/commands/challenge.rs`) open the declared page in a
    separate window, poll the webview cookie store, and copy every named cookie
    — Domain and Path carried over, not just `name=value` — into the shared
    `reqwest::cookie::Jar` the transport, image proxy and download worker all
    read. `client/src/components/challenge_dialog.rs` drives it.
  - A separate window rather than an embedded one because on Linux wry packs a
    child webview into the window's GtkBox, which ignores its bounds and lays
    out as a sibling of the app.
  - The jar is in-memory, so a clearance does not survive a restart. Persisting
    it is the open question, and it is a credential — it wants the care the
    debug export's redaction got.
  - Still missing: a source that actually exercises it.

- **Cookie harvesting alone is not sufficient in the general case. Measured
  against NatoManga 2026-07-30, before the domain move; do not re-derive it.**
  A fresh `cf_clearance` from a real browser, replayed from the same machine and
  IP through the app's reqwest client, 403'd identically to sending no cookie at
  all. curl behaved the same. Not a UA problem — Firefox 128/140/143/145 and a
  current Chrome string all 403'd. Not a provenance problem either: the app's
  own challenge window solved a real interstitial and minted one, and that
  cookie replayed seconds later under WebKit's own UA 403'd too. Cloudflare was
  gating on the client's TLS/HTTP fingerprint, which is the one thing a cookie
  cannot carry.
  Two things worth keeping:
  - The challenge only renders and passes when the webview keeps its **native**
    user agent. Forcing core's `USER_AGENT` onto it made Cloudflare serve
    Gecko-targeted challenge code to a WebKit engine, which hung and painted the
    window black. `challenge.rs` deliberately does not pin the UA, and whatever
    is built next must let the engine be honest about what it is.
  - Gates are route-scoped. `/` was open to bare curl with no user agent while
    `/manga-list/*` and `/manga/*` were gated, and those routes answered a
    browser-shaped request with a real, solvable interstitial. Only the *export*
    to reqwest failed.
  So when the harvesting path meets a fingerprint-gated source, the fetch itself
  has to happen in a browser engine. Two options if that day comes: route the
  blocked fetches through the webview (Tauri v2 can grant remote URLs IPC
  access, so a page in the source's own origin can fetch and hand the HTML
  back), or swap the HTTP stack for one that reproduces a browser's TLS
  fingerprint.

### Extension distribution

- [ ] Check for extension updates in the background, the way library updates
  already do, instead of only on a visit to Settings → Extensions. The catalog
  fetch and the version comparison both exist; what is missing is a schedule
  and somewhere to surface "3 extensions have updates".

### Updates

- [ ] Tray menu implementation.

### Downloads

- [ ] Parallelise pages *within* a chapter. Chapters now download in parallel
  (see *Done*); this is the other axis — same request budget, but the next
  chapter to read finishes sooner. Needs the cancel check at the page loop to
  move into the join, and the two compete for the same politeness budget, so
  doing both means bounding N×M.
- [ ] Image requests are unthrottled — `SourceMethod` has no `Image` variant.
  Parallel downloads are the first time several requests hit one CDN at once,
  which is what MadaraDex-style shields react to; the cap of 4 and the per-source
  max of 2 are the only guard today.

### Quality

- [ ] UI tests. Neither the client nor nocomponents tests what renders, so every
  screen is verified by eye; that is where a regression hides.

### Release & distribution

Versioning is settled as of 2026-07-30: every manifest reads `0.1.0`, and
`[workspace.package]` in the root `Cargo.toml` carries `version`, `license` and
`repository` so a release is one edit. `core` and `sdk` keep their own
versions — they are the pair a third party would pin. `pkgver()` derives from
`git describe`, so the Arch package tracks releases on its own once a tag
exists.

- [ ] Tag `v0.1.0`, once *Release blockers* is empty. The tag *is* the release
  — `build.yml` triggers on `v*`, cuts a draft GitHub release, runs the
  three-platform build, writes `latest.json`, and only then publishes it. Any
  failure leaves the draft unpublished. A pre-release tag (`v0.1.0-rc.1`)
  publishes as a pre-release, which `releases/latest` never points at.
- [ ] Publish to crates.io, in order: `core` → `host` → `sdk`. Only `core` has
  to go first. Both `host` and `sdk` already carry `version = "0.1.0"` on their
  `nomanga-core` path dependency. `cli` still has `*` on its path deps, so it
  would need the same treatment if `cargo install nomanga-cli` becomes a goal.
- [ ] Move the client to its own repository, taking `nomanga-services` with it.
  Unblocked now that the port is done and the React client is gone — it is one
  move of a finished thing. The seam is reusable engine versus app: this repo
  keeps `core`, `sdk`, `host` and `cli`; the client repo gets `nomanga-client`,
  `nomanga-client-ui` and `nomanga-services`, all `publish = false`.
  Services stays off crates.io on purpose — its public API is really the app's
  SQLite schema, so SemVer on it is a permanent tax for no external consumer.
  Travelling with services: the `.sqlx` offline cache, the migrations,
  `SQLX_OFFLINE: true` in CI, the Tauri bundling, `packaging/arch/PKGBUILD`,
  `packaging/install-local.sh`, the `.desktop` file, and now the updater
  manifest job. The CLI build step stays.

### System

#### E. Developer section

Whole nav entry gated behind a `developer_mode` switch in System, invisible by
default.

- [ ] Debug server (optional follow-on to the in-app panels).
  - Loopback `127.0.0.1` listener only, off by default. This is the one piece of
    the topic with a real security surface.

## Done

### Client

- [x] React → Leptos port, finished and promoted (2026-12-09). The React client
  (`client/`, pnpm/vite, tauri-specta bindings) is deleted and `client-leptos/`
  moved to `client/`; the crates are `nomanga-client-ui` (Trunk, wasm) and
  `nomanga-client` (Tauri). CI, `build.yml`, `flake.nix`, the PKGBUILD and the
  docs build the Leptos client. Data layer: one `Copy` context store per domain
  in place of a query client (`providers/mod.rs`); IPC is `services/ipc.rs`
  with commands named at the call site, no codegen.
- [x] Library updates dialog groups by series, not by discovery date. Rows used
  to bucket on `found_at` (= `cached_chapter.first_seen_at`, when the app first
  saw the chapter), so one sweep after a gap put the whole backlog under
  "Today". `upload_date` was not an option — it is the scrape date on some
  sources (5001 Weeb Central chapters stamped `2024-09-07`). `LibraryUpdate` now
  carries its pending chapters; groups order by newest `found_at`, chapters by
  number descending.

### Downloads

- [x] Parallel chapter downloads, 1–4 at a time (default 2), set in Settings →
  Downloads (`concurrent_downloads`, clamped by `SystemSettings::sanitize`).
  The worker is a dispatcher over a `JoinSet` that re-reads the limit each
  iteration, so changes apply without a restart, with an implicit per-source
  max of 2 so one host cannot take every slot. Pause still means "between
  chapters".
- [x] Per-source rate limits are declared in the extension packs: MangaDex,
  Mangapill, NatoManga and Webtoons override `rate_limits()`. Weeb Central does
  not and stays on the host's 1 request/second floor
  (`packages/host/src/rate_limit.rs`), which is right for a scrape.

### Browse

- [x] Name-search across every source from the browse landing. The bar is no
  longer a stub: it writes `q` into the route's search params and renders one
  row per source, each with its own query, so a slow or broken source delays and
  fails only its own row. `hide_from_search` is what picks the fan-out set.
  No new command. Each `SourceHandle` owns its own wasm instance and its own
  rate limiter, so the existing `source_search` already runs the sources in
  parallel; a batch command would have had to block on the slowest one or grow
  an event channel to stream partial results.
  Two shapes deliberately rejected:
  - A merged grid. Relevance is not comparable across sources, and the same
    series carries a different id in each, so the duplicates cannot be collapsed
    either. Per-source rows, "View all" handing off to the per-source page that
    already does infinite scroll and filters.
  - Debounce-as-you-type, which the per-source search uses. One source can
    afford a request per typing pause; every source is a burst against a
    different site each, and the per-source limiter would serialise them into
    results arriving for a term already typed past. Submits on Enter.
  Filters are excluded by design, not by omission — they are declared per source
  with no shared vocabulary, so there is nothing to fan out.
  Worth watching: N sources searched at once means N wasm instances compiled at
  once, several MB resident each. The idle sweeper reclaims them, and browsing
  each source in turn would have compiled the same set, but this is the first
  thing that compiles them all at the same moment.

### Extension distribution

- [x] Install extensions from a repository URL rather than a hand-downloaded
  `.wasm`. Settings → Extensions takes a link; the app fetches an index, lists
  what it offers, and installs, updates or reinstalls from there.
  `RepositoryIndex`/`RepositoryExtension` in core carry each extension's
  `ExtensionInfo`, a `download_url` and the full `SourceInfo` list — enough to
  render a browsable list and show the host allow-list before anything is
  downloaded.
  `download_url` may be **relative to the index**, which is what makes a
  repository publishable as a plain served directory: index and `.wasm` side by
  side, no absolute URL baked in at build time, no CI. This is the shape
  Aidoku's source lists use, and it is why `publish.sh` in each extension repo
  only has to write `docs/` for GitHub Pages. `nomanga-cli index` builds the
  index from the binaries' own metadata, so the published `abi_version` and
  source lists cannot drift from what shipped.
  Three consequences of the URL being user-pasted, all load-bearing:
  `install_from_repository` takes an extension *id*, not a download URL, so the
  app only ever fetches a binary a registered repository's own index points at;
  both fetches are size-bounded (4 MB index, 64 MB wasm) against a server that
  streams forever; and the index's `abi_version` is checked against
  `[ABI_MIN_SUPPORTED, ABI_VERSION]` before downloading, with
  `ExtensionMetadata::inspect` still authoritative on install — a repository
  that publishes a wrong ABI is caught either way.
  `browse_repositories` resolves the unsupported ids host-side so the frontend
  carries no second copy of the range, and reports per-repository failures in
  the row rather than as an error, so one dead link does not blank the list.
  Trust is handled the only way it can be: the sandbox and the declared
  allow-list contain the extension, and the allow-list is shown in a
  confirmation before the download rather than buried in source settings after.
  Adult sources staying in their own repository means they are invisible to
  anyone who has not added that second URL — no NSFW gate needed on the
  repository itself.
  Verified end to end over HTTP: `publish.sh` → served `docs/` → index fetched,
  relative `download_url` resolved, `.wasm` downloaded and loaded at ABI 5.
  Published live at `notreallyuri.github.io/nomanga-extension-mainpack`. Pages
  needed the GitHub Actions source, not "deploy from a branch": the latter runs
  Jekyll over `docs/` *even with a `.nojekyll` in it* and then dies converting
  the default theme's `style.scss`. `pages.yml` uploads the directory verbatim
  and compiles nothing.

- [x] `nomanga://add-repo?url=…` deep link, so the generated landing page can
  hand a repository straight to the app. `tauri-plugin-deep-link` registers the
  scheme; `DeepLinkProvider` parses the link, rejects anything that is not
  http(s) (the backend's `normalize_url` checks again), focuses the window,
  opens Settings → Extensions and raises a confirmation.
  The link *adds*, never installs — it is untrusted input from any page on the
  internet, so it can at most put a URL in front of the user, and installing
  stays a separate step behind the host allow-list dialog.
  On Linux this rides on `MimeType=x-scheme-handler/nomanga` in the `.desktop`
  file, so it comes from the PKGBUILD or `install-local.sh`; dev builds call
  `register_all()` at runtime since they have neither.
  Worth remembering: the page is one big `format!` raw string and
  `href="#"` contains `"#`, which closed `r#"…"#` early. It is `r##"…"##` now,
  with a test asserting the document still ends in `</html>`.

- [x] Source icons are `data:` URIs baked into the extension, not links to each
  site's favicon. The app renders `SourceInfo.icon_url` straight into an `<img>`,
  so every Browse and Sources render was one request per source to that site —
  announcing to each which extensions a user has installed, on a screen they
  open constantly.
  They live in the `.wasm` rather than the published index deliberately: an
  installed extension's `SourceInfo` comes from the binary, so index-only
  embedding would have fixed the pre-install list and left Browse still
  hotlinking. The index gets them anyway, since it is built from the binaries'
  own metadata.
  `nomanga-cli icon <url|file> --out <path>` normalises to a 64×64 PNG data URI
  (favicons are often `.ico`, MangaPill's was a 180px touch icon), and the
  source does `include_str!`. It accepts a local file because fetching is not
  always possible: two of nine were already broken in the app before this —
  WeebCentral 403s a plain fetch and NatoManga's favicon is behind Cloudflare —
  and MadaraDex 404s `/favicon.ico`, serving its logo from `wp-content`.
  Cost: +4% wasm, and the mainpack index went 1.6 KB → 43 KB. Worth watching if
  a repository ever carries many packs; the format still allows a relative
  `icons/` path the way Aidoku does.

- [x] Reinstalling an installed extension no longer lists it twice.
  `Registry::load_from` ended with `self.extensions.push(meta.extension)` on a
  `Vec<ExtensionInfo>` with no check for an existing id, so a second install
  appended a duplicate; a restart hid it because `scan` rebuilds from an empty
  `Vec` and `install` overwrites `{extension_id}.wasm` rather than adding a
  file. It now replaces the matching entry in place, and drops the sources the
  extension previously owned before inserting the new set — `push` could not do
  that, so a source removed by an update used to linger with a stale plugin.
  Activation moved ahead of every mutation of `self`, so a failure part-way
  through leaves the previous version loaded instead of half-removed.
  `packages/host/tests/reinstall.rs` covers it; it needs a real `.wasm`, so it
  takes one from `TEST_WASM` and skips when that is unset (no pack lives in this
  repo any more, and the smallest is ~1 MB).

### System

- [x] Request/response inspector (E1).
  (The open question is answered: extensions no longer reach the network at all.
  `HostRequest`/`HostResponse` in core are the wire types, `nomanga_fetch` is a
  custom Extism host function, and `nomanga_sdk::guest::send()` replaced
  `extism_pdk::http` — one function, since every extension funnels through
  `guest::Request`. ABI 3 → 4.
  `ExtensionMetadata::inspect` had to register the import too, via a
  `transport::denied()` stub: a module that imports `nomanga_fetch` will not
  instantiate without it, but metadata reads must never reach the network.
  `allowed_hosts` enforcement moved host-side with the transport, reproducing
  Extism's wildcard shape; unit-tested, including that `*.example.com` rejects
  `example.com.evil.com`. Losing that check was the one way this change could
  have quietly widened what an extension may reach.
  Sync→async bridge: the wasm call already runs on `spawn_blocking`, so blocking
  is safe but driving reqwest from it is not — requests cross a channel to a
  runtime task. The CLI has no runtime and uses `ureq` instead.
  `CallLog` is a 200-record ring with a 256 KB body cap behind a `recording`
  flag, off by default. UI lives in Developer → Network: toggle, clear, and a
  row per call expanding to source, timing, both header sets and the raw body.
  Verified live: recording off yields 0 records, on yields full URL, status,
  duration, byte counts, correct per-source attribution, request headers and
  raw HTML.
  Follow-ons this unblocks: the Cloudflare bypass now has its cookie-injection
  point, and the per-method rate limiter could move onto this transport.)

- [x] Debug export for issue reports.
  (Selected rows in the Database browser and the whole Network log export as
  JSON, so a user can attach them to a bug report for an extension developer.
  Redaction is not optional and happens host-side, because these files are
  written to be pasted into public issue trackers: credential-bearing headers
  (`Authorization`, `Cookie`, `Set-Cookie`, `X-Api-Key`, …) become `<redacted>`,
  and `source_setting.value` is redacted when the key looks secret. Both are
  real risks, not hypothetical — `guest::Request::bearer()` sets an
  Authorization header, MangaDex declares a secret `session_token`, and a live
  install had a 52-character `api_key` sitting in `source_setting`.
  `User-Agent` and `Referer` deliberately survive: they are usually the thing
  being debugged. Each export carries a `note` field saying what was removed, so
  the recipient knows a header was stripped rather than absent.)

- [x] Developer section (E2) — state and database inspector.
  (Gated behind a `developer_mode` switch in System; the nav entry is filtered
  out of the settings sidebar entirely when off. `debug_state()` reports app and
  ABI version, device name, resolved paths with an exists flag, installed
  extensions with an ABI-mismatch marker, cover-cache stats, and per-table row
  counts. `debug_table(name, page)` pages 50 rows at a time.
  Deliberately no arbitrary SQL: `TABLES` is a fixed list, and `table_page`
  resolves the caller's string against it and interpolates the resulting
  `&'static str`, so a caller-controlled string never reaches the query. sqlx
  0.9 rejects dynamic SQL outright — `AssertSqlSafe` is the audited opt-in.
  Values are stringified via the raw column type since SQLite is dynamically
  typed, with NULL rendered distinctly from empty text.)

- [x] Sync library and settings between systems via a shared folder.
  (Push writes `nomanga-<device>-<ts>.backup` into the chosen folder and updates
  a `latest.json` manifest; Pull reads the manifest, imports as Replace, and
  offers a restart. Keeps the 5 most recent snapshots per device so a bad push
  can be recovered from without growing without bound.
  Correction to the original plan: the plan put `sync_folder` and `device_id` on
  `Settings`, but `import_backup` applies `restored.settings` wholesale — those
  fields would have travelled inside the backup and overwritten the receiving
  device's identity, breaking the very conflict detection they exist for. Sync
  state lives in its own `sync.json` beside settings.json, and is never
  exported.
  Conflict detection is a warning, never a merge: `local_activity_at()` takes
  the max over library_entry.added_at, read_progress.updated_at and
  read_chapter.read_at, and the UI warns when that is newer than the snapshot
  about to be pulled. Chosen over a live DB in a cloud folder because cloud
  clients do not respect SQLite locking and two open apps corrupt the file.
  Verified end to end with the real library: 51 entries / 6 categories /
  51 memberships moved between two databases exactly.
  Push/pull command hooks (`post_push_command`, `pre_pull_command` in
  sync.json) carry the folder to remotes the filesystem cannot reach — Proton
  Drive's CLI is upload/download only, not a mount, so a plain folder path
  cannot address it. Placeholders `{folder}`, `{folder_name}` and
  `{folder_parent}`; the latter two exist because these tools take the *parent*
  as the destination when transferring a directory. Ordering is load-bearing:
  the upload runs last and `last_push_at` is only set once it succeeds, so a
  snapshot that never reached the remote is never counted as pushed; the
  download runs first and aborts before Replace touches the database. 5-minute
  timeout, stderr surfaced in the error. Presets in the UI for Proton Drive,
  rclone, rsync-over-SSH, and desktop sync clients (which need no command —
  they point the folder at the synced directory instead). The staging folder
  defaults to `<data dir>/sync`, so hook users never have to choose one; it is
  only worth changing when the folder itself is the shared medium.
  Verified against a real Proton Drive account: push and pull round-tripped
  51 entries / 6 categories with the library intact afterwards.
  These hooks must stay out of `Settings` for the same reason device identity
  does — settings travel inside a backup, so a command string there would let
  any imported backup run arbitrary commands on the importing machine.)

- [x] Backup and Restore under System settings.
  (`services/src/backup.rs` — one gzipped JSON doc with a `version` field so a
  future schema change migrates on read rather than rejecting. Carries settings,
  library entries, categories + membership, history, source preferences/settings
  and reader overrides, plus installed extension ids/versions for reporting.
  Leaves out downloads and the image cache.
  Correction to the original plan: `library_entry` has an FK onto `manga` with
  ON DELETE CASCADE, so `manga` is not purely a derived cache — the rows backing
  a library entry are structural and must ship in the backup or restore fails on
  the FK and loses every title and cover. Only those rows are included, not the
  whole manga cache.
  Merge upserts by natural key, reuses categories by name with an id remap, and
  will not rewind reading progress the local device has taken further — the
  conflict rule is `WHERE excluded.updated_at > read_progress.updated_at`.
  A local default category always survives a merge, since only one row may carry
  `is_default`. Replace clears the library graph transactionally first.
  Restore rewrites settings.json, applies to the live lock, and offers
  "Restart now" — the registry and background loop hold state a restore
  invalidates, and a restart is one line against a long tail of stale-state bugs.
  Verified against the real library: 51 entries / 6 categories → 15.8 KB.)

- [x] Image cache for covers, with a size limit and a clear action.
  (Cached at `app_cache_dir()/images/<2-hex>/<sha256(url)>` — outside the data
  dir, so it stays out of D's migration and C's snapshots. `srcimg://` is the
  chokepoint, but reader pages flow through it too, so caching is opt-in per
  call site: `sourceImageUrl(id, url, { cache: true })` appends `&cache=1` and
  only the two cover call sites set it. A hit streams from disk; a miss responds
  first and writes + evicts in a spawned task, so first paint never waits on
  disk. Eviction is LRU by `accessed_at` down to 90% of the limit; a row whose
  file vanished counts as a miss and is dropped, which is the whole orphan
  story. `ImageCacheLimit` mirrors `UpdateInterval` so the existing Select
  works unchanged, with `Off` doubling as the disable switch.)
  - Note: the proxy already sends `Cache-Control: public, max-age=86400`, so the
    webview serves many repeats without reaching the handler. The win this buys
    is *across restarts*, not within a session.

### Platform

- [x] Downloaded pages are named from the body's signature, not from anything
  the server claims. `pick_extension` used to read the URL extension, falling
  back to `Content-Type`; it misnamed 7465 of one library's 7874 "PNG" pages —
  1.82 GB, 65% of that store.
  **Reordering the two claims does not fix it, and was tried first.** Measured
  live 2026-08-01: `official.lowee.us/.../0003-001.png` answers
  `Content-Type: image/png` with a body starting `FF D8 FF` — the URL and the
  header agree with each other and both are wrong. Only the bytes are a fact, so
  `sniff_format` reads the magic number and the two claims survive purely as
  fallbacks for formats it does not recognise.
  Forward-only: webviews sniff image content and ignore the extension, so
  existing files render fine and renaming them would rewrite user data to correct
  a hint nothing reads.

- [x] Considered and dropped: recompressing downloads to save space. Measured
  against a real 2.8 GB library on 2026-08-01, so it does not need re-deriving.
  Pages already arrive at ~0.16 bytes/pixel, and re-encoding already-lossy JPEG
  buys almost nothing:
  - lossless WebP: **2.5x larger**
  - WebP q90: 17% larger; q85: 1.6% smaller
  - AVIF q80: 11.5% smaller; q70: 25% smaller, visibly lossy
  - jpegtran `-optimize -progressive`: 8.3% smaller, pixel-identical — the only
    genuinely lossless option, and not worth a mozjpeg dependency plus a pass
    over thousands of files.
  If download size becomes a problem, retention (dropping read chapters) is the
  lever, not the encoder.

- [x] Referer-gated image CDNs:
  - Affects two sources already: NatoManga (covers *and* pages) and WEBTOON
    (page images only — its covers are open). Both 403 without
    `Referer: <source base_url>`. The download worker already sent it, but the
    online reader rendered `<img src={page.image_url}>` from the webview, which
    sends the app origin instead. `referrerPolicy` can't forge a cross-origin
    referer, so the fetch had to move into the backend.
  - Done: a `srcimg://` URI scheme (`client/src-tauri/src/image_proxy.rs`)
    fetches the image host-side with the source's `base_url` as Referer and
    streams it back. `sourceImageUrl()` in `client/src/lib/source-image.ts`
    wraps a URL for it; applied to reader pages (once at the route, so the
    paged reader's preloading is covered too) and to covers via `MangaCard`
    plus the manga detail hero. Non-http URLs — downloaded chapters served over
    the asset protocol — pass through untouched, and the proxy is a
    pass-through for CDNs that don't check.
- [x] Source-based custom rate-limit:
  - So the application may properly follow the source's rate-limiting.
  - (No rate-limit is applied by default, but the developer may set one for the
    source per command.)
  - Done: `Source::rate_limits()` declares per-method limits (Homepage, Search,
    Section, Manga, Chapters, Pages); host enforces them with a per-method token
    bucket that delays (never drops) calls. ABI bumped to 2.
    (ABI 3: `SearchQuery.query` renamed to `SearchQuery.term`.)

### Library

- [x] Skip updates per category, alongside the existing per-source switch.
  A `skip_updates` column on `category`, surfaced as a toggle in the category
  options popover and a marker on the row beside default/hidden/locked.
  Two rules, both deliberate and both tested:
  - **All, not any.** An entry is muted only when *every* category it belongs to
    is marked to skip. A series filed in both "Finished" and "Reading" is still
    being read, and letting one archived shelf mute it wherever else it appears
    would make the flag act at a distance — the failure would show up as
    chapters silently never arriving, which is the hardest kind to notice. An
    entry in no category is never muted; there is nothing to have said so.
  - **Naming the target overrides it.** The skip applies to `RefreshScope::All`
    only. Refreshing a specific category or a specific entry is the user
    pointing at something, and refusing to check it would read as a broken
    button. This differs from the per-source `skip_updates`, which applies to
    every scope — worth reconciling one day, but changing source behaviour was
    out of scope here.
  Travels in backups: `CategoryRow` carries the column, and the field is
  `#[serde(default)]` so a backup written before this still imports.
- [x] Cancel a library update run, from the updates dialog. Stop replaces
  "Check for updates" while a run is in flight, and the summary reports the run
  as partial rather than as a success or a failure.
  Cheaper than the download case was, structurally: a series is committed by
  `sync_chapters` only once its whole chapter list is back, so a series boundary
  is already a safe place to stop — nothing is half-written and there is no
  cleanup decision, unlike a download, which owns files. Series never reached
  keep their old `last_checked_at`, so the next run picks them up.
  An `AtomicBool` on `AppState`, shared with the background loop deliberately:
  to the user there is one "checking for updates" in progress, and Stop should
  end whichever run is behind it.
  Two things that are load-bearing rather than incidental:
  - The flag is cleared when a run *starts*, not when it ends. A Stop pressed
    just after a run finished would otherwise sit raised and kill the next run
    before it checked anything.
  - A cancelled run still emits the terminal `done == total` progress event.
    Listeners clear their progress on that event, so without it the UI sits on a
    bar that never completes. What happened rides on the summary, not the counts.
  Pause was considered and left out — a refresh is short, and the value of pause
  in downloads was avoiding a partial file, which has no analogue here.

- [x] Pause and cancel in the downloads queue dialog.
  Pause is a `watch::channel(bool)` the worker waits on **between chapters**, so
  the one already running finishes — that keeps pause clear of the partial-file
  question, and the UI says "Paused after this chapter" rather than implying an
  instant stop.
  Cancel covers both scopes through one `cancelled: HashSet<Key>`: the queue is
  an unbounded channel and a job cannot be pulled out of the middle of it, so
  the worker checks the set when the job surfaces, and `process` checks it
  between pages to stop one already downloading.
  The partial directory is **deleted**, reusing the existing failure path.
  `record_chapter` only runs once the whole chapter lands, so nothing is in the
  database and only files need clearing — a half chapter left on disk would read
  as a complete download, which is the one outcome worth avoiding.
  `DownloadState::Cancelled` is distinct from `Failed` so it carries no error
  and the row offers Retry. `groupState` only reports a series cancelled when
  *every* chapter is, so one cancelled chapter among downloaded ones still reads
  as finished.

- [x] Listing layout (Allow user to toggle the layout in the library)
- [x] Badge Toggle
- [x] Quick filters
- [x] Chapter selection + read-state actions in the manga details route
  (Shift-click range select, plus "Select all above" / "Select all below" /
  "Select up to here" in the row menu — all measured against the rows as
  displayed, so they respect the current sort and filter and span pages.
  The bulk read action is now a single button inferred from the topmost
  selected chapter: read → "Mark unread", unread → "Mark read".)
- [x] Downloads
  (Per-chapter + bulk download to disk, delete, and offline reading via the
  asset protocol. A background queue worker fetches pages over reqwest and
  streams DownloadProgress events to a persistent sidebar indicator + queue
  dialog. Chapter table shows per-row download/delete state.)

### Updates

- [x] Move Update visualization to the bottom of the sidebar.
- [x] Add a better updates visualization on the bottom of the sidebar,
  allowing users to see anywhere in the app the current state.
  (Persistent sidebar indicator + detailed progress dialog with a per-series
  live log; plus a "Clear" action that dismisses the current updates without
  marking them read.)
- [x] Add support for background updates (configurable interval in System
  settings, off by default; desktop notification on new chapters).

### UI

- [x] Fix overflow-x in manga update dialog
- [x] Refine `source-specific` settings components
  (Unified per-source detail view: app-policy toggles + extension-declared
  settings in one screen; simplified source list.)
- [x] Refine `_app/browse.tsx` route
  (Wired up "View more" paginated section view; reworked the browse landing
  with a nicer source grid + a search-all placeholder; extracted a shared
  BrowseCard.)
- [x] Make visual improvements on the Appearance settings
  (Mode / Colour / Cover style are now visual preview grids.)
