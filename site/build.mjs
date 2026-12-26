// Builds the website into dist/: the landing page from public/, and the docs as shadcn-vue lays out its own
// (apps/v4/pages/docs at d1bf1b3): a sidebar of sections and components, the page, and "On This Page".
//
// What the pages say comes from the repository, never written here twice:
//   - the docs app's own data, `docs --export` (crates/shadcn/examples/docs/docs/export.rs): every page in the sidebar's
//     order, its title, lead and notes, each demo's code as the app's Code tab cuts it, and the last verdicts;
//   - each demo's interaction, an animated WebP motion.py cuts from its page's script (`docs --shots`);
//   - each other demo's preview, the still stills.py cuts from our own render of it (`docs --verdict <dir>`, and `--dark`);
//     where there is none, the frame the verdict judged (`<page>/<Demo>/ours.png` under target/shadcn-verdict/vega/all[-dark]);
//   - README.md, crates/shadcn/README.md and docs/adr/*.md, as Markdown.
//
//   uv run --with pillow python motion.py <shots> .cache/motion/<light|dark> <light|dark>   # first, for the motion
//   uv run --with pillow python stills.py <dir> .cache/stills/<light|dark> <light|dark>     # and the stills
//   bun build.mjs            # export, convert, render
//   bun build.mjs --no-cargo # reuse .cache/docs.json
//   bun build.mjs --require-demos # fail, leaving dist/ alone, when a demo has no score or picture: before a deploy

import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { Marked, Renderer } from "marked";
import { createHighlighter } from "shiki";
import { APPS, CATEGORIES } from "./apps.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..");
const dist = join(here, "dist");
const cache = join(here, ".cache");
const REPO = "https://github.com/nguyenvanduocit/shadcn-rs";
const BLOB = `${REPO}/blob/master`;
const VUE_REGISTRY = "https://github.com/unovue/shadcn-vue/tree/dev/apps/v4/registry/bases/reka";
// Where run.sh writes its runs: $CARGO_TARGET_DIR/shadcn-verdict, the repository's target/ when that is not set.
const verdicts = join(process.env.CARGO_TARGET_DIR ?? join(root, "target"), "shadcn-verdict");
const VERDICT = { light: join(verdicts, "vega/all"), dark: join(verdicts, "vega/all-dark") };

// --- Data -------------------------------------------------------------------------------------------------------

mkdirSync(cache, { recursive: true });
const exported = join(cache, "docs.json");
if (!process.argv.includes("--no-cargo")) {
  execFileSync("cargo", ["run", "-q", "--release", "-p", "shadcn", "--example", "docs", "--", "--export", exported], {
    cwd: root,
    stdio: "inherit",
  });
}
const docs = JSON.parse(readFileSync(exported, "utf8"));

const highlighter = await createHighlighter({
  themes: ["github-light", "github-dark"],
  langs: ["rust", "toml", "sh", "ts", "json", "vue", "html", "css"],
});
const highlight = (code, lang) =>
  highlighter.codeToHtml(code, {
    lang: highlighter.getLoadedLanguages().includes(lang) ? lang : "text",
    themes: { light: "github-light", dark: "github-dark" },
    defaultColor: false,
  });

const escape = (s) =>
  String(s).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
const slug = (s) =>
  String(s)
    .toLowerCase()
    .replace(/<[^>]+>/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");

// --- Markdown ---------------------------------------------------------------------------------------------------

/** Links between the repository's own Markdown files go to their pages here; anything else in the repo to GitHub. */
function link(href, from) {
  if (/^[a-z]+:/.test(href) || href.startsWith("#") || href.startsWith("/")) return href;
  const adr = href.match(/^(?:\.\.\/)*(?:docs\/adr\/)?(\d{4})-[^/]*\.md(#.*)?$/);
  if (adr) return `/docs/decisions/${adr[1]}${adr[2] ?? ""}`;
  return `${BLOB}/${join(dirname(from), href)}`;
}

function markdown(md, from) {
  const toc = [];
  const marked = new Marked({
    renderer: {
      heading({ tokens, depth }) {
        const html = this.parser.parseInline(tokens);
        const id = slug(html);
        if (depth === 2 || depth === 3) toc.push({ id, text: html.replace(/<[^>]+>/g, ""), depth });
        return `<h${depth} id="${id}">${html}</h${depth}>\n`;
      },
      code({ text, lang }) {
        return codeFigure(text, lang || "text");
      },
      link({ href, title, tokens }) {
        return `<a href="${escape(link(href, from))}"${title ? ` title="${escape(title)}"` : ""}>${this.parser.parseInline(tokens)}</a>`;
      },
      table(token) {
        return `<div class="prose-table">${Renderer.prototype.table.call(this, token)}</div>`;
      },
    },
  });
  return { html: marked.parse(intraDoc(md)), toc };
}
// Rustdoc's intra-doc links (`[`DialogState`]`) name an item the site has no page for: the code alone.
const intraDoc = (md) => (md ?? "").replace(/\[(`[^`]+`)\](?![(\[])/g, "$1");
const inline = (md) => new Marked().parseInline(intraDoc(md));

function codeFigure(code, lang) {
  return `<figure data-pretty-code-figure><button class="copy-button" data-slot="copy-button" aria-label="Copy">${ICON.copy}${ICON.check}</button>${highlight(code.replace(/\n$/, ""), lang)}<textarea hidden>${escape(code)}</textarea></figure>`;
}

/** A Markdown file split at its first H1: its title, its first paragraph (the description) and the rest. */
function article(path) {
  const md = readFileSync(join(root, path), "utf8");
  const [, title = "", rest = md] = md.match(/^#\s+(.*)\n([\s\S]*)$/) ?? [];
  const body = rest.trim();
  const [first, ...more] = body.split(/\n\n/);
  return { title, description: first.startsWith("#") ? "" : first.replace(/\n/g, " "), body: first.startsWith("#") ? body : more.join("\n\n") };
}

/** One `## heading` section of a Markdown file, without its heading. */
function section(path, heading) {
  const md = readFileSync(join(root, path), "utf8");
  const start = md.indexOf(`\n## ${heading}\n`);
  if (start < 0) throw new Error(`${path} has no "## ${heading}"`);
  const from = start + heading.length + 5;
  const end = md.indexOf("\n## ", from);
  return md.slice(from, end < 0 ? undefined : end).trim();
}

// --- Demo previews ----------------------------------------------------------------------------------------------

/** A PNG's size in pixels, from its IHDR. */
function pngSize(path) {
  const b = readFileSync(path);
  return { width: b.readUInt32BE(16), height: b.readUInt32BE(20) };
}

/** The sizes at 1× a script wrote next to its WebPs in .cache/<kind>/<mode>/<kind file>, by page and demo. */
const sizes = (kind, name) =>
  Object.fromEntries(
    ["light", "dark"].map((mode) => {
      const manifest = join(cache, kind, mode, name);
      return [mode, existsSync(manifest) ? JSON.parse(readFileSync(manifest, "utf8")) : {}];
    }),
  );
/** Each demo's interaction where its page's script drives one: motion.py's animated WebP. */
const MOTION = sizes("motion", "motion.json");
/** Each demo as our renderer draws it at rest: stills.py's WebP. */
const STILLS = sizes("stills", "stills.json");

/** The picture of a demo in `mode`: the animation of what its script does, else its still, both with their `size`, else
 *  `ours.png`, the frame the verdict judged. Nothing when none is there. */
function picture(page, file, mode) {
  const demo = file.replace(/\.vue$/, "");
  for (const [kind, manifest] of [["motion", MOTION], ["stills", STILLS]]) {
    const size = manifest[mode][page]?.[file];
    const src = join(cache, kind, mode, page, `${demo}.webp`);
    if (size && existsSync(src)) return { src, size, motion: kind === "motion" };
  }
  const src = join(VERDICT[mode], page, demo, "ours.png");
  return existsSync(src) ? { src } : undefined;
}

/** Each demo's preview, light and dark, under dist/demos/<page>/, with its size at 1×: its `picture`. */
function preview(page, file) {
  const demo = file.replace(/\.vue$/, "");
  const out = {};
  for (const mode of ["light", "dark"]) {
    const found = picture(page, file, mode);
    if (!found) continue;
    const { src, size, motion } = found;
    const name = `${demo}${motion ? ".motion" : ""}${mode === "dark" ? "-dark" : ""}.webp`;
    const target = join(dist, "demos", page, name);
    mkdirSync(dirname(target), { recursive: true });
    if (size) {
      cpSync(src, target);
      out[mode] = { src: `/demos/${page}/${name}`, width: size.width, height: size.height };
      continue;
    }
    const cached = join(cache, "demos", page, name);
    mkdirSync(dirname(cached), { recursive: true });
    if (!existsSync(cached) || statSync(cached).mtimeMs < statSync(src).mtimeMs) {
      execFileSync("cwebp", ["-quiet", "-q", "90", src, "-o", cached]);
    }
    cpSync(cached, target);
    const { width, height } = pngSize(src);
    out[mode] = { src: `/demos/${page}/${name}`, width: Math.round(width / 2), height: Math.round(height / 2) };
  }
  return out;
}

// Every demo the site should show, against what is here. The export lists only the demos the last verdict scored, none
// without its verdict.json, so what there should be comes from the verdict's per-demo floor, which is in the repository.
const FLOOR = "crates/shadcn/verdict/baseline/vega.tsv";
const listed = new Set(docs.pages.flatMap((p) => p.demos.map((d) => `${p.name}/${d.file}`)));
const expected = new Set([
  ...readFileSync(join(root, FLOOR), "utf8")
    .split("\n")
    .filter((l) => l && !l.startsWith("#"))
    .map((l) => l.split("\t").slice(0, 2).join("/")),
  ...listed,
]);
const gaps = [...expected].flatMap((key) => {
  const lacks = [
    ...(listed.has(key) ? [] : ["score"]),
    ...["light", "dark"].filter((mode) => !picture(...key.split("/"), mode)).map((mode) => `${mode} picture`),
  ];
  return lacks.length ? [`${key}: no ${lacks.join(", no ")}`] : [];
});
if (gaps.length) {
  const strict = process.argv.includes("--require-demos");
  const SHOWN = 10;
  console.error(`${strict ? "error" : "warning"}: ${gaps.length} of ${expected.size} demos are not whole:
${gaps.slice(0, SHOWN).map((g) => `  ${g}`).join("\n")}${gaps.length > SHOWN ? `\n  and ${gaps.length - SHOWN} more` : ""}
A demo without a score is not in ${exported}, so its page leaves it and its code out.
Read: the animations in ${join(cache, "motion")}, the stills in ${join(cache, "stills")}, and the verdict's results in
  ${VERDICT.light}
  ${VERDICT.dark}
The results are elsewhere? Set CARGO_TARGET_DIR to the directory that holds shadcn-verdict/, for the export too.
No scores? crates/shadcn/verdict/run.sh, and run.sh --dark, make them. No pictures? For each mode, in site/:
  cargo run --release -p shadcn --example docs -- --verdict <new directory> [--dark]
  uv run --with pillow python stills.py <that directory> .cache/stills/<light|dark> <light|dark>
To publish, in site/, with .cache/docs.json exported with that CARGO_TARGET_DIR:
  CARGO_TARGET_DIR=<directory> bun build.mjs --no-cargo --require-demos && wrangler deploy`);
  if (strict) process.exit(1);
}

/** The day each mode's scores were written, from their file: the previews are drawn by other code, on another day. */
const SCORED = Object.fromEntries(
  ["light", "dark"].map((mode) => {
    const file = join(VERDICT[mode], "verdict.json");
    const day = { day: "numeric", month: "long", year: "numeric" };
    return [mode, existsSync(file) ? statSync(file).mtime.toLocaleDateString("en-GB", day) : undefined];
  }),
);

// --- Navigation ---------------------------------------------------------------------------------------------------

const components = docs.pages.filter((p) => p.group === "Components");
const guides = docs.pages.filter((p) => p.group !== "Components");
const componentHref = (p) => `/docs/components/${p.name}`;
const adrs = readdirSync(join(root, "docs/adr"))
  .filter((f) => /^\d{4}-.*\.md$/.test(f))
  .sort()
  .map((f) => ({ file: `docs/adr/${f}`, number: f.slice(0, 4), ...article(`docs/adr/${f}`) }));

const SECTIONS = [
  { name: "Introduction", href: "/docs" },
  { name: "Components", href: "/docs/components" },
  { name: "Installation", href: "/docs/installation" },
  { name: "Theming", href: "/docs/theming" },
  { name: "Fidelity", href: "/docs/fidelity" },
  { name: "Porting", href: "/docs/porting" },
  { name: "Decisions", href: "/docs/decisions" },
];
const NAV = [
  { label: "Docs", href: "/docs" },
  { label: "Components", href: "/docs/components" },
  { label: "Theming", href: "/docs/theming" },
  { label: "Apps", href: "/apps" },
];

/** Every docs page in reading order, for previous / next. */
const ORDER = [
  ...SECTIONS.map((s) => ({ title: s.name, href: s.href })),
  ...guides.map((p) => ({ title: p.title, href: componentHref(p) })),
  ...components.map((p) => ({ title: p.title, href: componentHref(p) })),
  ...adrs.map((a) => ({ title: a.title, href: `/docs/decisions/${a.number}` })),
];

// --- Layout -------------------------------------------------------------------------------------------------------

const ICON = {
  logo: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83z"/><path d="M2 12a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 12"/><path d="M2 17a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 17"/></svg>`,
  github: `<svg viewBox="0 0 438.549 438.549"><path fill="currentColor" d="${readFileSync(join(here, "github-path.txt"), "utf8").trim()}"/></svg>`,
  globe: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/></svg>`,
  star: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z"/></svg>`,
  mode: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path stroke="none" d="M0 0h24v24H0z" fill="none"/><path d="M12 12m-9 0a9 9 0 1 0 18 0a9 9 0 1 0 -18 0"/><path d="M12 3l0 18"/><path d="M12 9l4.65 -4.65"/><path d="M12 14.3l7.37 -7.37"/><path d="M12 19.6l8.85 -8.85"/></svg>`,
  terminal: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19h8"/><path d="m4 17 6-6-6-6"/></svg>`,
  copy: `<svg class="i-copy" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>`,
  check: `<svg class="i-check" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5"/></svg>`,
  left: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12l14 0"/><path d="M5 12l6 6"/><path d="M5 12l6 -6"/></svg>`,
  right: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12l14 0"/><path d="M13 18l6 -6"/><path d="M13 6l6 6"/></svg>`,
  external: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M17 7l-10 10"/><path d="M8 7l9 0l0 9"/></svg>`,
  menu: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 8h16"/><path d="M4 16h16"/></svg>`,
  search: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>`,
  pass: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="m9 12 2 2 4-4"/></svg>`,
  file: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/></svg>`,
};

function header(path) {
  // The most specific item that holds the page is the active one: Components on a component's page, not Docs too.
  const holds = (href) => path === href || path.startsWith(`${href}/`);
  const best = NAV.filter((n) => holds(n.href)).sort((a, b) => b.href.length - a.href.length)[0]?.href;
  const active = (href) => (href === best ? " data-active" : "");
  return `<header class="site-header">
    <div class="container-wrapper px-6">
      <div class="header-row">
        <button class="btn btn-ghost btn-icon mobile-menu-trigger" id="mobile-menu" aria-label="Menu">${ICON.menu}</button>
        <nav class="main-nav">
          <a class="btn btn-ghost btn-icon logo" href="/" aria-label="shadcn-rs">${ICON.logo}</a>
          ${NAV.map((n) => `<a class="btn btn-ghost btn-sm"${active(n.href)} href="${n.href}">${n.label}</a>`).join("\n          ")}
        </nav>
        <div class="header-actions">
          <button class="search-trigger" id="search" type="button">
            <span class="search-long">Search documentation...</span><span class="search-short">Search...</span>
            <kbd class="kbd-group"><kbd>⌘</kbd><kbd>K</kbd></kbd>
          </button>
          <span class="separator hide-md"></span>
          <a class="btn btn-ghost btn-sm github" href="${REPO}" target="_blank" rel="noreferrer">${ICON.github}<span class="stars" id="stars"></span></a>
          <span class="separator"></span>
          <button class="btn btn-ghost btn-icon" id="mode" title="Toggle theme">${ICON.mode}<span class="sr-only">Toggle theme</span></button>
          <span class="separator hide-sm"></span>
          <a class="btn btn-primary btn-sm btn-31 hide-sm" href="/docs/installation">${ICON.terminal} Install</a>
        </div>
      </div>
    </div>
  </header>`;
}

const FOOTER = `<footer class="site-footer">
    <div class="container-wrapper px-4">
      <div class="footer-row">
        <div class="footer-text">
          Every component on this site was rendered by shadcn-rs, not by a browser. Built by
          <a href="https://aiocean.io" target="_blank" rel="noreferrer">aiocean</a>. The source code is available on
          <a href="${REPO}" target="_blank" rel="noreferrer">GitHub</a>.
        </div>
      </div>
    </div>
  </footer>`;

function head(title, description) {
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escape(title)} - shadcn-rs</title>
<meta name="description" content="${escape(description)}">
<meta property="og:title" content="${escape(title)}">
<meta property="og:description" content="${escape(description)}">
<meta property="og:image" content="https://shadcn-rs.aiocean.io/shots/docs-light.webp">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
<link rel="preload" href="/fonts/Geist.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="/style.css">
<script>
  (() => {
    const saved = localStorage.getItem("theme");
    const dark = saved ? saved === "dark" : matchMedia("(prefers-color-scheme: dark)").matches;
    document.documentElement.classList.add(dark ? "dark" : "light");
  })();
</script>
</head>`;
}

function sidebar(path) {
  const item = (title, href, active) =>
    `<li><a class="sidebar-button"${active ? " data-active" : ""} href="${href}">${escape(title)}</a></li>`;
  const sectionActive = (href) => (href === "/docs" ? path === "/docs" : path === href || (path.startsWith(`${href}/`) && href !== "/docs/components"));
  const group = (label, items) =>
    `<div class="sidebar-group"><div class="sidebar-label">${label}</div><ul class="sidebar-menu">${items.join("")}</ul></div>`;
  return `<aside class="docs-sidebar"><div class="sidebar-content">
    ${group("Sections", SECTIONS.map((s) => item(s.name, s.href, sectionActive(s.href) || (s.href === "/docs/components" && path === s.href))))}
    ${guides.length ? group("Getting Started", guides.map((p) => item(p.title, componentHref(p), path === componentHref(p)))) : ""}
    ${group("Components", components.map((p) => item(p.title, componentHref(p), path === componentHref(p))))}
    ${group("Decisions", adrs.map((a) => item(a.title.replace(/^\d{4}\.\s*/, ""), `/docs/decisions/${a.number}`, path === `/docs/decisions/${a.number}`)))}
    <div class="sidebar-fade"></div>
  </div></aside>`;
}

function neighbours(path) {
  const i = ORDER.findIndex((o) => o.href === path);
  return { prev: i > 0 ? ORDER[i - 1] : null, next: i >= 0 && i < ORDER.length - 1 ? ORDER[i + 1] : null };
}

/** A docs page: sidebar, title and description, the body, previous / next, and "On This Page". */
function docsPage({ path, title, description, body, toc = [], links = "" }) {
  const { prev, next } = neighbours(path);
  const arrow = (n, dir) =>
    n ? `<a class="btn btn-secondary btn-icon-7" href="${n.href}" title="${escape(n.title)}">${ICON[dir]}<span class="sr-only">${dir === "left" ? "Previous" : "Next"}</span></a>` : "";
  const pager = (n, dir) =>
    n
      ? `<a class="btn btn-secondary btn-sm pager-${dir}" href="${n.href}">${dir === "left" ? ICON.left : ""}${escape(n.title)}${dir === "right" ? ICON.right : ""}</a>`
      : "<span></span>";
  return `${head(title, description.replace(/<[^>]+>/g, ""))}
<body>
<div data-slot="layout" class="layout">
  ${header(path)}
  <main>
    <div class="container-wrapper docs-wrapper">
      <div class="docs-grid">
        ${sidebar(path)}
        <div class="docs-page" data-slot="docs">
          <div class="docs-main">
            <div class="docs-column">
              <div class="docs-title">
                <div class="docs-title-row">
                  <h1>${escape(title)}</h1>
                  <div class="docs-nav">${arrow(prev, "left")}${arrow(next, "right")}</div>
                </div>
                ${description ? `<p class="docs-description">${description}</p>` : ""}
              </div>
              ${links ? `<div class="docs-links">${links}</div>` : ""}
              <div class="prose">${body}</div>
              <div class="docs-pager">${pager(prev, "left")}${pager(next, "right")}</div>
            </div>
          </div>
          <div class="docs-toc">
            ${toc.length ? `<div class="toc"><p class="toc-title">On This Page</p>${toc.map((t) => `<a href="#${t.id}" data-depth="${t.depth}">${escape(t.text)}</a>`).join("")}</div>` : ""}
          </div>
        </div>
      </div>
    </div>
  </main>
  ${FOOTER}
</div>
${palette()}
<script src="/main.js" defer></script>
</body>
</html>`;
}

/** The command menu ⌘K opens: every page, grouped as the sidebar groups them. */
function palette() {
  const groups = [
    ["Sections", [...SECTIONS.map((s) => [s.name, s.href]), ["App Stories", "/apps"]]],
    ["Getting Started", guides.map((p) => [p.title, componentHref(p)])],
    ["Components", components.map((p) => [p.title, componentHref(p)])],
    ["Decisions", adrs.map((a) => [a.title, `/docs/decisions/${a.number}`])],
  ];
  return `<dialog class="command-dialog" id="command">
  <div class="command">
    <div class="command-input">${ICON.search}<input placeholder="Search documentation..." autocomplete="off" spellcheck="false"></div>
    <div class="command-list">
      ${groups
        .filter(([, items]) => items.length)
        .map(([label, items]) => `<div class="command-group"><div class="command-group-heading">${label}</div>${items.map(([t, h]) => `<a class="command-item" href="${h}">${ICON.file}<span>${escape(t)}</span></a>`).join("")}</div>`)
        .join("")}
      <p class="command-empty" hidden>No results found.</p>
    </div>
  </div>
</dialog>`;
}

function write(path, html) {
  const file = path === "/" ? join(dist, "index.html") : join(dist, path.slice(1), "index.html");
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, html);
}

// --- Pages --------------------------------------------------------------------------------------------------------

rmSync(dist, { recursive: true, force: true });
cpSync(join(here, "public"), dist, { recursive: true });

// The landing page keeps its own body; its header is the docs' header.
{
  const landing = readFileSync(join(here, "public/index.html"), "utf8");
  const replaced = landing.replace(/<header class="site-header">[\s\S]*?<\/header>/, header("/")).replace("</body>", `${palette()}\n</body>`);
  writeFileSync(join(dist, "index.html"), replaced);
}

// App Stories: the apps built with shadcn-rs (apps.mjs), as gpui-kit.com/apps lists GPUI Kit's.
{
  const ids = new Set();
  for (const app of APPS) {
    const missing = ["id", "name", "author", "description", "category", "platforms", "published"].filter((k) => !app[k]?.length);
    if (missing.length) throw new Error(`apps.mjs: ${app.id ?? app.name ?? "an app"} has no ${missing.join(", ")}`);
    if (ids.has(app.id)) throw new Error(`apps.mjs: two apps are "${app.id}"`);
    ids.add(app.id);
    if (!CATEGORIES.includes(app.category)) throw new Error(`apps.mjs: ${app.id}'s category "${app.category}" is not one of CATEGORIES`);
    if (!/^\d{4}-\d{2}-\d{2}$/.test(app.published)) throw new Error(`apps.mjs: ${app.id}'s published "${app.published}" is not YYYY-MM-DD`);
    for (const shot of Object.values(app.shot ?? {}))
      if (!existsSync(join(here, "public", shot))) throw new Error(`apps.mjs: ${app.id}'s shot ${shot} is not in site/public`);
  }
  const repoOf = (url) => url?.match(/^https:\/\/github\.com\/([^/]+\/[^/]+)/)?.[1];
  // A link into this repository's master shows only once its path is on GitHub: the site deploys from a local master
  // that can be ahead of origin, and a link to a path not pushed yet is a 404.
  const pushed = (url) => {
    const path = url?.startsWith(`${REPO}/`) && url.slice(REPO.length).match(/^\/(?:tree|blob|edit)\/master\/(.+)$/)?.[1];
    if (!path) return url;
    try {
      execFileSync("git", ["cat-file", "-e", `origin/master:${path}`], { cwd: root, stdio: "ignore" });
      return url;
    } catch {
      console.warn(`apps: ${url} is not on origin/master yet; its link is left out`);
      return undefined;
    }
  };
  const PLATFORM = { macOS: "macOS", Windows: "Windows", Linux: "Linux" };
  const card = (entry, big) => {
    const app = { ...entry, source: pushed(entry.source), website: pushed(entry.website) };
    const shot = app.shot
      ? `<img class="${app.shot.dark ? "only-light" : ""}" src="${app.shot.light}" alt="${escape(app.name)}" loading="lazy">${
          app.shot.dark ? `<img class="only-dark" src="${app.shot.dark}" alt="${escape(app.name)}" loading="lazy">` : ""
        }`
      : `<span class="app-initial" aria-hidden="true">${escape(app.name[0])}</span>`;
    const badges = [app.status, app.license].filter(Boolean).map((b) => `<span class="badge badge-outline">${escape(b)}</span>`).join("");
    const repo = repoOf(app.source);
    const links = [
      app.website && `<a class="btn btn-ghost btn-icon btn-xs" href="${escape(app.website)}" target="_blank" rel="noreferrer" title="Website">${ICON.globe}</a>`,
      app.source && `<a class="btn btn-ghost btn-icon btn-xs" href="${escape(app.source)}" target="_blank" rel="noreferrer" title="Source">${ICON.github}</a>`,
    ]
      .filter(Boolean)
      .join("");
    const searchable = [app.name, app.author, app.description, app.category, ...app.platforms].join(" ").toLowerCase();
    return `<article class="app-card${big ? " app-card-lg" : ""}" data-category="${escape(app.category)}" data-published="${app.published}" data-search="${escape(searchable)}"${repo ? ` data-repo="${repo}"` : ""}>
      ${
        app.website || app.source
          ? `<a class="app-shot" href="${escape(app.website ?? app.source)}" target="_blank" rel="noreferrer">${shot}</a>`
          : `<div class="app-shot">${shot}</div>`
      }
      <div class="app-body">
        <div class="app-head"><h3>${escape(app.name)}</h3>${badges}</div>
        <div class="app-author">by ${escape(app.author)}</div>
        <p class="app-description">${escape(app.description)}</p>
      </div>
      <div class="app-foot">
        <span class="app-meta">${app.platforms.map((p) => PLATFORM[p] ?? escape(p)).join(" · ")} · ${app.published.replaceAll("-", "/")}</span>
        <span class="app-links">${repo ? `<span class="app-stars" hidden>${ICON.star}<span></span></span>` : ""}${links}</span>
      </div>
    </article>`;
  };
  const newest = [...APPS].sort((a, b) => b.published.localeCompare(a.published));
  const featured = newest.filter((a) => a.featured);
  const count = (c) => APPS.filter((a) => a.category === c).length;
  const chips = [["All", APPS.length], ...CATEGORIES.map((c) => [c, count(c)]).filter(([, n]) => n)]
    .map(([c, n], i) => `<button class="chip"${i === 0 ? " data-active" : ""} data-filter="${c === "All" ? "" : escape(c)}">${escape(c)} <span>${n}</span></button>`)
    .join("");
  const platforms = [...new Set(APPS.flatMap((a) => a.platforms))];
  // Editing apps.mjs on GitHub forks the repository and opens the pull request; before it is pushed, the repository.
  const submit = pushed(`${REPO}/edit/master/site/apps.mjs`) ?? REPO;
  const description = "Real apps, shipped with shadcn-rs: native desktop and iPhone apps painted on the GPU, from developer tools to AI chat.";
  write(
    "/apps",
    `${head("App Stories", description)}
<body>
<div data-slot="layout" class="layout">
  ${header("/apps")}
  <main>
    <section class="page-header">
      <div class="container-wrapper">
        <div class="container header-stack">
          <h1>App Stories</h1>
          <p class="description">Real apps, shipped with shadcn-rs. Native desktop and iPhone apps built from shadcn/ui components in Rust,
            painted on the GPU, without a browser.</p>
          <div class="app-stats">
            <span><strong>${APPS.length}</strong> apps</span><span class="separator"></span>
            <span>${platforms.join(" · ")}</span><span class="separator"></span>
            <span>Open source and commercial</span>
          </div>
          <div class="page-actions">
            <a class="btn btn-primary btn-sm btn-31" href="${submit}" target="_blank" rel="noreferrer">Submit your app ${ICON.right}</a>
          </div>
        </div>
      </div>
    </section>
    ${
      featured.length
        ? `<section class="container-wrapper apps-section">
      <div class="container">
        <div class="apps-heading"><h2>Featured <span>${featured.length}</span></h2><p>Picked by the maintainers.</p></div>
        <div class="apps-grid apps-grid-lg">${featured.map((a) => card(a, true)).join("")}</div>
      </div>
    </section>`
        : ""
    }
    <section class="container-wrapper apps-section" id="all-apps">
      <div class="container">
        <div class="apps-heading apps-toolbar">
          <h2>All apps <span>${APPS.length}</span></h2>
          <div class="apps-controls">
            <label class="apps-search">${ICON.search}<input type="search" placeholder="Search apps..." autocomplete="off" spellcheck="false"></label>
            <select class="apps-sort" aria-label="Sort"><option value="newest">Newest published</option><option value="stars">GitHub stars</option><option value="name">Name</option></select>
          </div>
        </div>
        <div class="chips">${chips}</div>
        <p class="apps-count">${APPS.length} app${APPS.length === 1 ? "" : "s"} found</p>
        <div class="apps-grid">${newest.map((a) => card(a, false)).join("")}</div>
        <p class="apps-empty" hidden>No app matches. <button class="link" data-clear>Clear filters</button></p>
      </div>
    </section>
    <section class="container-wrapper apps-cta">
      <div class="container">
        <div class="cta-card">
          <h2>Built something with shadcn-rs?</h2>
          <p>Add one entry to <code>site/apps.mjs</code>, with a screenshot in <code>site/public/apps/</code>, and open a pull request.
            Every merged app is listed here; the maintainers pick the featured ones.</p>
          <a class="btn btn-primary btn-sm btn-31" href="${submit}" target="_blank" rel="noreferrer">Submit your app ${ICON.right}</a>
        </div>
      </div>
    </section>
  </main>
  ${FOOTER}
</div>
${palette()}
<script src="/main.js" defer></script>
</body>
</html>`,
  );
}

const grade = (j, mode, label) =>
  j
    ? `<span class="badge badge-grade" data-grade="${j.grade}"${SCORED[mode] ? ` title="Scored on ${SCORED[mode]}"` : ""}>${ICON.pass}${label} ${j.grade} ${Math.round(j.score)}</span>`
    : "";

// Components and guides.
for (const p of docs.pages) {
  const path = componentHref(p);
  const demos = p.demos.map((d) => {
    const shots = preview(p.name, d.file);
    const img = (mode, cls) =>
      shots[mode]
        ? `<img class="${cls}" src="${shots[mode].src}" width="${shots[mode].width}" height="${shots[mode].height}" alt="${escape(`${p.title}: ${d.title}`)}" loading="lazy">`
        : "";
    const id = slug(d.title);
    return {
      toc: { id, text: d.title, depth: 2 },
      html: `<h2 id="${id}" class="demo-heading"><span>${escape(d.title)}</span> <code class="demo-file">${escape(d.file)}</code><span class="demo-grades">${grade(d.light, "light", "Light")}${grade(d.dark, "dark", "Dark")}</span></h2>
<div data-slot="component-preview" class="component-preview">
  <div class="preview">${shots.dark ? `${img("light", "only-light")}${img("dark", "only-dark")}` : img("light", "")}</div>
  ${d.code ? `<div data-slot="code" class="preview-code"><div class="preview-code-inner">${codeFigure(d.code, "rust")}<div class="view-code"><div class="view-code-fade"></div><button type="button" class="btn btn-outline btn-sm">View Code</button></div></div></div>` : ""}
</div>`,
    };
  });
  const notes = p.notes.map((n) => `<p>${inline(n)}</p>`).join("\n");
  const links = [
    p.registry ? `<a class="badge badge-secondary" href="${VUE_REGISTRY}/${p.registry}" target="_blank" rel="noreferrer">shadcn-vue ${escape(p.registry)} ${ICON.external}</a>` : "",
    `<a class="badge badge-secondary" href="${BLOB}/${p.path}" target="_blank" rel="noreferrer">${escape(p.path.split("/").pop())} ${ICON.external}</a>`,
    existsSync(join(root, "crates/shadcn/src", `${p.name.replaceAll("-", "_")}.rs`))
      ? `<a class="badge badge-secondary" href="${BLOB}/crates/shadcn/src/${p.name.replaceAll("-", "_")}.rs" target="_blank" rel="noreferrer">src/${p.name.replaceAll("-", "_")}.rs ${ICON.external}</a>`
      : "",
  ].join("");
  write(
    path,
    docsPage({
      path,
      title: p.title,
      description: inline(p.lead),
      links,
      body: `${notes}\n${demos.map((d) => d.html).join("\n")}`,
      toc: demos.map((d) => d.toc),
    }),
  );
}

// Introduction: the root README.
{
  const a = article("README.md");
  const { html, toc } = markdown(a.body, "README.md");
  write("/docs", docsPage({ path: "/docs", title: "Introduction", description: inline(a.description), body: html, toc }));
}

// Installation: how to run it and depend on it.
{
  const md = `## Run the docs

The docs app is this site as a native window: every component, its demos and their code, light and dark.

${section("README.md", "Building it")}

## Add it to a project

${section("README.md", "Using it")}

## Your first window

\`\`\`rust
use gui::component::once;
use gui::prelude::*;
use gui::{Element, RunOptions, Signal};
use shadcn::theme::ThemeSpec;
use shadcn::{VEGA, card, install, label, switch};

fn main() {
    gui::run("Settings", || settings, RunOptions::default())
}

fn settings() -> Element {
    once::component(|| {
        install(ThemeSpec::default().theme(), VEGA);
        let airplane = Signal::new(false);
        card(|card| {
            card.max_width(384.0)
                .header(|header| header.title("Network"))
                .content(|content| {
                    content.child(
                        gui::row(|lay| {
                            lay.hug(switch().model(airplane));
                            lay.hug(label("Airplane Mode"));
                        })
                        .align_items(Align::Center)
                        .gap(8.0),
                    )
                })
        })
        .into_element()
    })
    .named("settings")
    .into_element()
}
\`\`\`

A component's body runs once. It creates its \`Signal\`s and builds its tree a single time. A value that changes
reaches the one node that reads it through a binding, and nothing is rebuilt. A card's parts (\`header\`, \`content\`,
\`footer\`) can only be placed in the slots the card hands over. \`row\`, \`column\` and \`stack\` lay out their children
through typed \`Lay\` slots. See [Porting](/docs/porting) for how a component is built.

## Checking it

${section("README.md", "Checking it")}`;
  const { html, toc } = markdown(md, "README.md");
  write(
    "/docs/installation",
    docsPage({
      path: "/docs/installation",
      title: "Installation",
      description: "Run the docs app, then depend on the crates from Git.",
      body: html,
      toc,
    }),
  );
}

// Porting: the shadcn crate's README.
{
  const a = article("crates/shadcn/README.md");
  const { html, toc } = markdown(a.body, "crates/shadcn/README.md");
  write(
    "/docs/porting",
    docsPage({ path: "/docs/porting", title: "Porting", description: inline(a.description), body: html, toc }),
  );
}

// Components: the list, as shadcn-vue's ComponentsList.
{
  const list = `<div class="components-list">${components.map((p) => `<a href="${componentHref(p)}">${escape(p.title)}</a>`).join("")}</div>`;
  const guidesList = guides.length
    ? `<h2 id="guides">Getting Started</h2><div class="components-list">${guides.map((p) => `<a href="${componentHref(p)}">${escape(p.title)}</a>`).join("")}</div>`
    : "";
  write(
    "/docs/components",
    docsPage({
      path: "/docs/components",
      title: "Components",
      description: `Every shadcn/ui component in the vega style, and the pieces it builds for AI apps: ${components.length} pages, each with its demos as shadcn-rs renders them and the code that renders them.`,
      body: `${list}${guidesList}`,
    }),
  );
}

// Theming: every token, light and dark.
{
  const swatch = (value, mode) =>
    `<div class="swatch" data-mode="${mode}"><span class="swatch-chip" style="background:${value}"></span><code>${escape(value)}</code></div>`;
  const rows = docs.tokens.map((t) => `<tr><td><code>--${escape(t.name)}</code></td><td>${swatch(t.light, "light")}</td><td>${swatch(t.dark, "dark")}</td></tr>`).join("");
  const md = `Components read the theme's tokens, never a colour of their own. They read them inside bindings, so a
change of theme reaches every node in place, with no remount: \`let t = use_theme();\` then
\`.background(move || t.color(ColorRole::Background))\`, \`.border_color(move || t.color(ColorRole::Border))\`.
\`ThemeSpec::default().theme()\` is shadcn's neutral base colour, light. \`install(theme, VEGA)\` sets the theme and the
style (the \`Design\`) a window starts with. \`theme.mode(ThemeMode::System)\` follows the system's light and dark, on
macOS, iOS and Windows. Writing the mode through \`use_theme()\` switches every component at once.

\`\`\`rust
install(ThemeSpec::default().theme().mode(ThemeMode::System), VEGA);
let t = use_theme();
div()
    .background(move || t.color(ColorRole::Background))
    .text_color(move || t.color(ColorRole::MutedForeground))
    // later, from a button:
    .on_click(move |_| use_theme().update(|theme| theme.mode = ThemeMode::Dark))
\`\`\`

## Tokens`;
  const { html } = markdown(md, "crates/shadcn/src/theme.rs");
  write(
    "/docs/theming",
    docsPage({
      path: "/docs/theming",
      title: "Theming",
      description: "shadcn's CSS variables, as the fields of one Rust struct.",
      body: `${html}<div class="prose-table"><table class="tokens-table"><thead><tr><th>Token</th><th>Light</th><th>Dark</th></tr></thead><tbody>${rows}</tbody></table></div>`,
      toc: [{ id: "tokens", text: "Tokens", depth: 2 }],
    }),
  );
}

// Fidelity: every demo's last verdict.
{
  const all = docs.pages.flatMap((p) => p.demos.map((d) => ({ page: p, demo: d })));
  const stats = (mode) => {
    const js = all.map((x) => x.demo[mode]).filter(Boolean);
    const count = (g) => js.filter((j) => j.grade === g).length;
    const mean = js.length ? js.reduce((s, j) => s + j.score, 0) / js.length : 0;
    return { n: js.length, mean, pass: count("PASS"), better: count("BETTER"), warn: count("WARN"), fail: count("FAIL") };
  };
  const card = (value, label) => `<div class="stat-card"><div class="stat-value">${value}</div><div class="stat-label">${label}</div></div>`;
  const summary = ["light", "dark"]
    .map((m) => {
      const s = stats(m);
      const M = m[0].toUpperCase() + m.slice(1);
      return `<div class="stat-grid">${card(s.mean.toFixed(1), `${M}: mean of ${s.n} demos`)}${card(s.pass, `${M}: PASS`)}${card(s.better, `${M}: BETTER`)}${card(s.warn, `${M}: WARN`)}${card(s.fail, `${M}: FAIL`)}</div>`;
    })
    .join("");
  const rows = all
    .map(
      ({ page, demo }) =>
        `<tr><td><a href="${componentHref(page)}#${slug(demo.title)}">${escape(page.title)}</a></td><td><code>${escape(demo.file)}</code></td><td>${grade(demo.light, "light", "")}</td><td>${grade(demo.dark, "dark", "")}</td></tr>`,
    )
    .join("");
  const intro = markdown(section("crates/shadcn/README.md", "Judging the gallery against shadcn"), "crates/shadcn/README.md").html;
  write(
    "/docs/fidelity",
    docsPage({
      path: "/docs/fidelity",
      title: "Fidelity",
      description: [
        "How close each demo comes to shadcn-vue's own. The verdict lays our render over Chrome's, cropped to the ink, and scores the share that matches: PASS from 90, WARN from 75, FAIL below; BETTER differs on purpose.",
        ...(SCORED.light ? [`Light scored on ${SCORED.light}.`] : []),
        ...(SCORED.dark ? [`Dark scored on ${SCORED.dark}.`] : []),
      ].join(" "),
      body: `<h2 id="summary">Summary</h2>${summary}<h2 id="by-demo">By demo</h2><div class="prose-table"><table><thead><tr><th>Component</th><th>Demo</th><th>Light</th><th>Dark</th></tr></thead><tbody>${rows}</tbody></table></div><h2 id="how-it-is-judged">How it is judged</h2>${intro}`,
      toc: [
        { id: "summary", text: "Summary", depth: 2 },
        { id: "by-demo", text: "By demo", depth: 2 },
        { id: "how-it-is-judged", text: "How it is judged", depth: 2 },
      ],
    }),
  );
}

// Decisions: the ADR index and each record.
{
  const a = article("docs/adr/README.md");
  // The README's table reads as a list here: number, title and status over the decision, which a phone fits.
  const rows = new Map(
    [...a.body.matchAll(/^\| \[(\d{4})\]\([^)]*\) \| ([^|]+) \| (.+) \|$/gm)].map((m) => [m[1], { status: m[2].trim(), decision: m[3] }]),
  );
  const list = adrs
    .map((adr) => {
      const r = rows.get(adr.number) ?? { status: "", decision: adr.description };
      return `<a class="adr-item" href="/docs/decisions/${adr.number}">
        <div class="adr-head"><span class="adr-number">${adr.number}</span><span class="adr-title">${inline(adr.title.replace(/^\d{4}\.\s*/, ""))}</span>${r.status ? `<span class="badge badge-outline">${escape(r.status)}</span>` : ""}</div>
        <p class="adr-decision">${inline(r.decision)}</p>
      </a>`;
    })
    .join("\n");
  write(
    "/docs/decisions",
    docsPage({ path: "/docs/decisions", title: "Decisions", description: inline(a.description), body: `<div class="adr-list">${list}</div>` }),
  );
  for (const adr of adrs) {
    const path = `/docs/decisions/${adr.number}`;
    const { html, toc } = markdown(adr.body, adr.file);
    write(
      path,
      docsPage({
        path,
        title: adr.title,
        description: inline(adr.description),
        body: html,
        toc,
        links: `<a class="badge badge-secondary" href="${BLOB}/${adr.file}" target="_blank" rel="noreferrer">${escape(adr.file)} ${ICON.external}</a>`,
      }),
    );
  }
}

// Not found.
writeFileSync(
  join(dist, "404.html"),
  docsPage({
    path: "/404",
    title: "Page not found",
    description: "There is no page here. The sidebar lists every page; ⌘K searches them.",
    body: `<p><a href="/docs">Back to the docs</a></p>`,
  }),
);

console.log(`built ${docs.pages.length} component pages (${expected.size - gaps.length} of ${expected.size} demos whole), ${adrs.length} decisions, into ${dist}`);
