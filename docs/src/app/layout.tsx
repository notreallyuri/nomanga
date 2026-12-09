import "@fontsource/maple-mono/400.css";
import "@fontsource/maple-mono/400-italic.css";
import "@fontsource/maple-mono/500.css";
import "@fontsource/maple-mono/500-italic.css";
import "@fontsource/maple-mono/600.css";
import type { Metadata } from "next";
import { Figtree, Shantell_Sans } from "next/font/google";
import "./globals.css";

const figtree = Figtree({
  variable: "--font-figtree",
  subsets: ["latin"],
});

const shantell = Shantell_Sans({
  variable: "--font-shantell",
  subsets: ["latin"],
  weight: ["400", "500", "600", "700"],
  style: ["normal", "italic"],
});

export const metadata: Metadata = {
  title: {
    default: "nomanga",
    template: "%s — nomanga",
  },
  description:
    "A cross-platform manga reader with sandboxed WebAssembly extensions.",
};

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html
      lang="en"
      className={`${figtree.variable} ${shantell.variable} h-full antialiased`}
    >
      <body className="flex min-h-full flex-col">{children}</body>
    </html>
  );
}
