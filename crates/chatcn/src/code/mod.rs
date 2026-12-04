//! Code: the elements of chatcn's Code category. Callers write `chatcn::code::diff_viewer(...)`.
//!
//! [`diff`](self) holds the diff model the diff viewer and the review elements read (`parse_patch`,
//! `diff_text`, `apply_hunks`, ...). A batch adds, per element, one private `mod <element>;` and one `pub use`
//! naming its public items (no globs).

mod diff;
mod glyphs;
mod parts;

pub use diff::{
    DiffFile, DiffGap, DiffHunk, HunkDecision, HunkDecisions, SplitRow, WordSegment, apply_hunks, create_patch,
    diff_gaps, diff_stats, diff_text, diff_words, format_patch, gap_lines, pairs, parse_patch, split_rows,
};
pub use parts::{ChangedFile, FileStatus, format_bytes, format_ms};

mod changed_files;
pub use changed_files::{ChangedFiles, ChangedFilesProps, ChangedFilesVariant, changed_files};
mod diff_viewer;
pub use diff_viewer::{DiffTone, DiffView, DiffViewer, DiffViewerProps, DiffViewerVariant, diff_viewer};
mod commit_card;
pub use commit_card::{CommitCard, CommitCardProps, CommitCardState, CommitKind, commit_card};
mod file_tree;
pub use file_tree::{
    FileTree, FileTreeNode, FileTreeProps, TreeMarkers, TreeRow, VIRTUALIZE_ABOVE, Virtualize, file_icon_for,
    file_tree, flatten_tree, folder_paths,
};
mod terminal;
pub use terminal::{Terminal, TerminalProps, terminal};
mod stack_trace;
pub use stack_trace::{
    ParsedStack, StackFrame, StackTrace, StackTraceProps, StackTraceVariant, parse_stack_trace, stack_trace,
};
mod ci_checks;
pub use ci_checks::{CheckFix, CheckStatus, CiCheck, CiChecks, CiChecksProps, FixPhase, ci_checks};
mod environment_variables;
pub use environment_variables::{
    EnvironmentVariable, EnvironmentVariables, EnvironmentVariablesProps, MASK, PUBLIC_PREFIXES, environment_variables,
};
mod findings_report;
pub use findings_report::{
    Finding, FindingKind, FindingStatus, FindingsFilter, FindingsReport, FindingsReportProps, ScanStatus, Severity,
    findings_report,
};
mod package_info;
pub use package_info::{
    DependencyChange, PackageChange, PackageDependency, PackageInfo, PackageInfoProps, PackageState, change_of,
    package_info,
};
mod preview_toolbar;
pub use preview_toolbar::{
    PreviewSelectionProps, PreviewTool, PreviewToolbar, PreviewToolbarProps, SelectionVariant, ToolbarPosition,
    preview_selection, preview_toolbar,
};
mod schema_display;
pub use schema_display::{
    HttpMethod, SchemaDisplayProps, SchemaField, SchemaParameter, open_to, parameter_fields, schema_display,
    schema_fields, visible_fields,
};
mod sandbox;
pub use sandbox::{PortState, Sandbox, SandboxPort, SandboxProps, SandboxStatus, format_uptime, sandbox};
mod test_results;
pub use test_results::{TestCase, TestError, TestFilter, TestResults, TestResultsProps, TestStatus, test_results};
mod agent_commits;
pub use agent_commits::{
    AgentCommit, AgentCommits, AgentCommitsProps, AgentCommitsStatus, AgentRevertJob, agent_commits, revert_set,
    shared_file,
};
mod review_comment;
pub use review_comment::{
    DismissReason, ExcerptPart, ExcerptRow, ReviewAuthor, ReviewAuthorKind, ReviewComment, ReviewCommentProps,
    ReviewCommentState, ReviewReply, ReviewSeverity, excerpt_rows, review_comment,
};
mod request_inspector;
pub use request_inspector::{
    HttpRequest, HttpResponse, RequestInspector, RequestInspectorProps, RequestPhase, RequestStatus, RequestTab,
    RequestTiming, SECRET_HEADERS, WaterfallBar, curl_command, duration, reason_phrase, request_inspector, split_url,
    waterfall,
};
