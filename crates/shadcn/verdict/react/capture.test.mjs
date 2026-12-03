// Run against a fetched, running verdict server with VERDICT_PORT=5500 node --test react/capture.test.mjs.
import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { mkdirSync, readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { after, describe, test } from "node:test"

const port = process.env.VERDICT_PORT
const mappings = readFileSync(new URL("./demos.tsv", import.meta.url), "utf8").trim().split("\n")
  .filter(line => !line.startsWith("#")).map(line => line.split("\t"))
const browser = (...args) => execFileSync("agent-browser", ["--session", "reference-test-" + process.pid, ...args], { encoding: "utf8" })
const probe = expr => JSON.parse(browser("eval", expr, "--json")).data.result

function openFixture(demo) {
  const [, , source, file, selector] = mappings.find(([, native]) => native === demo + ".vue")
  const query = new URLSearchParams({ demo, now: "1795176000000", style: "vega" })
  if (source === "react") query.set("react", file.slice(0, -4))
  if (selector) query.set("selector", selector)
  browser("open", `http://127.0.0.1:${port}/?${query}`)
  browser("wait", "--fn", "document.querySelector('#specimen')?.dataset.ready || document.querySelector('#specimen')?.dataset.error || document.body.dataset.error")
  return probe("document.querySelector('#specimen')?.dataset.error || document.body.dataset.error || ''")
}

describe("pinned Vega reference in Chrome", { skip: !port }, () => {
  after(() => browser("close"))

  test("the selected badge keeps its own exterior paint and excludes its neighbour's", () => {
    browser("set", "viewport", "1280", "900", "2")
    assert.equal(openFixture("BadgeSecondary"), "")
    const dir = new URL("../../../../target/verdict-selector-test-" + process.pid + "/", import.meta.url)
    mkdirSync(dir, { recursive: true })
    const shot = name => {
      const path = fileURLToPath(new URL(name + ".png", dir))
      browser("screenshot", "#judged-frame", path)
      return readFileSync(path)
    }
    probe(`(() => {
      const selected = document.querySelector('[data-slot=badge][data-variant=secondary]')
      const b = selected.getBoundingClientRect()
      const frame = document.createElement('div')
      frame.id = 'judged-frame'
      Object.assign(frame.style, {position:'absolute', left:(b.left-16)+'px', top:(b.top-16)+'px',
        width:(b.width+32)+'px', height:(b.height+32)+'px', pointerEvents:'none', zIndex:10})
      document.body.append(frame)
    })()`)
    const clean = shot("selected")
    const target = "document.querySelector('[data-slot=badge][data-variant=secondary]')"
    probe(target + ".nextElementSibling.style.boxShadow = '-18px 0 0 6px lime'")
    assert.ok(clean.equals(shot("masked-neighbour")))
    probe(target + ".style.boxShadow = '0 0 0 3px red'")
    const ring = shot("selected-ring")
    assert.ok(!clean.equals(ring))
    probe(target + ".nextElementSibling.style.setProperty('opacity','1','important')")
    assert.ok(!ring.equals(shot("visible-neighbour")))
  })

  test("the upstream preview width reaches the plot and draws every bar", () => {
    browser("set", "viewport", "1280", "900", "2")
    for (const [demo, bars] of [
      ["ChartDemo", 30], ["ChartBarDemo", 12], ["ChartBarDemoAxis", 12],
      ["ChartBarDemoLegend", 12], ["ChartBarDemoTooltip", 12],
    ]) {
      assert.equal(openFixture(demo), "", demo)
      assert.ok(probe("document.querySelector('.recharts-wrapper').getBoundingClientRect().width") > 0, demo)
      assert.equal(probe("document.querySelectorAll('.recharts-bar-rectangle').length"), bars, demo)
    }
  })

  test("default and outline map to three items with the expected border", () => {
    for (const [demo, border] of [["ToggleGroupDefaultDemo", "0px"], ["ToggleGroupDemo", "1px"]]) {
      assert.equal(openFixture(demo), "", demo)
      assert.deepEqual(probe("Array.from(document.querySelectorAll('[data-slot=toggle-group-item]'), e => getComputedStyle(e).borderTopWidth)"), Array(3).fill(border))
    }
  })

  test("the aspect-ratio photo decodes locally and a failed request prevents readiness", () => {
    const glob = "**/.photos/react-aspect-ratio.png"
    assert.equal(openFixture("AspectRatioDemo"), "")
    assert.equal(probe("new URL(document.querySelector('#specimen img').currentSrc).pathname"), "/.photos/react-aspect-ratio.png")
    assert.equal(probe("document.querySelector('#specimen img').naturalWidth"), 120)
    browser("network", "route", glob, "--abort")
    try {
      assert.match(openFixture("AspectRatioDemo"), /Image failed to load: .*react-aspect-ratio\.png/)
      assert.equal(probe("!!document.querySelector('#specimen').dataset.ready"), false)
    } finally {
      browser("network", "unroute", glob)
    }
  })

  test("a Radix avatar fallback cannot hide a failed detached preload", () => {
    const glob = "**/avatars/02.png"
    browser("network", "route", glob, "--abort")
    try {
      assert.match(openFixture("MessageGroupDemo"), /Image failed to load: .*avatars\/02\.png/)
      assert.equal(probe("!!document.querySelector('#specimen').dataset.ready"), false)
    } finally {
      browser("network", "unroute", glob)
    }
  })
})
