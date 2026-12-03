# React reference harness (VERDICT-REACT, D185)

`../run.sh [--style name] [--dark] [page ...]` runs the gallery verdict. The reference defaults
to the shadcn React Radix examples at 45bbf9ba. The fetch script installs a sparse copy in
`.shadcn-ui/`. The Vite page mounts the upstream example under its preset stylesheet and theme.
React and Vue use the same clock, font files, specimen width, capture and native scoring pipeline.

`demos.tsv` records the reference for every native gallery identifier. Matching names were derived
by converting the native name to kebab case, trying it with and without the final `-demo`, then
checking renamed examples and variants. The optional last column selects one specimen within
a published group, such as the secondary badge. A selector must match exactly one element.
A Vue row identifies a native example without a React twin, including the number-field, pin-input,
range-calendar, stepper and tags-input families. The run records
the selected example in `shoot.txt` and lists Vue fallbacks in `verdict.txt`.

The supported React inventory includes `apps/v4/examples/radix` and the Formisch, TanStack Form,
and React Hook Form examples in `apps/v4/registry/new-york-v4/examples`. The React Vite transform
resolves their new-york UI imports to `registry/bases/radix/ui`, so the selected preset styles the form.
`missing.tsv` lists each supported React example awaiting a native mapping. When adding a gallery
example, update both tables. After fetching the references, run
`node --test crates/shadcn/verdict/react/map.test.mjs` from the repository root.

The Vega audit at this pin records the 168 drops first observed in
[`vega-drops.tsv`](vega-drops.tsv). Class **a** marks the default toggle group whose
corrected mapping restored its floor. For class **b**, the native docs owner can look up
the React example, the authored differences and the native source in
[`demo-diff.tsv`](demo-diff.tsv). Once the fixture is verified, its original drop receives the
`migrated` status and its entry leaves the queue. The inventory test requires exactly one of the two.
Class **c** records the component difference visible
in the capture. A fixture can also have a docs change that does not explain its resting
score, such as the submitted value of a toggle. The table includes those changes.

The full native fixture and Chrome specimen both get a 768px outer frame. Each example
then applies its own width and layout. For example, React's command palette sets
`max-w-sm` and measures 384px inside that frame. The three single-badge mappings
capture individual elements of the published variants example.

The chart docs explicitly give the interactive card the full preview width.
The browser regression test checks the resulting plot, every bar, the two toggle
group variants and required images. The React aspect-ratio image is pinned by
SHA-256 in `fetch.sh`. A failed decode prevents the specimen from qualifying for a shot.
With Vite running, use `VERDICT_PORT=5500 node --test crates/shadcn/verdict/react/capture.test.mjs`.
