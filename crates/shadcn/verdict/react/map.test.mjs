import assert from "node:assert/strict"
import { readFileSync, readdirSync } from "node:fs"
import test from "node:test"
import { applyBoldMenu } from "./theme.mjs"

const here = path => new URL(path, import.meta.url)
const rows = path => readFileSync(here(path), "utf8").trim().split("\n")
  .filter(line => !line.startsWith("#")).map(line => line.split("\t"))

test("every native fixture and supported React example are accounted for", () => {
  const examples = readdirSync(here("./.shadcn-ui/apps/v4/examples/radix/")).filter(file => file.endsWith(".tsx"))
  examples.push(...readdirSync(here("./.shadcn-ui/apps/v4/registry/new-york-v4/examples/"))
    .filter(file => /^form-(formisch|tanstack|rhf)-[a-z]+\.tsx$/.test(file)))
  const mappings = rows("./demos.tsv")
  const keys = mappings.map(([page, file]) => page + "/" + file)
  assert.deepEqual(keys.sort(), rows("../baseline/vega.tsv").map(([page, file]) => page + "/" + file).sort())
  const used = new Set()
  for (const [, file, source, example] of mappings) {
    if (source === "vue") {
      assert.equal(example, file)
      assert.ok(readFileSync(here("../.shadcn-vue/apps/v4/components/demo/" + file), "utf8"))
    } else {
      assert.equal(source, "react")
      assert.ok(examples.includes(example), example)
      used.add(example)
    }
  }
  assert.deepEqual(rows("./missing.tsv").flat().sort(), examples.filter(file => !used.has(file)).sort())
})

test("multiple native fixtures sharing a React example select distinct specimens", () => {
  const examples = new Map()
  for (const [, , source, example, selector] of rows("./demos.tsv")) {
    if (source !== "react") continue
    const selectors = examples.get(example) ?? []
    selectors.push(selector)
    examples.set(example, selectors)
  }
  for (const [example, selectors] of examples) {
    if (selectors.length === 1) continue
    assert.ok(selectors.every(Boolean), example)
    assert.equal(new Set(selectors).size, selectors.length, example)
  }
})

test("toggle group mappings have the native variant, orientation, selection mode and disabled state", () => {
  const mappings = rows("./demos.tsv")
  for (const [demo, variant, disabled] of [
    ["ToggleGroupDefaultDemo.vue", "default", false],
    ["ToggleGroupDemo.vue", "outline", false],
    ["ToggleGroupDisabledDemo.vue", "default", true],
  ]) {
    const [, , source, example] = mappings.find(([, file]) => file === demo)
    const prefix = source === "react" ? "./.shadcn-ui/apps/v4/examples/radix/" : "../.shadcn-vue/apps/v4/components/demo/"
    const fixture = readFileSync(here(prefix + example), "utf8")
    const tag = fixture.match(/<ToggleGroup\b[^>]*>/)?.[0]
    assert.ok(tag, demo)
    const prop = name => tag.match(new RegExp('\\b' + name + '="([^"]+)"'))?.[1]
    assert.equal(prop("variant") ?? "default", variant, demo)
    assert.equal(prop("orientation") ?? "horizontal", "horizontal", demo)
    assert.equal(prop("type"), "multiple", demo)
    assert.equal(/\bdisabled\b/.test(tag), disabled, demo)
  }
})

test("individual badge demos select their own variant from the React example", () => {
  for (const variant of ["Secondary", "Destructive", "Outline"]) {
    const row = rows("./demos.tsv").find(([, file]) => file === "Badge" + variant + ".vue")
    assert.deepEqual(row.slice(2), ["react", "badge-variants.tsx", "[data-slot=badge][data-variant=" + variant.toLowerCase() + "]"])
  }
})

test("every Vega drop has an owner and every fixture difference names its React example", () => {
  const key = (page, demo) => page + "/" + demo
  const mappings = new Map(rows("./demos.tsv").map(([page, demo, source, example]) => [key(page, demo), { source, example }]))
  const differences = new Set()
  const categories = new Set(["content", "width", "wrapper", "default state"])
  for (const [page, demo, example, changes, details, native] of rows("./demo-diff.tsv")) {
    const id = key(page, demo)
    assert.deepEqual(mappings.get(id), { source: "react", example }, id)
    assert.ok(!differences.has(id), id)
    differences.add(id)
    assert.ok(changes.split(", ").every(change => categories.has(change)), id)
    assert.ok(details && native, id)
  }
  const classified = new Set()
  for (const [page, demo, oldFloor, , score, , , , , , , owner, evidence, status] of rows("./vega-drops.tsv")) {
    const id = key(page, demo)
    assert.ok(!classified.has(id) && mappings.has(id), id)
    classified.add(id)
    assert.ok(status === undefined || (owner === "b" && status === "migrated"), id)
    if (owner === "a") {
      assert.ok(Number(score) >= Number(oldFloor), id)
    } else {
      assert.ok(Number(score) < Number(oldFloor), id)
      assert.ok(owner === "c" || (owner === "b" && differences.has(id) !== (status === "migrated")), id)
    }
    assert.ok(evidence, id)
  }
  assert.equal(classified.size, 168)
})

test("bold React menus retain the sidebar palette in both schemes", () => {
  for (const [ink, paper] of [["dark", "light"], ["light", "dark"]]) {
    const colors = { primary: ink, "primary-foreground": paper, "sidebar-accent": paper, "sidebar-accent-foreground": ink }
    applyBoldMenu(colors, "react")
    assert.deepEqual([colors.accent, colors["accent-foreground"], colors["sidebar-accent"], colors["sidebar-accent-foreground"]], [ink, paper, paper, ink])
    applyBoldMenu(colors, "vue")
    assert.deepEqual([colors["sidebar-accent"], colors["sidebar-accent-foreground"]], [ink, paper])
  }
})
