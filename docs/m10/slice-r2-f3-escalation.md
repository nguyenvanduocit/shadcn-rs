# SLICE F3 escalation and ruling

The ordinary cold frame settled successfully after a scheme switch even though the select trigger kept its light border. It reruns rendering against forked state. A run-once component's render returns the description built at setup, including any colours captured at mount.

ADR-0026 gives setup one execution per mount. Running it a second time creates new state. For example, a select with a default value can acquire a different selection through input. Repeating its initializer would compare the user's current selection with the original default. Setup can also write through an external `Rc<Cell<_>>`, as the slice mount probes do. The reactive fork cannot roll that write back.

D118 uses two independent scenarios. Drive the live fixture through the change, initialize the reference fixture with the resulting controlled inputs, settle each, and compare the output relevant to the contract. This caught the stale select border and the combobox row colours. The scenario author supplies the target inputs and chooses the observations.

D119/ADR-0041 proposes recording the sources and identifiers created during setup and adopting them during a rebuild in the fork. K8 would need to distinguish mutable state to preserve from derived data that must be rebuilt. A signal can hold a callback, a row builder or props containing either. Reusing the whole signal could reproduce the stale closure in the reference. External mutations during setup also need an isolation rule.

The orchestrator retained D118 for SLICE and PORT release criterion C1. ADR-0041 remains proposed for K8. A fixture whose relevant state cannot be represented independently would provide evidence to revisit that choice.
