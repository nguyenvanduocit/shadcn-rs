import { createRoot } from "react-dom/client"
import { flushSync } from "react-dom"
import { Tooltip } from "radix-ui"
import { loadIcons } from "./icons"

export async function mountExample(name: string, specimen: HTMLElement) {
  if (!/^[a-z0-9-]+$/.test(name)) throw new Error("Invalid React example name")
  await loadIcons()
  const directory = /^form-(formisch|tanstack|rhf)-[a-z]+$/.test(name)
    ? "registry/new-york-v4/examples"
    : "examples/radix"
  const path = "/react/.shadcn-ui/apps/v4/" + directory + "/" + name + ".tsx"
  const module = await import(/* @vite-ignore */ path)
  const exports = Object.values(module).filter(value => typeof value === "function")
  const Demo = module.default ?? (exports.length === 1 && exports[0])
  if (!Demo) throw new Error("Ambiguous React example exports: " + Object.keys(module))
  const root = createRoot(specimen, { onUncaughtError(error) { specimen.dataset.error = String(error) } })
  flushSync(() => root.render(<Tooltip.Provider><Demo /></Tooltip.Provider>))
}
