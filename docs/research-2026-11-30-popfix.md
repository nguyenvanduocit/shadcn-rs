# POPFIX placement identity

Reka's Radix-style Popper publishes the mounted element from a ref
(`references/reka-ui/packages/core/src/Popper/PopperAnchor.vue:29-35`).
Content passes that reference to Floating UI while present
(`PopperContent.vue:351-361` in the same directory). Its scoped-anchor test
compares actual element identities across nested roots
(`PopperRootContext.test.ts:26-39`).

Compose passes a LayoutCoordinates object to geometry consumers. Its parent
and attachment status belong to those coordinates
(`references/androidx/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/layout/LayoutCoordinates.kt:40-49`).
A lookup by a reusable row key cannot express detachment of a particular mount.

D132 permits the owner to reattach a reference across mounts. Resolve its
first live carrier in the current frame, subject to the alignment subtree.
Exit copies relinquish their names when the exit starts. The frame indexes
carriers in placement order so layout and accessibility agree after a
replacement, including while both mounts are painted. Keep the existing
declarer and layer-origin fallbacks.
