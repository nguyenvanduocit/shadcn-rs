# Caller-owned values in a mounted component

Vue synchronizes modelValue from the parent and emits update:modelValue on a controlled write (references/vuejs/packages/runtime-core/src/helpers/useModel.ts:45–56, 67–85). Its regression for #13524 exercises a child edit reverted before the parent update (references/vuejs/packages/runtime-core/__tests__/helpers/useModel.spec.ts:616–681). Caching the proposed value risks displaying an edit the parent refused.

Leptos preserves a dynamic source when converting MaybeSignal (references/leptos/reactive_graph/src/wrappers.rs:1293–1302). Its derived signal executes in the reader, with a separate untracked path (lines 371–395). The documented cost is repeated evaluation for repeated reads (lines 106–120).

Leptos also documents a lifetime failure in references/leptos/reactive_graph/src/owner.rs:303–314. A long-lived owner used to accumulate IDs for already-disposed arena entries. For this bind, the instance scope can own the getter handle and release it at unmount. No global subscriber list is needed.

For ADR-0026 the component engine can retain the getter and invoke it in the consuming text or attribute binding. The workload is one mounted counter among independent bindings. A refused write must leave caller state authoritative, and steady frames must do no getter work. Revisit caching if measured getter work across multiple consumers justifies another reactive node.
