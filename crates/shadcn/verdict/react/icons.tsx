import { HugeiconsIcon } from "@hugeicons/react"
import { choices } from "../design-system"

const library = choices().theme.iconLibrary
let icons: Record<string, any>
export async function loadIcons() {
  if (!["lucide", "tabler", "phosphor", "hugeicons", "remixicon"].includes(library))
    throw new Error("Unknown icon library " + library)
  const path = "/react/.shadcn-ui/apps/v4/registry/icons/__" + library + "__.ts"
  icons = await import(/* @vite-ignore */ path)
}
export function IconPlaceholder({ lucide, tabler, phosphor, hugeicons, remixicon, ...props }) {
  const name = ({ lucide, tabler, phosphor, hugeicons, remixicon })[library]
  if (!name) return null
  const Icon = icons[name]
  if (!Icon) return null // The pinned createIconLoader omits an unexported icon.
  return library === "hugeicons" ? <HugeiconsIcon icon={Icon} {...props} /> : <Icon {...props} />
}
