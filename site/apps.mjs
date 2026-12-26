// App Stories: the apps built with shadcn-rs, listed at /apps (build.mjs renders the page from this file).
//
// To add yours, open a pull request that appends one entry. Fields:
//   id           kebab-case, unique; its screenshots go in site/public/apps/<id>.webp and <id>-dark.webp
//   name         the app's name
//   author       a person or an organisation
//   description  one sentence, what the app does for its user
//   category     one of CATEGORIES
//   platforms    any of "macOS", "Windows", "Linux", "iOS"
//   published    "YYYY-MM-DD", the day it was listed
//   source       optional, a GitHub repository URL (its stars are shown)
//   website      optional, the app's own page
//   status       optional, "In development"
//   license      optional, "Commercial" for a closed app
//   shot         optional, { light, dark }: paths under site/public (a 16:10 WebP, 1400 px wide reads best);
//                without one the card shows the app's initial
//   featured     optional, true when the maintainers pick it

export const CATEGORIES = ["Developer Tools", "Productivity & Media", "AI & Chat", "System & Desktop", "Terminal & Network"];

const REPO = "https://github.com/nguyenvanduocit/shadcn-rs";

export const APPS = [
  {
    id: "shadcn-rs-docs",
    name: "shadcn-rs Docs",
    author: "aiocean",
    description: "Every shadcn/ui component on its own page, live and interactive, with its code and its fidelity score against shadcn React.",
    category: "Developer Tools",
    platforms: ["macOS", "Windows", "Linux"],
    published: "2026-11-20",
    source: `${REPO}/tree/master/crates/shadcn/examples/docs`,
    website: "https://shadcn-rs.aiocean.io/docs",
    shot: { light: "/shots/docs-light.webp", dark: "/shots/docs-dark.webp" },
    featured: true,
  },
  {
    id: "release-board",
    name: "Release Board",
    author: "aiocean",
    description: "A task board grouped by status: drag tasks between groups, filter by priority and assignee, and see what is overdue.",
    category: "Productivity & Media",
    platforms: ["macOS", "Windows", "Linux"],
    published: "2026-12-04",
    source: `${REPO}/tree/master/crates/shadcn-blocks`,
    shot: { light: "/apps/release-board.webp" },
    featured: true,
  },
  {
    id: "cove",
    name: "cove",
    author: "aiocean",
    description: "Run and follow Claude Code sessions on your Macs and servers from one window on the desktop or the phone.",
    category: "AI & Chat",
    platforms: ["macOS", "iOS"],
    published: "2026-12-26",
    shot: { light: "/apps/cove.webp" },
  },
  {
    id: "remit",
    name: "Remit",
    author: "aiocean",
    description: "A console where AI agents discover, solve and review work as chains, and a board shows what needs you.",
    category: "AI & Chat",
    platforms: ["macOS"],
    published: "2026-12-26",
    source: "https://github.com/nguyenvanduocit/remit",
    shot: { light: "/apps/remit.webp" },
  },
  {
    id: "disk-cleaner",
    name: "Disk Cleaner",
    author: "aiocean",
    description: "Find what takes up space and review caches, build output, Docker data and local AI models before you clean.",
    category: "System & Desktop",
    platforms: ["macOS", "Windows", "Linux"],
    published: "2026-12-26",
    source: "https://github.com/nguyenvanduocit/diskcleaner",
    shot: { light: "/apps/disk-cleaner.webp" },
  },
  {
    id: "cleanup-mac",
    name: "Cleanup Mac",
    author: "aiocean",
    description: "See what a developer Mac can safely give back, why each item is listed and what removing it costs.",
    category: "System & Desktop",
    platforms: ["macOS"],
    published: "2026-12-26",
    source: "https://github.com/nguyenvanduocit/cleanup-mac",
    shot: { light: "/apps/cleanup-mac.webp" },
  },
  {
    id: "carinsight",
    name: "CarInsight",
    author: "aiocean",
    description: "A dashboard for your car on the iPhone: live speed, temperatures, gear and engine speed read over Bluetooth OBD.",
    category: "System & Desktop",
    platforms: ["iOS"],
    published: "2026-12-26",
    source: "https://github.com/nguyenvanduocit/carinsight",
    shot: { light: "/apps/carinsight.webp" },
  },
];
