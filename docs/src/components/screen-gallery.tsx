"use client";

import Image, { type StaticImageData } from "next/image";
import { useId, useState } from "react";
import { CornerTicks } from "@/components/sketch";
import appearanceScreen from "@/screens/appearance.webp";
import browseScreen from "@/screens/browse.webp";
import homeScreen from "@/screens/home.webp";
import mangaScreen from "@/screens/manga.webp";

type ScreenItem = {
  id: string;
  label: string;
  alt: string;
  caption: string;
  src: StaticImageData;
};

const SCREENS: ScreenItem[] = [
  {
    id: "home",
    label: "Home",
    alt: "The nomanga Home screen showing Continue reading, Updates, and Recently added",
    caption:
      "Pick up where you left off with Continue reading, updates, and recently added series.",
    src: homeScreen,
  },
  {
    id: "browse",
    label: "Browse",
    alt: "The nomanga Browse feed showing Latest Updates and Hot Updates",
    caption: "Browse source feeds and filter results without ads or popups.",
    src: browseScreen,
  },
  {
    id: "manga",
    label: "Series",
    alt: "A nomanga series detail page showing chapters, download actions, and reader settings",
    caption:
      "Inspect chapters, queue offline downloads, and override reader settings per series.",
    src: mangaScreen,
  },
  {
    id: "appearance",
    label: "Appearance",
    alt: "The nomanga Settings Appearance modal showing themes, accent palettes, and cover options",
    caption:
      "Switch between light and dark modes, accent palettes, corner rounding, and cover styles.",
    src: appearanceScreen,
  },
];

export function ScreenGallery() {
  const [activeId, setActiveId] = useState<string>(SCREENS[0].id);
  const baseId = useId();
  const active = SCREENS.find((item) => item.id === activeId) ?? SCREENS[0];

  return (
    <div className="mt-8">
      <div
        aria-label="App screenshots"
        className="flex flex-wrap gap-1.5"
        role="tablist"
      >
        {SCREENS.map((screen) => {
          const isActive = screen.id === active.id;
          return (
            <button
              aria-controls={`${baseId}-panel`}
              aria-selected={isActive}
              className={`border px-3 py-1 font-mono text-xs transition-colors ${
                isActive
                  ? "border-ink bg-foreground text-background"
                  : "border-ink/30 bg-background text-muted hover:border-ink hover:text-foreground"
              }`}
              id={`${baseId}-tab-${screen.id}`}
              key={screen.id}
              onClick={() => setActiveId(screen.id)}
              role="tab"
              type="button"
            >
              {screen.label}
            </button>
          );
        })}
      </div>

      <div
        aria-labelledby={`${baseId}-tab-${active.id}`}
        id={`${baseId}-panel`}
        role="tabpanel"
      >
        <figure className="relative mt-6">
          <CornerTicks />
          <div className="panel overflow-hidden">
            <Image alt={active.alt} className="w-full" src={active.src} />
          </div>
          <figcaption className="mt-3 font-display text-muted text-sm italic">
            {active.caption}
          </figcaption>
        </figure>
      </div>
    </div>
  );
}
