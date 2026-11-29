// ratchet.mjs through its command line, on fixture files: a full default run ratchets; anything else is refused
// and leaves the baseline and the floor as they were.
//   node --test crates/shadcn/verdict/ratchet.test.mjs
// Fixtures live under $CARGO_TARGET_DIR (or the repo's target/), never /tmp.
import { test } from "node:test"
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"

const here = dirname(fileURLToPath(import.meta.url))
const script = join(here, "ratchet.mjs")
const target = process.env.CARGO_TARGET_DIR ?? resolve(here, "../../../target")
const root = join(target, "ratchet-test", String(process.pid))

const BASELINE = "# page\tdemo\tscore\nbutton\tA.vue\t50.0\nbutton\tB.vue\t90.0\ncard\tC.vue\t10.0\n"
const FLOOR = "# style\tscore\nvega\t64\nnova\t30\n"
const FULL = [
  { page: "button", demo: "A.vue", score: 80 },
  { page: "button", demo: "B.vue", score: 85 },
  { page: "card", demo: "C.vue", score: 99.96 },
]
const summary = (score, n, notJudged = 0, scheme = "light") =>
  `PASS 100 A.vue\n\nscore ${score}/100 over ${n} demos: 0 FAIL (<75), ${notJudged} not judged; PASS is ≥90\n` +
  `tolerance --color=48 --shift=1 --size=1\nstyle vega scheme ${scheme} theme baseColor=neutral\n`
const RUN = { style: "vega", theme: "", chosen: "", dark: false, pages: "all", demos: 3, shot: 3, status: 0 }

let n = 0
/// Lay out one run's files, run the ratchet, and return its exit status with the two files afterwards.
function ratchet({ json = FULL, txt = summary(88, 3), run = RUN } = {}) {
  const dir = join(root, String(n++))
  mkdirSync(dir, { recursive: true })
  const files = ["verdict.json", "verdict.txt", "vega.tsv", "floor.tsv"].map(f => join(dir, f))
  writeFileSync(files[0], typeof json === "string" ? json : JSON.stringify(json))
  writeFileSync(files[1], txt)
  writeFileSync(files[2], BASELINE)
  writeFileSync(files[3], FLOOR)
  writeFileSync(join(dir, "run.json"), JSON.stringify(run))
  const p = spawnSync(process.execPath, [script, ...files], { encoding: "utf8" })
  return { status: p.status, err: p.stderr, tsv: readFileSync(files[2], "utf8"), floor: readFileSync(files[3], "utf8") }
}

function refused(out, why) {
  assert.notEqual(out.status, 0, why + ": the ratchet must refuse")
  assert.equal(out.tsv, BASELINE, why + ": the baseline must be untouched")
  assert.equal(out.floor, FLOOR, why + ": the floor must be untouched")
}

test("a full default run raises rows and the floor, never lowers", () => {
  const out = ratchet()
  assert.equal(out.status, 0, out.err)
  assert.equal(out.tsv, "# page\tdemo\tscore\nbutton\tA.vue\t80.0\nbutton\tB.vue\t90.0\ncard\tC.vue\t100.0\n")
  assert.equal(out.floor, "# style\tscore\nvega\t88\nnova\t30\n")
})

test("a summary over fewer demos than the run (a partial summary) is refused", () => {
  // The reviewer's repro: a complete verdict.json with `score 100/100 over 1 demos` raised the floor to 100.
  refused(ratchet({ txt: summary(100, 1) }), "partial summary")
})

test("a summary with no score line is refused before anything is written", () => {
  // The reviewer's repro: `incomplete report` threw only after vega.tsv had been rewritten.
  refused(ratchet({ txt: "incomplete report\n" }), "no score line")
})

test("a run that left demos unjudged, missed a row, or was not light and default is refused", () => {
  refused(ratchet({ txt: summary(88, 3, 1) }), "not judged")
  refused(ratchet({ json: FULL.slice(0, 2), txt: summary(88, 2) }), "a row not scored")
  refused(ratchet({ json: [...FULL, { page: "x", demo: "Y.vue", score: 1 }], txt: summary(88, 4) }), "a demo with no row")
  refused(ratchet({ txt: summary(88, 3, 0, "dark") }), "dark summary")
  refused(ratchet({ run: { ...RUN, dark: true } }), "dark run")
  refused(ratchet({ run: { ...RUN, pages: "button" } }), "some pages")
  refused(ratchet({ run: { ...RUN, chosen: "radius=large" } }), "a theme choice")
  refused(ratchet({ txt: summary(88, 3).replace("--color=48", "--color=96") }), "a looser tolerance")
})

test.after(() => rmSync(root, { recursive: true, force: true }))
