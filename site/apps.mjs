// App Stories: the apps built with shadcn-rs, listed at /apps (build.mjs renders the page from this file).
//
// To add yours, open a pull request that appends one entry. Fields:
//   id           kebab-case, unique; its screenshots go in site/public/apps/<id>.webp and <id>-dark.webp
//   name         the app's name
//   author       a person or an organisation
//   description  one sentence, what the app does for its user
//   category     one of CATEGORIES
//   platforms    any of "macOS", "Windows", "Linux"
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
    id: "chatcn-gallery",
    name: "chatcn Gallery",
    author: "aiocean",
    description: "The chatcn.dev elements for AI apps (messages, tools, agents, commerce and safety) by category, with ⌘K search and ten theme presets.",
    category: "AI & Chat",
    platforms: ["macOS", "Windows", "Linux"],
    published: "2026-12-03",
    source: `${REPO}/tree/master/crates/chatcn`,
    status: "In development",
    featured: true,
  },
];
