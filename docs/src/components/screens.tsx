import Image, { type StaticImageData } from "next/image";
import homeScreen from "@/screens/home.webp";
import mangaScreen from "@/screens/manga.webp";
import readerScreen from "@/screens/reader.webp";

type ScreenKey = "home" | "manga" | "reader";

const PREVIEWS: Record<
  ScreenKey,
  {
    src: StaticImageData;
    alt: string;
    caption: string;
  }
> = {
  home: {
    src: homeScreen,
    alt: "The nomanga Home screen showing Continue reading, Updates, and Recently added",
    caption: "Home view with Continue reading, updates, and recently added.",
  },
  manga: {
    src: mangaScreen,
    alt: "A nomanga series detail page showing chapters, download buttons, and reader settings",
    caption:
      "Series detail page with chapter filters, download actions, and per-series reader settings.",
  },
  reader: {
    src: readerScreen,
    alt: "The nomanga reader showing a manga page with minimal overlay controls",
    caption:
      "Full-bleed reader with overlay navigation, layout overrides, and page indicator.",
  },
};

export function ScreenPreview({ screen }: { screen: ScreenKey }) {
  const item = PREVIEWS[screen];

  return (
    <figure className="my-6">
      <div className="panel overflow-hidden">
        <Image alt={item.alt} className="w-full" src={item.src} />
      </div>
      <figcaption className="mt-2.5 text-muted text-sm">
        {item.caption}
      </figcaption>
    </figure>
  );
}
