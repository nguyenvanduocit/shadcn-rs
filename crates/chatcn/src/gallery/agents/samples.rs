//! Sample data the Agents pages share: sources, an edit, a read, matches.

use gui::prelude::*;
use gui::{Div, div};

use crate::agents::{CodeMatch, Source};

/// A column `width` wide with `gap` between its children.
#[must_use]
pub fn stack(width: f32, gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
        .width(width)
}

/// Five web sources about a loading boundary.
#[must_use]
pub fn sources() -> Vec<Source> {
    [
        (
            "https://nextjs.org/docs/app/api-reference/file-conventions/loading",
            "loading.js file convention",
            "loading.js nests inside layout.js and wraps the page and its children in a Suspense boundary.",
        ),
        (
            "https://react.dev/reference/react/use",
            "use, React reference",
            "Called with a promise, the component suspends until it resolves.",
        ),
        (
            "https://github.com/vercel/next.js/discussions/50120",
            "Why is my loading.tsx not showing?",
            "Data awaited in a layout blocks rendering before the loading boundary.",
        ),
        (
            "https://vercel.com/blog/instant-loading-states",
            "Instant loading states in the App Router",
            "Show useful UI at once while the rest of the route streams in.",
        ),
        (
            "https://web.dev/articles/optimize-ttfb",
            "Optimize Time to First Byte",
            "A slow first byte delays every metric after it; stream the shell early.",
        ),
    ]
    .into_iter()
    .map(|(url, title, snippet)| {
        Source::new(url)
            .title(Some(title.to_owned()))
            .snippet(Some(snippet.to_owned()))
    })
    .collect()
}

/// A layout before an edit.
pub const LAYOUT_BEFORE: &str = "export default async function RunsLayout({ children }: LayoutProps) {
  const projects = await getProjects()
  return (
    <section className=\"flex min-h-dvh flex-col\">
      <RunsHeader projects={projects} />
      {children}";

/// The layout after it.
pub const LAYOUT_AFTER: &str = "export default function RunsLayout({ children }: LayoutProps) {
  const projects = getProjects()
  return (
    <section className=\"flex min-h-dvh flex-col\">
      <Suspense fallback={<RunsHeaderSkeleton />}>
        <RunsHeader projects={projects} />
      </Suspense>
      {children}";

/// A file the agent reads.
pub const LAYOUT_FILE: &str = "import { notFound } from \"next/navigation\"
import { RunsHeader } from \"@/components/runs-header\"
import { RunsSidebar } from \"@/components/runs-sidebar\"
import { getProjects } from \"@/lib/projects\"
import { getSession } from \"@/lib/session\"

export default async function RunsLayout({ children }: LayoutProps) {
  const session = await getSession()
  if (!session) notFound()

  const projects = await getProjects(session.teamId)
  const pinned = projects.filter((project) => project.pinned)

  return (
    <div className=\"flex min-h-dvh\">
      <RunsSidebar projects={projects} pinned={pinned} />
      <main className=\"flex-1\">
        <RunsHeader projects={projects} />
        {children}
      </main>
    </div>
  )
}
";

/// A grep's matches.
#[must_use]
pub fn matches() -> Vec<CodeMatch> {
    vec![
        CodeMatch::new(
            "src/app/runs/layout.tsx",
            Some(5),
            Some("const projects = await getProjects()".into()),
        ),
        CodeMatch::new(
            "src/app/settings/page.tsx",
            Some(12),
            Some("const [projects, user] = await Promise.all([getProjects(), getUser()])".into()),
        ),
        CodeMatch::new(
            "src/components/project-switcher.tsx",
            Some(8),
            Some("// getProjects() is called by the layout and passed down".into()),
        ),
        CodeMatch::new(
            "src/components/project-switcher.tsx",
            Some(31),
            Some("const fresh = await getProjects({ revalidate: 0 })".into()),
        ),
        CodeMatch::new(
            "src/lib/projects.ts",
            Some(3),
            Some("export async function getProjects(options?: { revalidate?: number }) {".into()),
        ),
    ]
}
