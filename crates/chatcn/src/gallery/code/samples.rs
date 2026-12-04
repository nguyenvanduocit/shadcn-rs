//! Sample data the Code pages share: a pagination change across six files, as an agent would write it.

use crate::code::{ChangedFile, DiffFile, FileStatus, diff_text};

/// `src/lib/runs.ts` before the change.
pub const RUNS_BEFORE: &str = "import { and, desc, eq } from \"drizzle-orm\"
import { db } from \"@/db\"
import { runs } from \"@/db/schema\"
import { runsCache } from \"./legacy-runs-cache\"

export type RunStatus = \"queued\" | \"running\" | \"passed\" | \"failed\"

export interface Run {
  id: string
  projectId: string
  status: RunStatus
  durationMs: number | null
  createdAt: Date
}

export async function getRuns(projectId: string): Promise<Run[]> {
  const cached = runsCache.get(projectId)
  if (cached) return cached
  const rows = await db
    .select()
    .from(runs)
    .where(eq(runs.projectId, projectId))
    .orderBy(desc(runs.createdAt))

  runsCache.set(projectId, rows)
  return rows
}

export async function getRun(projectId: string, id: string): Promise<Run | undefined> {
  const [row] = await db
    .select()
    .from(runs)
    .where(and(eq(runs.projectId, projectId), eq(runs.id, id)))
  return row
}

export function formatDuration(ms: number | null) {
  if (ms === null) return \"Running\"
  if (ms < 1000) return `${ms} ms`
  return `${(ms / 1000).toFixed(1)} s`
}
";

/// `src/lib/runs.ts` after the change.
pub const RUNS_AFTER: &str = "import { and, desc, eq, lt } from \"drizzle-orm\"
import { db } from \"@/db\"
import { runs } from \"@/db/schema\"

export type RunStatus = \"queued\" | \"running\" | \"passed\" | \"failed\"

export interface Run {
  id: string
  projectId: string
  status: RunStatus
  durationMs: number | null
  createdAt: Date
}

export interface RunsPage {
  runs: Run[]
  nextCursor: string | null
}

const PAGE_SIZE = 20

export async function getRuns(
  projectId: string,
  { cursor, limit = PAGE_SIZE }: { cursor?: string; limit?: number } = {},
): Promise<RunsPage> {
  const rows = await db
    .select()
    .from(runs)
    .where(
      cursor
        ? and(eq(runs.projectId, projectId), lt(runs.createdAt, new Date(cursor)))
        : eq(runs.projectId, projectId),
    )
    .orderBy(desc(runs.createdAt))
    .limit(limit + 1)

  const hasMore = rows.length > limit
  const page = hasMore ? rows.slice(0, limit) : rows
  const last = page[page.length - 1]
  return { runs: page, nextCursor: hasMore && last ? last.createdAt.toISOString() : null }
}

export async function getRun(projectId: string, id: string): Promise<Run | undefined> {
  const [row] = await db
    .select()
    .from(runs)
    .where(and(eq(runs.projectId, projectId), eq(runs.id, id)))
  return row
}

export function formatDuration(ms: number | null) {
  if (ms === null) return \"Running\"
  if (ms < 1000) return `${ms} ms`
  if (ms < 60_000) return `${(ms / 1000).toFixed(1)} s`
  return `${Math.floor(ms / 60_000)} m ${Math.round((ms % 60_000) / 1000)} s`
}
";

/// The runs file as a diff.
#[must_use]
pub fn runs_file() -> DiffFile {
    diff_text(RUNS_BEFORE, RUNS_AFTER, "src/lib/runs.ts", 3)
}

/// A unified patch of a small edit, for streaming demos.
pub const PATCH: &str = "diff --git a/src/app/runs/page.tsx b/src/app/runs/page.tsx
--- a/src/app/runs/page.tsx
+++ b/src/app/runs/page.tsx
@@ -1,7 +1,8 @@
 import { getRuns } from \"@/lib/runs\"
-import { RunTable } from \"./run-table\"
+import { RunTable } from \"./run-table\"
+import { LoadMore } from \"./load-more\"

 export default async function RunsPage({ params }: { params: { projectId: string } }) {
-  const runs = await getRuns(params.projectId)
-  return <RunTable runs={runs} />
+  const page = await getRuns(params.projectId)
+  return <RunTable runs={page.runs} footer={<LoadMore cursor={page.nextCursor} />} />
 }
@@ -14,2 +15,3 @@ export const metadata = {
   title: \"Runs\",
+  description: \"Every run in the project, newest first\",
 }
";

/// The six files of the change.
#[must_use]
pub fn changed() -> Vec<ChangedFile> {
    let runs = runs_file().changed();
    vec![
        runs,
        ChangedFile::new("src/app/runs/page.tsx", FileStatus::Modified, 4, 2),
        ChangedFile::new("src/app/runs/load-more.tsx", FileStatus::Added, 36, 0),
        ChangedFile::new(
            "src/app/api/projects/[projectId]/runs/route.ts",
            FileStatus::Added,
            11,
            0,
        ),
        ChangedFile::new("src/app/runs/run-row.tsx", FileStatus::Renamed, 1, 0)
            .old_path(Some("src/app/runs/row.tsx".to_owned())),
        ChangedFile::new("src/lib/legacy-runs-cache.ts", FileStatus::Deleted, 0, 12),
    ]
}
