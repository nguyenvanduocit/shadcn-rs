# FIELD-QUALIFIED-NAMES r3, Claude verify (copied by the orchestrator)

PASS. The r2 finding is FIXED under D395 and the r2 NIT is addressed. Nothing new was introduced by r3.

**Repro.** Each session ran on a fresh thread with its own pool. The pages were mounted at one router call site,
`once::component(ROUTES[i].1)`. The tests passed 2/2 plain and with `GUI_COLD_CHECK=1`.
- **Unnamed table:** one site, kind `37ec0d73f3d3c585` and code `d8ee18a36f38efa4`, in every session. The orders
  were home-only, settings-only, home,settings and settings,home. This is the merge D395 accepts.
- **Named routes:** home is code `e52c1b0814c1e4f1` and settings is code `16443cd4f5904607`. Each is the same in every
  session and order.

**The NIT is addressed.** `kind_of(ty, label, file)` hashes the scrubbed file. The unnamed fn-pointer kind changed
from r2's file-free `25b3fd2a05e07ba8` to `37ec0d73f3d3c585`.

**`code_of`** hashes the TypeId through the fixed FNV hasher, then the label, file, line and col. It has no `ord` and
no fn address.

The engineer's filtered tests pass 15/15: the `class8_*` tests, `an_owners_kind_is_its_site_names_kind`, and the two
`class13_*` tests.
