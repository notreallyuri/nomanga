# nomanga client

Tauri v2 desktop app with a Leptos CSR frontend.

- `src/` — the `nomanga-client-ui` crate, compiled to WebAssembly by Trunk.
- `src-tauri/` — the `nomanga-client` crate: commands, state, downloads and the extension host.

```sh
SQLX_OFFLINE=true cargo tauri dev
SQLX_OFFLINE=true cargo tauri build
```

Needs `trunk`, `tauri-cli` v2 and the `wasm32-unknown-unknown` target. See the [building guide](../docs/src/app/docs/building/page.mdx).
