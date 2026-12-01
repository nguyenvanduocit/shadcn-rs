import { fileURLToPath } from "node:url"
import tailwindcss from "@tailwindcss/vite"
import vue from "@vitejs/plugin-vue"
import AutoImport from "unplugin-auto-import/vite"
import { defineConfig } from "vite"

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url))

// run.sh's port (`VERDICT_PORT`, 5298 when unset), so a clone can serve its own tree beside the checkout's.
const port = Number(process.env.VERDICT_PORT ?? 5298)

export default defineConfig({
  plugins: [
    // Which tree this server serves: run.sh shoots a tree only from its own server,
    // never from one another checkout or clone started on the same port.
    {
      name: "verdict-root",
      configureServer(server) {
        server.middlewares.use("/__verdict_root", (_req, res) => res.end(here(".")))
      },
    },
    vue(),
    tailwindcss(),
    // The demos are written for Nuxt, which imports Vue's and VueUse's
    // functions (`ref`, `computed`, `useMediaQuery`) without an import line.
    // The base components read the picker's choices (IconPlaceholder's
    // `iconLibrary`) from a Nuxt composable of apps/v4, which is not in the
    // checkout: design-system.ts answers it from the page's query.
    AutoImport({
      imports: ["vue", "@vueuse/core", { [here("./design-system.ts")]: ["useDesignSystemSearchParams"] }],
      dts: false,
    }),
  ],
  resolve: {
    alias: [
      // A style is the base components (`registry/bases/reka/ui`, written in
      // `cn-*` classes) under `.style-<name>` (registry/styles/style-<name>.css),
      // as shadcn's previews render it (design-system-provider.tsx). The demos
      // import new-york-v4's components, a base's or a style's built copy
      // (`styles/reka-nova`): every one renders the base component of the same
      // name, so the page's style class alone decides the look.
      {
        find: /^@\/(?:registry\/(?:new-york-v4|bases\/[^/]+)|styles\/[^/]+)\/ui\//,
        replacement: `${here("./.shadcn-vue/apps/v4/registry/bases/reka/ui")}/`,
      },
      // Nuxt's component barrel, for the demos that import NuxtLink from it.
      { find: "#components", replacement: here("./nuxt-components.ts") },
      // shadcn-vue's demos import `@/registry/...`, rooted at its apps/v4.
      { find: "@", replacement: here("./.shadcn-vue/apps/v4") },
    ],
  },
  server: {
    host: "127.0.0.1",
    port,
    strictPort: true,
    // An error overlay would be shot as if it were the demo; shoot.mjs reports errors instead.
    hmr: { overlay: false },
    // The fonts are the GUI's own, so text is set in the same faces on both sides.
    fs: { allow: [here("."), here("../../gui/assets")] },
  },
})
