// Mounts one reference, `?demo=ButtonDemo[&react=button-demo][&dark=1][&style=<name>&theme=<spec>]`,
// inside #specimen at the width the gallery lays its copy out in, in a style
// and theme as apps/v4's previews apply them (design-system.ts reads the
// choices), and marks it ready to shoot.
import type { Component } from "vue"
import { TooltipProvider } from "reka-ui"
import { Suspense, createApp, h, nextTick } from "vue"
import { loadHighlighter } from "@/registry/bases/reka/ui/code-block/highlighter"
import { THEMES } from "@/registry/themes"
import { choices } from "./design-system"
import { applyBoldMenu } from "./react/theme.mjs"
import { NuxtLink } from "./nuxt-components"

/** Same as the gallery's `SPECIMEN_WIDTH` (examples/docs/verdict.rs). */
const SPECIMEN_WIDTH = 768

const demos = import.meta.glob<{ default: Component }>("@/components/demo/*.vue")
const shared = import.meta.glob<Component>("@/components/*.vue", { eager: true, import: "default" })
const params = new URLSearchParams(location.search)
const name = params.get("demo") ?? ""
const reactExample = params.get("react")
let themeTable = THEMES
const dark = params.get("dark") === "1"

/** `radius`'s values (apps/v4/registry/config.ts RADII); "" keeps the base colour's own. */
const RADII: Record<string, string> = { default: "", none: "0", small: "0.45rem", medium: "0.625rem", large: "0.875rem" }
/**
 * The fonts the verdict has files for: the faces `gui` bundles (style.css),
 * so text is set in the same faces on both sides. Another font of the picker
 * would fall back to a different face on each side, which judges nothing.
 */
const FONTS: Record<string, string> = { "inter": "\"Inter\", sans-serif", "geist-mono": "\"Geist Mono\", monospace" }
const icons = import.meta.glob("@/registry/icons/*.ts")

type Vars = Record<string, string>
const varsOf = (name: string, scheme: "light" | "dark") => {
  const theme = themeTable.find(t => t.name === name)
  if (!theme)
    throw new Error(`theme: no base colour or accent ${name}`)
  return { ...(theme.cssVars?.[scheme] as Vars | undefined) }
}
const rule = (selector: string, vars: Vars) =>
  `${selector} {\n${Object.entries(vars).filter(([, v]) => v).map(([k, v]) => `  --${k}: ${v};`).join("\n")}\n}\n`

/**
 * The page in the chosen style and theme, as shadcn's DesignSystemProvider
 * applies them (apps/v4 design-system-provider.tsx; shadcn-vue's checkout has
 * no copy): `style-<name>` and `base-color-<name>` on the body, the base
 * colour's variables with the accent's over them (buildRegistryTheme, menu
 * accent and radius included) as `:root` and `.dark` rules, the fonts, and
 * menu content inverted or translucent by `menuColor`.
 */
async function applyTheme() {
  const { style, theme } = choices()
  document.body.classList.add(`style-${style}`, `base-color-${theme.baseColor}`)
  document.documentElement.classList.toggle("dark", dark)

  const light = { ...varsOf(theme.baseColor, "light"), ...varsOf(theme.theme, "light") }
  const darkVars = { ...varsOf(theme.baseColor, "dark"), ...varsOf(theme.theme, "dark") }
  if (theme.menuAccent === "bold") {
    for (const vars of [light, darkVars])
      applyBoldMenu(vars, reactExample ? "react" : "vue")
  }
  else if (theme.menuAccent !== "subtle") {
    throw new Error(`theme: no menuAccent ${theme.menuAccent}`)
  }
  // Taken as given: run.sh passes the spec as the style keeps it (`docs --style
  // <name> --spec`, ThemeSpec::in_style: lyra and sera square, rhea without
  // large), the one place that rule lives, so both sides judge one radius.
  const radius = theme.radius
  if (!(radius in RADII))
    throw new Error(`theme: no radius ${radius}`)
  if (RADII[radius])
    light.radius = RADII[radius]
  const sheet = document.createElement("style")
  sheet.textContent = rule(":root", light) + rule(".dark", darkVars)
  document.head.append(sheet)

  const root = document.documentElement.style
  for (const [variable, font] of [["--verdict-sans", theme.font], ["--verdict-heading", theme.fontHeading]] as const) {
    if (font === "inherit")
      continue
    if (!FONTS[font])
      throw new Error(`theme: font ${font} has no file here; the verdict sets ${Object.keys(FONTS).join(", ")}, the faces gui bundles`)
    root.setProperty(variable, FONTS[font])
  }

  const menu = ["default", "default-translucent", "inverted", "inverted-translucent"]
  if (!menu.includes(theme.menuColor))
    throw new Error(`theme: no menuColor ${theme.menuColor}`)
  const inverted = theme.menuColor.startsWith("inverted")
  const translucent = theme.menuColor.endsWith("translucent")
  const menus = () => {
    for (const el of document.querySelectorAll<HTMLElement>(".cn-menu-target, [data-menu-translucent]")) {
      if (el.classList.contains("cn-menu-target"))
        el.classList.toggle("dark", inverted)
      if (translucent && el.hasAttribute("data-menu-translucent")) {
        el.classList.add("cn-menu-translucent")
        el.removeAttribute("data-menu-translucent")
      }
    }
  }
  // Each time a menu mounts, before it paints (upstream waits a frame).
  new MutationObserver(menus).observe(document.body, { childList: true, subtree: true })

  // The library's module loaded before the demo mounts, so its icons draw
  if (reactExample) return
  // with it instead of after the shot (IconPlaceholder loads it lazily).
  const library = [`/__${theme.iconLibrary}__.ts`, `/icon-${theme.iconLibrary}.ts`]
    .map(file => Object.entries(icons).find(([path]) => path.endsWith(file)))
  if (library.some(l => !l))
    throw new Error(`theme: no iconLibrary ${theme.iconLibrary}`)
  await Promise.all(library.map(l => l![1]()))
}

/**
 * Resolves once no module or file has been fetched for 200ms (at most 5s):
 * what a demo loads lazily (IconPlaceholder's icon, a Suspense's async
 * component) draws before the shot, not its fallback.
 */
async function fetchesQuiet() {
  let last = performance.now()
  const seen = new PerformanceObserver(() => (last = performance.now()))
  seen.observe({ type: "resource" })
  for (let waited = 0; performance.now() - last < 200 && waited < 5000; waited += 20)
    await new Promise(r => setTimer(r, 20))
  seen.disconnect()
  await nextTick()
}

/**
 * Timers the demo sets while it mounts (ProgressDemo's 13 → 66 after 500ms):
 * the shot waits for them, as the gallery's `Scenario::rest` runs the timers
 * its page set; a timer set later (an autoplay re-arming) is not waited for.
 */
const mountTimers = new Map<number, () => void>()
let mounting = false
const { setTimeout: setTimer, clearTimeout: clearTimer } = window
const { setInterval: setRepeat, clearInterval: clearRepeat } = window
const { requestAnimationFrame: requestFrame, cancelAnimationFrame: cancelFrame } = window

/**
 * Every timer, interval and animation frame the page has pending, and whether
 * the page is frozen ([`freeze`]): once frozen, nothing the page schedules runs.
 */
const pending = { timers: new Set<number>(), repeats: new Set<number>(), frames: new Set<number>() }
let frozen = false
/** Animation frames: they run while the page is not frozen and while [`freeze`] drains them. */
let frames: "running" | "draining" | "frozen" = "running"

window.setTimeout = ((run: TimerHandler, ms?: number, ...args: unknown[]) => {
  if (frozen)
    return 0
  if (typeof run !== "function") {
    const id = setTimer(run, ms, ...args)
    pending.timers.add(id)
    return id
  }
  const mount = mounting
  let done = () => {}
  const fired = new Promise<void>(r => (done = r))
  const id = setTimer(() => {
    pending.timers.delete(id)
    mountTimers.delete(id)
    done()
    run(...args)
  }, ms)
  pending.timers.add(id)
  if (mount)
    mountTimers.set(id, done)
  void fired
  return id
}) as typeof window.setTimeout
window.clearTimeout = ((id?: number) => {
  if (id !== undefined)
    mountTimers.get(id)?.()
  mountTimers.delete(id ?? -1)
  pending.timers.delete(id ?? -1)
  clearTimer(id)
}) as typeof window.clearTimeout
window.setInterval = ((run: TimerHandler, ms?: number, ...args: unknown[]) => {
  if (frozen)
    return 0
  const id = setRepeat(run, ms, ...args)
  pending.repeats.add(id)
  return id
}) as typeof window.setInterval
window.clearInterval = ((id?: number) => {
  pending.repeats.delete(id ?? -1)
  clearRepeat(id)
}) as typeof window.clearInterval
window.requestAnimationFrame = (run: FrameRequestCallback) => {
  if (frames === "frozen")
    return 0
  const id = requestFrame((t) => {
    pending.frames.delete(id)
    run(t)
  })
  pending.frames.add(id)
  return id
}
window.cancelAnimationFrame = (id: number) => {
  pending.frames.delete(id)
  cancelFrame(id)
}

/**
 * Stops the page where it comes to rest. The shot is taken some time after
 * `ready`, set by shoot.mjs's round trips and the machine's load; a page still
 * moving then (an autoplay re-arming, a stream on a timer, a blinking caret)
 * would be shot at a random moment, and its row would ratchet to a lucky frame.
 * So: no timer or interval runs from here on (the next autoplay step never
 * comes); a loop on animation frames already running (Embla's scroll to the
 * slide the last step chose) runs to its end, at most 2s, and then none runs;
 * every animation pauses; and no caret shows, as Playwright's screenshots hide
 * it (`caret: "hide"`), since its blink phase is the clock's.
 */
async function freeze() {
  frozen = true
  for (const id of pending.timers)
    clearTimer(id)
  for (const id of pending.repeats)
    clearRepeat(id)
  pending.timers.clear()
  pending.repeats.clear()
  frames = "draining"
  for (let waited = 0, idle = 0; idle < 2 && waited < 2000; waited += 20) {
    await new Promise(r => setTimer(r, 20))
    idle = pending.frames.size === 0 ? idle + 1 : 0
  }
  frames = "frozen"
  for (const id of pending.frames)
    cancelFrame(id)
  pending.frames.clear()
  for (const a of document.getAnimations())
    a.pause()
  const hide = document.createElement("style")
  hide.textContent = "* { caret-color: transparent !important; }"
  document.head.append(hide)
}

/** Resolves once every timer set while mounting has run or been cleared. */
async function mountTimersDone() {
  for (let waited = 0; mountTimers.size > 0 && waited < 3000; waited += 20)
    await new Promise(r => setTimer(r, 20))
}

/** Resolves once no inline style under `root` has changed for 100ms (at most 2s). */
async function styleQuiet(root: HTMLElement) {
  let last = performance.now()
  const seen = new MutationObserver(() => (last = performance.now()))
  seen.observe(root, { subtree: true, attributes: true, attributeFilter: ["style"] })
  for (let waited = 0; performance.now() - last < 100 && waited < 2000; waited += 20)
    await new Promise(r => setTimer(r, 20))
  seen.disconnect()
}

/**
 * The languages CodeBlock highlights (registry/bases/reka/ui/code-block/highlighter.ts:11-38,
 * `languages` and `ansi`). It loads each grammar the first time a block uses it, and colours
 * the block when that load ends, which can be after the shot's waits under load: the same code
 * was shot plain one run and coloured the next. Loaded here, one at a time, before the demo
 * mounts, every block is coloured from its first render. Each is also run once over a few lines
 * of common syntax: the tokenizer stops a line after 500ms of the wall clock
 * (`tokenizeTimeLimit`, @shikijs/primitive; vscode-textmate's `_tokenizeString`), and the first
 * lines a grammar meets pay for compiling its scanners, so under load a demo's first lines came
 * out half coloured. Compiled here, the demo's own lines take a fraction of that.
 */
const HIGHLIGHTED = ["ansi", "bash", "css", "diff", "html", "javascript", "json", "jsx", "markdown",
  "python", "sql", "tsx", "typescript", "vue", "yaml"]

const WARM_UP = [
  "import { a, b } from \"c\"",
  "const d = { e: 'f', g: 1, h: [true, null] } // i",
  "export async function j(k: string): Promise<number> { return `l${k}` }",
  "<template><div class=\"m\" @click=\"n\">{{ o }}</div></template>",
  "def p(q): return f\"{q}\"  # r",
  "SELECT s FROM t WHERE u = 'v';",
  ".w { x: 1px; } @media (y) { z: 0 }",
  "- a: [b]\n# c",
].join("\n")

async function mount() {
  if (reactExample) {
    await import("./react/style.css")
    themeTable = (await import("./react/.shadcn-ui/apps/v4/registry/themes")).THEMES
  } else {
    await import("./style.css")
  }
  await applyTheme()
  const entry = Object.entries(demos).find(([path]) => path.endsWith(`/${name}.vue`))
  const specimen = document.createElement("div")
  specimen.id = "specimen"
  if (!reactExample && !entry) {
    specimen.dataset.error = `no demo ${name}`
    document.body.append(specimen)
    return
  }
  Object.assign(specimen.style, {
    width: `${SPECIMEN_WIDTH}px`,
    display: "flex",
    flexDirection: "column",
    alignItems: "flex-start",
    // The gallery's page padding (p-8).
    margin: "32px",
    // A transform makes the box the containing block of `fixed` descendants
    // (a sidebar's `fixed inset-y-0`), so they sit in the demo, as ours do.
    transform: "translateZ(0)",
  })
  document.body.append(specimen)
  const preloads = new Set<HTMLImageElement>()
  if (reactExample) {
    specimen.dataset.example = reactExample
    // Radix Avatar loads into a detached Image first. A failed preload would
    // otherwise leave only its fallback in the DOM at capture time.
    window.Image = class extends Image {
      constructor(width?: number, height?: number) {
        super(width, height)
        preloads.add(this)
      }
    }
    const { mountExample } = await import("./react/mount")
    mounting = true
    await mountExample(reactExample, specimen)
  } else {
    for (const language of HIGHLIGHTED)
      (await loadHighlighter(language))?.highlight(WARM_UP)
    const Demo = (await entry![1]()).default
    // The docs app wraps every page in a TooltipProvider (demos with tooltips
    // need it) and, as Nuxt does, in a Suspense (Markdown's setup is async).
    const app = createApp({ render: () => h(TooltipProvider, null, () => h(Suspense, null, () => h(Demo))) })
    // Nuxt registers apps/v4/components/*.vue by file name; some demos use
    // them without an import line (`<MessageAnimated>`).
    for (const [path, component] of Object.entries(shared))
      app.component(path.split("/").at(-1)!.replace(/\.vue$/, ""), component)
    // Nuxt's own components too (`<NuxtLink>` in NavigationMenuItem).
    app.component("NuxtLink", NuxtLink)
    mounting = true
    app.mount(specimen)
    await nextTick()
  }
  mounting = false
  await settleCapture(specimen)
  const selector = params.get("selector")
  if (selector) isolateSelection(specimen, selector)
  await finishImages(specimen, preloads)
}

function isolateSelection(specimen: HTMLElement, selector: string) {
  const matches = specimen.querySelectorAll<HTMLElement>(selector)
  if (matches.length !== 1) throw new Error(`Expected one specimen for ${selector}`)
  const selected = matches[0]
  // Hide each sibling's entire paint subtree without changing flex allocation,
  // inherited styling, or the selected element's own ring and shadow.
  for (let node = selected; node !== specimen; node = node.parentElement!) {
    for (const sibling of node.parentElement!.children) {
      if (sibling !== node && (sibling instanceof HTMLElement || sibling instanceof SVGElement)) {
        sibling.style.setProperty("opacity", "0", "important")
      }
    }
  }
  const box = selected.getBoundingClientRect()
  specimen.style.position = "relative"
  specimen.style.left = `${32 - (box.left + scrollX)}px`
  specimen.style.top = `${32 - (box.top + scrollY)}px`
}

async function settleCapture(specimen: HTMLElement) {
  // Snapshot the mounted carousel before its first autoplay deadline, as in docs/verdict.rs.
  if (name === "CarouselPlugin") {
    await freeze()
    await document.fonts.ready
    await fetchesQuiet()
    // React enables Next after Embla initializes. Finish its mount-time opacity transition.
    for (const animation of specimen.getAnimations({ subtree: true })) {
      if (animation.timeline === document.timeline && animation.effect?.getTiming().iterations !== Infinity)
        animation.finish()
    }
    const next = specimen.querySelector<HTMLButtonElement>('[data-slot="carousel-next"]')
    if (!next || next.disabled || Number(getComputedStyle(next).opacity) !== 1)
      throw new Error("Expected Next enabled on the first carousel slide")
    const viewport = specimen.querySelector('[data-slot="carousel-content"]')?.getBoundingClientRect()
    const first = specimen.querySelector('[data-slot="carousel-item"] [data-slot="card"]')
    const card = first?.getBoundingClientRect()
    if (!viewport || !card || !card.width || first?.textContent?.trim() !== "1" ||
        Math.abs((card.left + card.right) / 2 - (viewport.left + viewport.right) / 2) > 1)
      throw new Error("Expected slide 1 centered in the carousel capture")
    return
  }
  await document.fonts.ready
  // Let entrance animations (tw-animate) finish before the shot.
  await new Promise(r => setTimeout(r, 400))
  await mountTimersDone()
  await fetchesQuiet()
  // And any other one-shot animation on the clock (`shimmer-once`), so the shot
  // does not land mid-way at a random moment; scroll-driven ones never finish.
  const once = document.getAnimations().filter(a =>
    a.timeline === document.timeline && a.effect?.getTiming().iterations !== Infinity)
  await Promise.race([
    Promise.all(once.map(a => a.finished.catch(() => {}))),
    new Promise(r => setTimeout(r, 3000)),
  ])
  // Charts (unovis) grow their marks in d3 transitions, which getAnimations()
  // does not list: d3 keeps a node's running ones in `__transition` until they end.
  const transitioning = () => [...specimen.querySelectorAll("*")].some(n => "__transition" in n)
  for (let waited = 0; transitioning() && waited < 5000; waited += 50)
    await new Promise(r => setTimeout(r, 50))
  // Motion driven from script (Embla's scroll, which an autoplay timer above
  // set off) writes inline styles each frame and lists no animation: wait for
  // 100ms without one, so the shot is of where it comes to rest.
  await styleQuiet(specimen)
  // Loops (animate-spin, pulse) stop at their start: the gallery renders at t = 0.
  for (const a of document.getAnimations()) {
    if (a.effect?.getTiming().iterations === Infinity) {
      a.pause()
      a.currentTime = 0
    }
  }
  await freeze()
}

async function finishImages(specimen: HTMLElement, preloads: Set<HTMLImageElement>) {
  // Include images added during the settling period and lazy images outside
  // the viewport, since shoot.mjs captures the full page.
  const images = new Set(document.querySelectorAll("img"))
  for (const image of preloads) {
    if (image.src || image.srcset) images.add(image)
  }
  await Promise.all([...images].map(async image => {
    image.loading = "eager"
    try {
      await image.decode()
      if (!image.naturalWidth) throw new Error("zero intrinsic width")
    } catch (error) {
      throw new Error(`Image failed to load: ${image.currentSrc || image.src || "(missing src)"} (${error})`)
    }
  }))
  if (!specimen.dataset.error) specimen.dataset.ready = "1"
}

mount().catch((e) => {
  document.body.dataset.error = String(e)
})
