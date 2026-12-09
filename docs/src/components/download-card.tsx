"use client";

import { useEffect, useState } from "react";

type Platform = "windows" | "macos" | "linux";

type Asset = {
  name: string;
  browser_download_url: string;
  size: number;
};

type Release = {
  tag_name: string;
  html_url: string;
  published_at: string;
  assets: Asset[];
};

const RELEASES_URL = "https://github.com/notreallyuri/nomanga/releases/latest";
const API_URL =
  "https://api.github.com/repos/notreallyuri/nomanga/releases/latest";

const LABELS: Record<Platform, string> = {
  windows: "Windows",
  macos: "macOS",
  linux: "Linux",
};

function detectPlatform(): Platform {
  if (typeof navigator === "undefined") return "linux";
  const ua = navigator.userAgent.toLowerCase();
  if (ua.includes("win")) return "windows";
  if (ua.includes("mac")) return "macos";
  return "linux";
}

function formatSize(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function pickAssets(assets: Asset[], platform: Platform): Asset[] {
  const matching = assets.filter((asset) => {
    const name = asset.name.toLowerCase();
    if (name.endsWith(".sig") || name === "latest.json") return false;
    if (platform === "windows") {
      return (
        (name.endsWith(".exe") || name.endsWith(".msi")) &&
        !name.includes("cli")
      );
    }
    if (platform === "macos") {
      return name.endsWith(".dmg");
    }
    return (
      name.endsWith(".deb") ||
      name.endsWith(".rpm") ||
      name.endsWith(".appimage")
    );
  });
  return matching;
}

function pickCliAssets(assets: Asset[]): Asset[] {
  return assets.filter((asset) =>
    asset.name.toLowerCase().startsWith("nomanga-cli"),
  );
}

export function DownloadCard() {
  const [platform, setPlatform] = useState<Platform>("linux");
  const [release, setRelease] = useState<Release | null>(null);
  const [status, setStatus] = useState<"loading" | "ready" | "fallback">(
    "loading",
  );
  const [copiedMac, setCopiedMac] = useState(false);

  useEffect(() => {
    setPlatform(detectPlatform());
    const controller = new AbortController();

    fetch(API_URL, {
      signal: controller.signal,
      headers: { Accept: "application/vnd.github+json" },
    })
      .then((res) => {
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        return res.json() as Promise<Release>;
      })
      .then((data) => {
        setRelease(data);
        setStatus("ready");
      })
      .catch((error: unknown) => {
        if (error instanceof DOMException && error.name === "AbortError") {
          return;
        }
        setStatus("fallback");
      });

    return () => controller.abort();
  }, []);

  const assets = release ? pickAssets(release.assets, platform) : [];
  const cliAssets = release ? pickCliAssets(release.assets) : [];

  async function copyQuarantine() {
    try {
      await navigator.clipboard.writeText(
        "xattr -dr com.apple.quarantine /Applications/nomanga.app",
      );
      setCopiedMac(true);
      setTimeout(() => setCopiedMac(false), 1600);
    } catch {
      // Clipboard unavailable; user can copy from the code block below.
    }
  }

  return (
    <div className="panel my-6 overflow-hidden">
      <div className="flex flex-wrap items-center justify-between gap-3 border-line border-b px-4 py-3">
        <div className="flex flex-wrap gap-1.5" role="tablist">
          {(["windows", "macos", "linux"] as const).map((os) => (
            <button
              aria-selected={platform === os}
              className={`border px-3 py-1 font-mono text-xs transition-colors ${
                platform === os
                  ? "border-ink bg-foreground text-background"
                  : "border-ink/30 bg-background text-muted hover:border-ink hover:text-foreground"
              }`}
              key={os}
              onClick={() => setPlatform(os)}
              role="tab"
              type="button"
            >
              {LABELS[os]}
            </button>
          ))}
        </div>
        <span className="font-mono text-muted text-xs">
          {release ? (
            <>
              Latest:{" "}
              <strong className="text-foreground">{release.tag_name}</strong>
            </>
          ) : status === "loading" ? (
            "Checking GitHub Releases…"
          ) : (
            "Prebuilt bundles"
          )}
        </span>
      </div>

      <div className="space-y-4 px-4 py-5">
        {assets.length > 0 ? (
          <div className="flex flex-col items-start gap-2.5">
            {assets.map((asset, index) => (
              <a
                className={
                  index === 0
                    ? "btn-ink inline-flex items-center gap-2 px-4 py-2 font-medium text-sm"
                    : "btn-paper inline-flex items-center gap-2 px-4 py-2 text-sm"
                }
                href={asset.browser_download_url}
                key={asset.name}
                rel="noreferrer"
              >
                <span>{asset.name}</span>
                <span className="font-mono text-xs opacity-75">
                  {formatSize(asset.size)}
                </span>
              </a>
            ))}
          </div>
        ) : (
          <div className="flex flex-col items-start gap-3">
            <p className="text-muted text-sm">
              {status === "loading"
                ? `Looking up ${LABELS[platform]} installers…`
                : `Download the latest ${LABELS[platform]} build from GitHub Releases.`}
            </p>
            <a
              className="btn-ink inline-flex items-center px-4 py-2 font-medium text-sm"
              href={release?.html_url ?? RELEASES_URL}
              rel="noreferrer"
            >
              Open GitHub Releases
            </a>
          </div>
        )}

        {platform === "windows" ? (
          <p className="text-muted text-xs leading-5">
            Unsigned builds: Windows SmartScreen may show a dismissible warning
            on first run. The NSIS installer uses{" "}
            <code className="bg-background px-1 py-0.5 font-mono text-[0.85em] text-foreground">
              currentUser
            </code>{" "}
            mode and requires no administrator privileges.
          </p>
        ) : null}

        {platform === "macos" ? (
          <div className="space-y-2 text-muted text-xs leading-5">
            <p>
              Unsigned universal DMG: Gatekeeper blocks opening unnotarized apps
              on double-click. Right-click → Open, or clear quarantine:
            </p>
            <div className="flex flex-wrap items-center justify-between gap-2 border border-ink/35 bg-background px-3 py-2 font-mono text-[0.76rem] text-foreground">
              <code>
                xattr -dr com.apple.quarantine /Applications/nomanga.app
              </code>
              <button
                className="border border-ink/35 px-2 py-0.5 font-mono text-muted text-xs transition-colors hover:border-ink hover:text-foreground"
                onClick={copyQuarantine}
                type="button"
              >
                {copiedMac ? "Copied" : "Copy"}
              </button>
            </div>
          </div>
        ) : null}

        {platform === "linux" ? (
          <p className="text-muted text-xs leading-5">
            Provides{" "}
            <code className="bg-background px-1 py-0.5 font-mono text-[0.85em] text-foreground">
              .deb
            </code>{" "}
            (Debian/Ubuntu),{" "}
            <code className="bg-background px-1 py-0.5 font-mono text-[0.85em] text-foreground">
              .rpm
            </code>{" "}
            (Fedora), and{" "}
            <code className="bg-background px-1 py-0.5 font-mono text-[0.85em] text-foreground">
              .AppImage
            </code>{" "}
            (glibc 2.39+ / Ubuntu 24.04+). On NixOS, add{" "}
            <code className="bg-background px-1 py-0.5 font-mono text-[0.85em] text-foreground">
              github:notreallyuri/nomanga
            </code>{" "}
            to your flake inputs or run the AppImage via{" "}
            <code className="bg-background px-1 py-0.5 font-mono text-[0.85em] text-foreground">
              appimage-run
            </code>
            ; on Arch Linux, use{" "}
            <code className="bg-background px-1 py-0.5 font-mono text-[0.85em] text-foreground">
              packaging/arch/PKGBUILD
            </code>
            .
          </p>
        ) : null}

        {cliAssets.length > 0 ? (
          <div className="border-line border-t pt-3">
            <p className="mb-2 font-mono text-muted text-xs italic">
              nomanga-cli binaries
            </p>
            <div className="flex flex-wrap gap-2">
              {cliAssets.map((asset) => (
                <a
                  className="border border-ink/35 bg-background px-2.5 py-1 font-mono text-xs text-foreground transition-colors hover:border-ink"
                  href={asset.browser_download_url}
                  key={asset.name}
                  rel="noreferrer"
                >
                  {asset.name}
                </a>
              ))}
            </div>
          </div>
        ) : null}
      </div>
    </div>
  );
}
