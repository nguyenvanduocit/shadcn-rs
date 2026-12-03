// Shoot the reference in react/demos.tsv for each native gallery demo.
//
//   node shoot.mjs <dir> --now=<ms> --zone=<IANA zone> [--port=<n>] [--style=<name>] [--theme=<spec>] [--dark] < demos.txt
//
// Reads `<page> <Demo>.vue` lines (the gallery's `--demos`), and for each
// writes `<dir>/<page>/<Demo>/ref-full.png` (the page at 2x) and `ref.rect`
// (the demo's box, logical px: "x y w h"). Each demo renders in `--style`
// (vega when not given) and the theme `--theme` names (`docs --spec`'s
// canonical spec; upstream's defaults when not given), as main.ts applies
// them; a choice the page cannot render fails the demo. The browser runs in `--zone` (its
// TZ) and each page's clock starts at `--now` (index.html), the instant the
// docs are at (`docs --clock`), so a demo that shows today shows the docs'
// day, whatever the date. Needs the reference app served on
// `--port` (5298 when not given: run.sh's VERDICT_PORT, `npx vite`) and agent-browser. The browser is
// $AGENT_BROWSER_EXECUTABLE_PATH when set, else the newest CloakBrowser
// Chromium in ~/.cloakbrowser when there is one, else agent-browser's own.
import { execFileSync } from "node:child_process"
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { homedir } from "node:os"
import { join } from "node:path"

const [dir, ...flags] = process.argv.slice(2)
if (!dir) {
  console.error("usage: node shoot.mjs <dir> --now=<ms> --zone=<IANA zone> [--style=<name>] [--theme=<spec>] [--dark] < demos.txt")
  process.exit(2)
}
const dark = flags.includes("--dark")
const flag = name => flags.find(f => f.startsWith(`--${name}=`))?.slice(name.length + 3)
const now = Number(flag("now"))
const zone = flag("zone")
const style = flag("style") ?? "vega"
const theme = flag("theme") ?? ""
const port = Number(flag("port") ?? 5298)
if (!Number.isSafeInteger(now) || now <= 0 || !zone) {
  console.error("shoot.mjs: --now=<ms since the epoch> and --zone=<IANA zone> are required (docs --clock)")
  process.exit(2)
}

function cloakBrowser() {
  const cloak = join(homedir(), ".cloakbrowser")
  if (!existsSync(cloak)) return undefined
  const chromium = readdirSync(cloak).filter(d => d.startsWith("chromium-")).sort().at(-1)
  return chromium && join(cloak, chromium, "Chromium.app/Contents/MacOS/Chromium")
}
const executable = process.env.AGENT_BROWSER_EXECUTABLE_PATH ?? cloakBrowser()
const env = {
  ...process.env,
  // One session per run: agents judge pages in parallel.
  AGENT_BROWSER_SESSION: `shadcn-verdict-${process.pid}`,
  // The browser this session launches reads its time zone from TZ.
  TZ: zone,
  // GPU raster stays on, though it anti-aliases a rounded corner a level or two differently from
  // one shot to the next (code-block demos' ref.png hashes vary; scores hold): CPU raster
  // (--disable-gpu) gives identical shots but scores 15 baseline rows 0.1–0.3 lower, and the
  // baseline was set on GPU raster. Filed under S9 (S9E).
  ...(executable && { AGENT_BROWSER_EXECUTABLE_PATH: executable }),
}
const browser = (...args) => execFileSync("agent-browser", args, { env, encoding: "utf8" }).trim()

const lines = readFileSync(0, "utf8").split("\n").map(l => l.trim()).filter(Boolean)
const references = new Map(readFileSync(new URL("./react/demos.tsv", import.meta.url), "utf8")
  .trim().split("\n").filter(line => !line.startsWith("#")).map(line => {
    const [page, file, source, example, selector] = line.split("\t")
    return [page + "/" + file, { source, example, selector }]
  }))
browser("set", "viewport", "1280", "900", "2")
let failed = 0
for (const line of lines) {
  const [page, file] = line.split(/\s+/)
  if (!page || !file?.endsWith(".vue")) {
    failed++
    console.log(`FAIL  bad line ${JSON.stringify(line)}`)
    continue
  }
  const demo = file.replace(/\.vue$/, "")
  const out = join(dir, page, demo)
  mkdirSync(out, { recursive: true })
  try {
    const query = new URLSearchParams({ demo, now: String(now), style, theme, ...(dark && { dark: "1" }) })
    const reference = references.get(page + "/" + file)
    if (!reference) throw new Error("Missing reference mapping for " + page + "/" + file)
    if (reference.source === "react") query.set("react", reference.example.replace(/\.tsx$/, ""))
    if (reference.selector) query.set("selector", reference.selector)
    browser("open", `http://127.0.0.1:${port}/?${query}`)
    browser("wait", "--fn", "document.querySelector('#specimen')?.dataset.ready || document.querySelector('#specimen')?.dataset.error || document.body.dataset.error")
    const probe = JSON.parse(JSON.parse(browser("eval", `JSON.stringify((() => {
      const s = document.querySelector('#specimen')
      const err = s?.dataset.error || document.body.dataset.error
      if (err) return { err }
      const selector = ${JSON.stringify(reference.selector ?? "")}
      const matches = selector ? s.querySelectorAll(selector) : [s]
      if (matches.length !== 1) return { err: "Expected one specimen for " + selector }
      const r = matches[0].getBoundingClientRect()
      return {
        rect: [r.x + scrollX, r.y + scrollY, r.width, r.height],
        zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
        want: new Intl.DateTimeFormat("en", { timeZone: ${JSON.stringify(zone)} }).resolvedOptions().timeZone,
        late: Date.now() - ${now},
      }
    })())`, "--json")).data?.result ?? "{}")
    if (probe.err) throw new Error(probe.err)
    // A shot on the real date or zone would score by the clock: refuse it.
    if (probe.zone !== probe.want) throw new Error(`browser in ${probe.zone}, not ${probe.want}`)
    if (!(probe.late >= 0 && probe.late < 600_000)) throw new Error(`clock ${probe.late}ms off the pinned instant`)
    browser("screenshot", "--full", join(out, "ref-full.png"))
    writeFileSync(join(out, "ref.rect"), probe.rect.join(" "))
    console.log(`shot  ${demo}  ${reference.source}  ${reference.example}`)
  }
  catch (e) {
    failed++
    console.log(`FAIL  ${demo}: ${String(e.message ?? e).split("\n")[0]}`)
  }
}
browser("close")
process.exit(failed ? 1 : 0)
