"use client";

import { useEffect, useState } from "react";

type SourceSummary = {
  id: string;
  name: string;
  language: string;
  nsfw: boolean;
};

type RemoteIndex = {
  extensions: Array<{
    info: { version: string };
    sources: SourceSummary[];
  }>;
};

type Pack = {
  id: string;
  name: string;
  description: string;
  repoUrl: string;
  indexUrl: string;
  fallbackSources: string[];
  nsfw?: boolean;
};

const MAIN_PACK: Pack = {
  id: "mainpack",
  name: "nomanga-extension-mainpack",
  description: "General-audience extension pack maintained alongside nomanga.",
  repoUrl: "https://github.com/notreallyuri/nomanga-extension-mainpack",
  indexUrl:
    "https://notreallyuri.github.io/nomanga-extension-mainpack/index.min.json",
  fallbackSources: [
    "WeebCentral",
    "MangaDex",
    "MangaPill",
    "NatoManga",
    "WEBTOON",
  ],
};

const NSFW_PACK: Pack = {
  id: "nsfw",
  name: "nomanga-extension-nsfw",
  description:
    "Separate adult-only repository so general users never see 18+ listings unless they explicitly add it.",
  repoUrl: "https://github.com/notreallyuri/nomanga-extension-nsfw",
  indexUrl:
    "https://notreallyuri.github.io/nomanga-extension-nsfw/index.min.json",
  fallbackSources: ["nHentai", "Hitomi.la", "MadaraDex", "E-Hentai"],
  nsfw: true,
};

function PackCard({ pack, active }: { pack: Pack; active: boolean }) {
  const [sources, setSources] = useState<SourceSummary[] | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!active) return;
    const controller = new AbortController();

    fetch(pack.indexUrl, { signal: controller.signal })
      .then((res) => (res.ok ? (res.json() as Promise<RemoteIndex>) : null))
      .then((data) => {
        if (!data) return;
        const list = data.extensions.flatMap((ext) => ext.sources);
        if (list.length > 0) setSources(list);
      })
      .catch(() => {
        // Keep static source badges if offline or blocked.
      });

    return () => controller.abort();
  }, [active, pack.indexUrl]);

  async function copyUrl() {
    try {
      await navigator.clipboard.writeText(pack.indexUrl);
      setCopied(true);
      setTimeout(() => setCopied(false), 1600);
    } catch {
      // Clipboard unavailable.
    }
  }

  const deepLink = `nomanga://add-repo?url=${encodeURIComponent(pack.indexUrl)}`;

  return (
    <div className="panel space-y-4 p-4 sm:p-5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h3 className="font-medium text-base text-foreground tracking-tight">
            <a
              className="underline decoration-ink/35 underline-offset-4 transition-colors hover:decoration-accent"
              href={pack.repoUrl}
              rel="noreferrer"
            >
              {pack.name}
            </a>
          </h3>
          <p className="mt-1 text-muted text-sm">{pack.description}</p>
        </div>
        {pack.nsfw ? (
          <span className="border border-accent/60 bg-background px-2 py-0.5 font-mono text-accent text-xs">
            18+
          </span>
        ) : null}
      </div>

      <div className="flex flex-wrap gap-1.5">
        {sources
          ? sources.map((source) => (
              <span
                className="border border-line bg-background px-2 py-0.5 font-mono text-xs text-foreground"
                key={source.id}
              >
                {source.name}
                <span className="ml-1 text-muted">({source.language})</span>
              </span>
            ))
          : pack.fallbackSources.map((name) => (
              <span
                className="border border-line bg-background px-2 py-0.5 font-mono text-xs text-foreground"
                key={name}
              >
                {name}
              </span>
            ))}
      </div>

      <div className="border border-line bg-background px-3 py-2 font-mono text-muted text-xs break-all">
        {pack.indexUrl}
      </div>

      <div className="flex flex-wrap items-center gap-3">
        <a
          className="btn-ink inline-flex items-center px-3.5 py-2 font-medium text-xs"
          href={deepLink}
        >
          Open in nomanga
        </a>
        <button
          className="btn-paper inline-flex items-center px-3.5 py-2 text-xs"
          onClick={copyUrl}
          type="button"
        >
          {copied ? "Copied URL" : "Copy index URL"}
        </button>
      </div>
    </div>
  );
}

export function RepoCards() {
  const [nsfwOpen, setNsfwOpen] = useState(false);

  return (
    <div className="my-6 space-y-5">
      <PackCard active={true} pack={MAIN_PACK} />

      <details
        className="border border-ink/40 bg-faint/40 p-4"
        onToggle={(event) => setNsfwOpen(event.currentTarget.open)}
      >
        <summary className="cursor-pointer font-mono text-muted text-xs italic transition-colors hover:text-foreground">
          Adult sources repository (18+, separate opt-in)
        </summary>
        <div className="mt-4">
          <PackCard active={nsfwOpen} pack={NSFW_PACK} />
        </div>
      </details>
    </div>
  );
}
