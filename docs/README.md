# The documentation site

The landing page and documentation for **nomanga**: installing the app, adding extension repositories, configuring the library and reader, and authoring sandboxed WebAssembly sources. It follows the same hand-built static Next.js architecture as [`novn`](https://github.com/notreallyuri/novn).

```sh
pnpm install
pnpm dev      # http://localhost:3000
pnpm build    # static export in out/
pnpm lint     # Biome check
pnpm format   # Biome format
```

## Static export & `basePath`

The production build sets `output: "export"` with `basePath: "/nomanga"` for GitHub Pages (`https://notreallyuri.github.io/nomanga`), while local `next dev` serves at `/`. Links go through `next/link` and screenshots live in `src/screens/` imported as modules via `next/image` so `/nomanga` prefixes rewrite automatically. CI runs a grep guard rejecting hand-written root-absolute `href="/..."` or `src="/..."` attributes.

`public/.nojekyll` prevents GitHub Pages from ignoring `_next/`.

## Syntax highlighting

Code blocks are highlighted at build time with `web-tree-sitter` and the grammars staged in `src/highlight/` (`rust`, `bash`, `toml`, and `json`), so zero highlighter runtime ships to the browser. Lines in `rust` snippets starting with `# ` are compiled/hidden context lines stripped from display and copy output (just like rustdoc).

## Search & link checks

`predev` and `prebuild` run `python3 ../scripts/build_search_index.py` to regenerate `public/search-index.json` across every `src/app/docs/**/page.mdx` section. After `pnpm build`, `python3 ../scripts/check_links.py` checks Markdown links, exported routes, search index coverage, and stray unescaped `{braces}` in MDX prose.
