export type NavItem = { title: string; href: string; summary?: string };
export type NavSection = { title: string; items: NavItem[] };

export const nav: NavSection[] = [
  {
    title: "Start here",
    items: [
      {
        title: "What nomanga is",
        href: "/docs",
        summary:
          "Sandboxed WASM sources, local-first storage, and crate layout.",
      },
      {
        title: "Installing nomanga",
        href: "/docs/install",
        summary:
          "Prebuilt bundles for Windows, macOS, and Linux, plus OS caveats.",
      },
      {
        title: "Installing extensions",
        href: "/docs/extensions",
        summary:
          "Repository URLs, the host allow-list, and deep-link installs.",
      },
    ],
  },
  {
    title: "Using nomanga",
    items: [
      {
        title: "Library & shelves",
        href: "/docs/library",
        summary:
          "Categories, private shelves, password locks, and refresh checks.",
      },
      {
        title: "Reader & downloads",
        href: "/docs/reader",
        summary:
          "Layouts, Global → Source → Manga overrides, and offline chapters.",
      },
      {
        title: "Backup & sync",
        href: "/docs/backup-and-sync",
        summary: "Gzipped JSON snapshots and folder sync with pull/push hooks.",
      },
    ],
  },
  {
    title: "Writing extensions",
    items: [
      {
        title: "Writing a source",
        href: "/docs/writing-a-source",
        summary: "Step by step, from cargo new to a working .wasm.",
      },
      {
        title: "Publishing a repository",
        href: "/docs/publishing",
        summary: "The index format, publish.sh, GitHub Pages, and icons.",
      },
      {
        title: "CLI reference",
        href: "/docs/cli",
        summary: "Running a source headless and indexing a pack.",
      },
    ],
  },
  {
    title: "Internals",
    items: [
      {
        title: "Architecture",
        href: "/docs/architecture",
        summary: "Crates, the extension ABI, transport boundaries, and SQLite.",
      },
      {
        title: "Building & packaging",
        href: "/docs/building",
        summary:
          "Dev builds with Trunk + Tauri v2, Nix flake, Linux dependencies, and sqlx offline.",
      },
    ],
  },
];
