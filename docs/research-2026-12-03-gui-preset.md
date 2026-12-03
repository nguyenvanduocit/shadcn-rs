# GUI-PRESET research (2026-12-03)

Flutter keeps one inherited value and records each dependent on its provider.
Deactivation removes those reverse edges (references/flutter/packages/flutter/lib/src/widgets/framework.dart:4846,6433).
The provider asks updateShouldNotify before walking its dependents (:6445,6462).
Reparenting and removing an intermediate node have explicit regression cases
(packages/flutter/test/widgets/inherited_test.dart:167,197,254 in the Flutter git tree).
Retaining an old edge here would keep a row reachable and make a switch
visit rows that scrolled out. Reuse the source Wait whose drop removes its
slot, including when a setter loses ownership.

Flutter's default notification reaches the dependent element's build. For the
10k-row workload GUI needs only style resolve on mounted users. A Group
tracker plus one wait per mount already has that scope. Sharing resolved
typed writes also moves setter evaluation off the mount path. Keeping the
last resolved writes on each mount lets a leaving row hold an older version.
