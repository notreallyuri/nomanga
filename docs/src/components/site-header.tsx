"use client";

import Link from "next/link";
import { type ReactNode, useEffect, useState } from "react";
import { Search } from "@/components/search";
import { SketchMark } from "@/components/sketch";

export function SiteHeader({
  width = "max-w-7xl",
  leading,
}: {
  width?: string;
  leading?: ReactNode;
}) {
  const [lifted, setLifted] = useState(false);

  useEffect(() => {
    const onScroll = () => setLifted(window.scrollY > 4);
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  }, []);

  return (
    <header
      className={`sticky top-0 z-20 border-b transition-colors duration-200 ${
        lifted
          ? "border-line bg-background/85 backdrop-blur"
          : "border-transparent bg-transparent"
      }`}
    >
      <div
        className={`mx-auto flex w-full items-center justify-between px-6 py-4 ${width}`}
      >
        <span className="flex items-center gap-2.5">
          {leading}
          <Link
            className="flex items-center gap-2 font-display text-base tracking-tight transition-opacity hover:opacity-80"
            href="/"
          >
            <SketchMark className="h-5 w-5" />
            <span>nomanga</span>
          </Link>
        </span>
        <nav className="flex items-center gap-4 text-muted text-sm sm:gap-5">
          <Search />
          <Link
            className="transition-colors hover:text-foreground"
            href="/docs"
          >
            Docs
          </Link>
          <Link
            className="hidden transition-colors hover:text-foreground sm:inline"
            href="/docs/extensions"
          >
            Extensions
          </Link>
          <Link
            className="hidden transition-colors hover:text-foreground sm:inline"
            href="/docs/install"
          >
            Install
          </Link>
          <a
            className="transition-colors hover:text-foreground"
            href="https://github.com/notreallyuri/nomanga"
            rel="noreferrer"
          >
            GitHub
          </a>
        </nav>
      </div>
    </header>
  );
}
