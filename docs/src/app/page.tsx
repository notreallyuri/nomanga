import Image from "next/image";
import Link from "next/link";
import type { ReactNode } from "react";
import { ScreenGallery } from "@/components/screen-gallery";
import { SiteHeader } from "@/components/site-header";
import {
  CornerTicks,
  SketchDivider,
  SketchUnderline,
} from "@/components/sketch";
import libraryScreen from "@/screens/library.webp";
import readerScreen from "@/screens/reader.webp";

type Feature = {
  title: string;
  body: string;
  icon: ReactNode;
};

const features: Feature[] = [
  {
    title: "No ads",
    body: "Nothing injected, no accounts, no tracking. Your library and reading history stay local.",
    icon: (
      <svg
        aria-hidden="true"
        className="h-4 w-4"
        fill="none"
        viewBox="0 0 20 20"
      >
        <path
          d="M10 2.5L16.5 5.2V9.8C16.5 13.7 13.7 16.9 10 17.8C6.3 16.9 3.5 13.7 3.5 9.8V5.2L10 2.5Z"
          stroke="currentColor"
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth="1.6"
        />
        <path
          d="M7.3 10.2L9.2 12.1L13.1 8.1"
          stroke="currentColor"
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth="1.6"
        />
      </svg>
    ),
  },
  {
    title: "Bring your own sources",
    body: "Add extension repositories with a URL or deep link. Before installing anything, the app shows which websites a source can talk to.",
    icon: (
      <svg
        aria-hidden="true"
        className="h-4 w-4"
        fill="none"
        viewBox="0 0 20 20"
      >
        <rect
          x="3"
          y="3"
          width="6"
          height="6"
          rx="1"
          stroke="currentColor"
          strokeWidth="1.6"
        />
        <rect
          x="11"
          y="3"
          width="6"
          height="6"
          rx="1"
          stroke="currentColor"
          strokeWidth="1.6"
        />
        <rect
          x="3"
          y="11"
          width="6"
          height="6"
          rx="1"
          stroke="currentColor"
          strokeWidth="1.6"
        />
        <path
          d="M14 11V17M11 14H17"
          stroke="currentColor"
          strokeLinecap="round"
          strokeWidth="1.6"
        />
      </svg>
    ),
  },
  {
    title: "Every layout",
    body: "Single page, double-page spreads, or vertical scroll for webtoons. Override defaults for a whole source or one series.",
    icon: (
      <svg
        aria-hidden="true"
        className="h-4 w-4"
        fill="none"
        viewBox="0 0 20 20"
      >
        <path
          d="M3 4.5C3 3.9 3.4 3.5 4 3.5H9.2C9.6 3.5 10 3.9 10 4.3V16.2C9.2 15.6 8.2 15.3 7 15.3H4C3.4 15.3 3 14.9 3 14.3V4.5Z"
          stroke="currentColor"
          strokeLinejoin="round"
          strokeWidth="1.6"
        />
        <path
          d="M17 4.5C17 3.9 16.6 3.5 16 3.5H10.8C10.4 3.5 10 3.9 10 4.3V16.2C10.8 15.6 11.8 15.3 13 15.3H16C16.6 15.3 17 14.9 17 14.3V4.5Z"
          stroke="currentColor"
          strokeLinejoin="round"
          strokeWidth="1.6"
        />
      </svg>
    ),
  },
  {
    title: "Offline reading",
    body: "Queue chapters to download in the background, pause or cancel whenever, and read without internet.",
    icon: (
      <svg
        aria-hidden="true"
        className="h-4 w-4"
        fill="none"
        viewBox="0 0 20 20"
      >
        <path
          d="M10 3.2V12.2M10 12.2L6.6 8.9M10 12.2L13.4 8.9"
          stroke="currentColor"
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth="1.6"
        />
        <path
          d="M3.5 13.5V15.5C3.5 16.1 3.9 16.5 4.5 16.5H15.5C16.1 16.5 16.5 16.1 16.5 15.5V13.5"
          stroke="currentColor"
          strokeLinecap="round"
          strokeWidth="1.6"
        />
      </svg>
    ),
  },
  {
    title: "Custom shelves",
    body: "Sort manga into your own categories with colors, icons, private shelves, and an optional password lock.",
    icon: (
      <svg
        aria-hidden="true"
        className="h-4 w-4"
        fill="none"
        viewBox="0 0 20 20"
      >
        <rect
          x="4.2"
          y="8.8"
          width="11.6"
          height="8"
          rx="1.5"
          stroke="currentColor"
          strokeWidth="1.6"
        />
        <path
          d="M6.8 8.8V6.3C6.8 4.5 8.2 3.2 10 3.2C11.8 3.2 13.2 4.5 13.2 6.3V8.8"
          stroke="currentColor"
          strokeLinecap="round"
          strokeWidth="1.6"
        />
      </svg>
    ),
  },
  {
    title: "Easy backups",
    body: "Save a snapshot file anytime, or sync your reading progress across desktop machines through a shared folder.",
    icon: (
      <svg
        aria-hidden="true"
        className="h-4 w-4"
        fill="none"
        viewBox="0 0 20 20"
      >
        <path
          d="M4.5 9.2C5.2 6.2 7.8 4.2 11 4.5C13.1 4.7 14.9 6 15.7 7.8M15.8 4.5V8H12.3"
          stroke="currentColor"
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth="1.6"
        />
        <path
          d="M15.5 10.8C14.8 13.8 12.2 15.8 9 15.5C6.9 15.3 5.1 14 4.3 12.2M4.2 15.5V12H7.7"
          stroke="currentColor"
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth="1.6"
        />
      </svg>
    ),
  },
];

const quickLinks = [
  {
    title: "Download",
    body: "Prebuilt bundles for Windows, macOS, and Linux (.deb, .rpm, AppImage), plus NixOS and Arch notes.",
    href: "/docs/install",
    action: "install →",
  },
  {
    title: "Extensions",
    body: "Add extension repositories, load local .wasm files, and inspect allowed hosts.",
    href: "/docs/extensions",
    action: "install guide →",
  },
  {
    title: "Guides",
    body: "Shelves, category locks, reader settings, downloads, and folder sync.",
    href: "/docs/library",
    action: "open guides →",
  },
  {
    title: "Make a source",
    body: "Missing a site you read on? Write an extension or host a small pack yourself.",
    href: "/docs/writing-a-source",
    action: "write a source →",
  },
];

export default function Home() {
  return (
    <div className="relative">
      <div className="-z-10 pointer-events-none absolute inset-x-0 top-0 h-[34rem] bg-tone" />
      <SiteHeader width="max-w-5xl" />
      <div className="mx-auto w-full max-w-5xl px-6">
        <main>
          <section className="py-16 sm:py-20">
            <h1 className="font-display font-semibold text-4xl tracking-tight sm:text-5xl">
              nomanga
            </h1>
            <SketchUnderline className="mt-2 h-3 w-40 text-accent" />
            <div className="mt-6 max-w-2xl space-y-4 text-base/7 text-muted sm:text-lg/8">
              <p>
                A desktop manga reader for Windows, macOS, and Linux. No ads, no
                accounts, and no built-in sites — you add the sources you want,
                save chapters for offline reading, and keep your library on your
                own machine.
              </p>
            </div>
            <div className="mt-8 flex flex-wrap items-center gap-4">
              <Link
                className="btn-ink px-5 py-2.5 font-medium text-sm"
                href="/docs/install"
              >
                Download
              </Link>
              <Link
                className="btn-paper px-5 py-2.5 text-sm"
                href="/docs/extensions"
              >
                Extensions
              </Link>
              <Link
                className="px-2 py-2 font-mono text-muted text-xs italic transition-colors hover:text-foreground"
                href="/docs"
              >
                read the docs →
              </Link>
            </div>

            <figure className="relative mt-14">
              <CornerTicks />
              <div className="panel overflow-hidden">
                <Image
                  alt="The nomanga library screen showing saved manga covers and unread badges"
                  className="w-full"
                  priority
                  src={libraryScreen}
                />
              </div>
              <figcaption className="mt-3 font-display text-muted text-sm italic">
                The library, with unread counts, filters, and custom shelves.
              </figcaption>
            </figure>
          </section>

          <SketchDivider />

          <section className="py-16 sm:py-20">
            <h2 className="max-w-2xl text-balance font-display font-semibold text-2xl tracking-tight sm:text-3xl">
              What it does
            </h2>
            <div className="mt-8 grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
              {features.map((feature) => (
                <div
                  className="panel flex flex-col gap-3 p-5"
                  key={feature.title}
                >
                  <div className="flex items-center gap-3">
                    <span className="flex h-8 w-8 shrink-0 items-center justify-center border border-ink/50 bg-background text-accent shadow-[2px_2px_0_var(--panel-shadow)]">
                      {feature.icon}
                    </span>
                    <h3 className="font-display font-medium text-base text-foreground tracking-tight">
                      {feature.title}
                    </h3>
                  </div>
                  <p className="text-muted text-sm/6">{feature.body}</p>
                </div>
              ))}
            </div>
          </section>

          <SketchDivider />

          <section className="py-16 sm:py-20">
            <h2 className="max-w-2xl text-balance font-display font-semibold text-2xl tracking-tight sm:text-3xl">
              The reader
            </h2>
            <p className="mt-4 max-w-2xl text-base/7 text-muted">
              Resumes on the exact page you left off, loads the next chapter
              ahead of time, and keeps controls out of the way while you read.
            </p>
            <figure className="relative mt-10">
              <CornerTicks />
              <div className="panel overflow-hidden">
                <Image
                  alt="The nomanga reader showing a manga page with minimal overlay controls"
                  className="w-full"
                  src={readerScreen}
                />
              </div>
              <figcaption className="mt-3 font-display text-muted text-sm italic">
                Full-bleed reading with per-series layout overrides and minimal
                overlay controls.
              </figcaption>
            </figure>
          </section>

          <SketchDivider />

          <section className="py-16 sm:py-20">
            <h2 className="max-w-2xl text-balance font-display font-semibold text-2xl tracking-tight sm:text-3xl">
              Around the app
            </h2>
            <p className="mt-4 max-w-2xl text-base/7 text-muted">
              Resume from Home, browse installed sources, manage chapters per
              series, and tailor the interface theme to your taste.
            </p>
            <ScreenGallery />
          </section>

          <SketchDivider />

          <section className="py-16 sm:py-20">
            <h2 className="max-w-xl text-balance font-display font-semibold text-2xl tracking-tight sm:text-3xl">
              Docs & links
            </h2>
            <div className="mt-8 grid gap-5 sm:grid-cols-2">
              {quickLinks.map((card) => (
                <Link
                  className="panel group flex flex-col justify-between gap-4 p-5 transition-transform duration-150 hover:-translate-x-0.5 hover:-translate-y-0.5"
                  href={card.href}
                  key={card.href}
                >
                  <div>
                    <h3 className="font-display font-medium text-lg text-foreground tracking-tight">
                      {card.title}
                    </h3>
                    <p className="mt-2 text-muted text-sm/6">{card.body}</p>
                  </div>
                  <span className="font-mono text-foreground text-xs italic transition-colors group-hover:text-accent">
                    {card.action}
                  </span>
                </Link>
              ))}
            </div>
          </section>
        </main>

        <footer className="flex flex-wrap items-center justify-between gap-4 border-line border-t py-10 text-muted text-sm">
          <span>
            Apache-2.0 ·{" "}
            <a
              className="underline decoration-ink/35 underline-offset-4 transition-colors hover:text-foreground hover:decoration-accent"
              href="https://github.com/notreallyuri/nomanga"
              rel="noreferrer"
            >
              GitHub
            </a>
          </span>
          <span className="font-mono text-xs">v0.1.0</span>
        </footer>
      </div>
    </div>
  );
}
