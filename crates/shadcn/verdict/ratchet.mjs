// Ratchet the vega verdict from a full run, by machine: raise each crates/shadcn/verdict/baseline/vega.tsv row
// and floor.tsv's vega line to what the run scored. A row only rises (max of the committed score and the run's,
// one decimal); the floor becomes the run's score when higher. Comments and row order are kept.
//
// Only a full default run may ratchet (run.sh's own rule for the floor): every page, light, the style's default
// theme, the default tolerance, every demo judged. Everything is read and checked first; the two files are
// written only when every check passes, so a refused run leaves both as they were.
//
// Run from the repo root after a full default run.sh:
//   node crates/shadcn/verdict/ratchet.mjs "$CARGO_TARGET_DIR"/shadcn-verdict/vega/all/verdict.json \
//     "$CARGO_TARGET_DIR"/shadcn-verdict/vega/all/verdict.txt crates/shadcn/verdict/baseline/vega.tsv crates/shadcn/verdict/floor.tsv
// run.json is read from verdict.json's directory. Tested by ratchet.test.mjs (`node --test crates/shadcn/verdict`).
import * as nodeFs from "node:fs"
import { dirname, join } from "node:path"
import { pathToFileURL } from "node:url"

// The summary line gallery's verdict prints for the default tolerance (verdict::Tolerance::default()): a run
// that forgave more or less is not the run the baseline holds for.
export const DEFAULT_TOLERANCE = "tolerance --color=48 --shift=1 --size=1"

/// The ratcheted baseline and floor texts from one run's texts; throws, naming why, when the run is not a full
/// default run of every baseline row. Pure: it reads and writes nothing.
export function ratchet({ json, txt, run, tsv, floor, style = "vega" }) {
  const meta = JSON.parse(run)
  if (meta.style !== style) throw new Error(`run.json: style ${meta.style}, not ${style}`)
  if (meta.pages !== "all") throw new Error(`run.json: pages ${meta.pages}, not a full run`)
  if (meta.dark !== false) throw new Error("run.json: a dark run; the baseline holds for light")
  if (meta.chosen !== "") throw new Error(`run.json: theme choices ${meta.chosen}; the baseline holds for the style's defaults`)
  // A run that did not complete: a demo listed but not shot. (`status` alone cannot tell: run.sh also sets it to 1
  // for a complete run with a demo below the last run or the baseline, which the max below already keeps.)
  if (!Number.isInteger(meta.demos) || meta.demos < 1) throw new Error(`run.json: demos ${meta.demos}`)
  if (meta.shot !== meta.demos) throw new Error(`run.json: ${meta.shot} of ${meta.demos} demos shot, the run did not complete`)

  const summary = txt.match(/^score (\d+)\/100 over (\d+) demos: .*?, (\d+) not judged;/m)
  if (!summary) throw new Error("verdict.txt: no full score line (score N/100 over M demos: …, K not judged;)")
  const [score, judged, notJudged] = summary.slice(1).map(Number)
  if (notJudged !== 0) throw new Error(`verdict.txt: ${notJudged} demos not judged`)
  if (!txt.split("\n").includes(DEFAULT_TOLERANCE)) throw new Error("verdict.txt: not the default tolerance")
  if (!new RegExp(`^style ${style} scheme light `, "m").test(txt)) throw new Error(`verdict.txt: not ${style}, light`)

  const scored = JSON.parse(json)
  if (!Array.isArray(scored)) throw new Error("verdict.json: not a list of demos")
  const runScores = new Map(scored.map(d => [d.page + "\t" + d.demo, d.score]))
  if (runScores.size !== scored.length) throw new Error("verdict.json: a demo scored twice")
  if (scored.length !== judged) throw new Error(`verdict.json has ${scored.length} demos, verdict.txt ${judged}`)
  if (judged !== meta.demos) throw new Error(`verdict.txt judged ${judged} demos, run.json lists ${meta.demos}`)

  let raised = 0, rows = 0
  const seen = new Set()
  const lines = tsv.split("\n").map(line => {
    if (!line || line.startsWith("#")) return line
    const [page, demo, committed] = line.split("\t")
    const key = page + "\t" + demo
    rows++
    seen.add(key)
    const now = runScores.get(key)
    if (typeof now !== "number" || !Number.isFinite(now)) throw new Error("not scored: " + page + "/" + demo)
    // `Number("")` is 0: an empty or missing cell is refused, not read as a score.
    const old = committed === undefined || committed.trim() === "" ? NaN : Number(committed)
    if (!Number.isFinite(old)) throw new Error("baseline: no score for " + page + "/" + demo)
    if (Number(now.toFixed(1)) > old) { raised++; return [page, demo, now.toFixed(1)].join("\t") }
    return line
  })
  if (rows !== judged) throw new Error(`the baseline has ${rows} rows, the run ${judged} demos`)
  for (const key of runScores.keys()) if (!seen.has(key)) throw new Error("no baseline row for " + key.replace("\t", "/"))

  let floored
  const floorLines = floor.split("\n").map(l => {
    const [s, v] = l.split("\t")
    if (s !== style) return l
    const was = v === undefined || v.trim() === "" ? NaN : Number(v)
    if (!Number.isFinite(was)) throw new Error(`floor.tsv: no score on the ${style} line`)
    floored = Math.max(was, score)
    return score > was ? style + "\t" + score : l
  })
  if (floored === undefined) throw new Error(`floor.tsv: no ${style} line`)
  return { tsv: lines.join("\n"), floor: floorLines.join("\n"), rows, raised, score, floored }
}

/// Read the four files and run.json, ratchet, and only then write the baseline and the floor.
export function main(argv, fs = nodeFs) {
  const [json, txt, tsv, floorTsv] = argv
  if (!floorTsv) throw new Error("usage: ratchet.mjs verdict.json verdict.txt baseline.tsv floor.tsv")
  const out = ratchet({
    json: fs.readFileSync(json, "utf8"),
    txt: fs.readFileSync(txt, "utf8"),
    run: fs.readFileSync(join(dirname(json), "run.json"), "utf8"),
    tsv: fs.readFileSync(tsv, "utf8"),
    floor: fs.readFileSync(floorTsv, "utf8"),
  })
  fs.writeFileSync(tsv, out.tsv)
  fs.writeFileSync(floorTsv, out.floor)
  return out
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const out = main(process.argv.slice(2))
  console.log("rows " + out.rows + ", raised " + out.raised + ", score " + out.score + ", floor " + out.floored)
}
