use bb_wire::timeline::FileChange;

use crate::file_change::{FileChangeAction, file_change_action, is_patch_metadata_line};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderablePatchText {
    pub disable_line_numbers: bool,
    pub patch: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SyntheticAction {
    Created,
    Deleted,
}

fn split_patch_lines(diff: &str) -> Vec<String> {
    let normalized = diff.replace("\r\n", "\n");
    if normalized.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = normalized.split('\n').map(str::to_owned).collect();
    if lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

fn patch_body_lines(diff: Option<&str>) -> Vec<String> {
    diff.filter(|diff| !diff.is_empty())
        .map(split_patch_lines)
        .unwrap_or_default()
        .into_iter()
        .filter(|line| !is_patch_metadata_line(line))
        .collect()
}

fn normalize_patch_path(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches('/').to_owned()
}

fn synthetic_body_lines(lines: &[String], action: SyntheticAction) -> Vec<String> {
    let (content, opposite) = match action {
        SyntheticAction::Created => ('+', '-'),
        SyntheticAction::Deleted => ('-', '+'),
    };
    lines
        .iter()
        .filter_map(|line| {
            if line.starts_with(content) {
                Some(line.clone())
            } else if line.starts_with(opposite) || line.starts_with(' ') {
                None
            } else {
                Some(format!("{content}{line}"))
            }
        })
        .collect()
}

fn to_synthetic_patch(change: &FileChange, action: SyntheticAction) -> Option<String> {
    let lines = patch_body_lines(change.diff.as_deref());
    if lines.is_empty() {
        return None;
    }
    let path = normalize_patch_path(&change.path);
    let (from, to) = match action {
        SyntheticAction::Created => ("/dev/null".to_owned(), format!("b/{path}")),
        SyntheticAction::Deleted => (format!("a/{path}"), "/dev/null".to_owned()),
    };
    let body = synthetic_body_lines(&lines, action);
    if body.is_empty() {
        return None;
    }
    let (old_count, new_count) = match action {
        SyntheticAction::Created => (0, body.len()),
        SyntheticAction::Deleted => (body.len(), 0),
    };
    Some(format!(
        "diff --git a/{path} b/{path}\n--- {from}\n+++ {to}\n@@ -1,{old_count} +1,{new_count} @@\n{}\n",
        body.join("\n")
    ))
}

fn to_synthetic_update_patch(change: &FileChange) -> Option<String> {
    let body = patch_body_lines(change.diff.as_deref());
    if !body
        .iter()
        .any(|line| line.starts_with('+') || line.starts_with('-'))
    {
        return None;
    }
    let path = normalize_patch_path(change.move_path.as_deref().unwrap_or(&change.path));
    let removed = body.iter().filter(|line| line.starts_with('-')).count();
    let added = body.iter().filter(|line| line.starts_with('+')).count();
    Some(format!(
        "diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -1,{} +1,{} @@\n{}\n",
        removed.max(1),
        added.max(1),
        body.join("\n")
    ))
}

pub fn renderable_patch_text(change: &FileChange) -> Option<RenderablePatchText> {
    if let Some(patch) = change
        .diff
        .as_deref()
        .filter(|patch| !patch.trim().is_empty())
    {
        let trimmed = patch.trim_end();
        if trimmed.starts_with("diff --git")
            || (trimmed.contains("--- ") && trimmed.contains("+++ ") && trimmed.contains("@@"))
        {
            return Some(RenderablePatchText {
                patch: patch.to_owned(),
                disable_line_numbers: false,
            });
        }
        if patch.contains("@@") {
            let path = normalize_patch_path(change.move_path.as_deref().unwrap_or(&change.path));
            return Some(RenderablePatchText {
                patch: format!(
                    "diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n{}\n",
                    patch.trim_end()
                ),
                disable_line_numbers: false,
            });
        }
    }
    let synthetic = match file_change_action(change) {
        FileChangeAction::Created => to_synthetic_patch(change, SyntheticAction::Created),
        FileChangeAction::Deleted => to_synthetic_patch(change, SyntheticAction::Deleted),
        FileChangeAction::Edited | FileChangeAction::Renamed => None,
    }
    .or_else(|| to_synthetic_update_patch(change))?;
    Some(RenderablePatchText {
        patch: synthetic,
        disable_line_numbers: true,
    })
}

pub fn plain_diff_fallback(change: &FileChange, has_renderable_patch: bool) -> Option<String> {
    if has_renderable_patch {
        return None;
    }
    change
        .diff
        .as_deref()
        .map(str::trim_end)
        .filter(|diff| !diff.is_empty())
        .map(str::to_owned)
}

pub use bb_diff::{PatchFile, PatchHunk, PatchLine, PatchLineKind, parse_hunk_header};

pub fn parse_unified_patch(patch: &str) -> Vec<PatchFile> {
    bb_diff::parse_display_patch(patch)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderableDiff {
    pub disable_line_numbers: bool,
    pub files: Vec<PatchFile>,
}

pub fn renderable_diff(change: &FileChange) -> Option<RenderableDiff> {
    let text = renderable_patch_text(change)?;
    let files = parse_unified_patch(&text.patch);
    let files = if text.disable_line_numbers {
        files
            .into_iter()
            .map(|mut file| {
                for line in file.hunks.iter_mut().flat_map(|hunk| hunk.lines.iter_mut()) {
                    line.old_line = None;
                    line.new_line = None;
                }
                file
            })
            .collect()
    } else {
        files
    };
    Some(RenderableDiff {
        disable_line_numbers: text.disable_line_numbers,
        files,
    })
}

#[cfg(test)]
mod tests {
    use bb_wire::timeline::DiffStats;

    use super::*;

    fn change(path: &str, kind: &str, diff: Option<&str>) -> FileChange {
        FileChange {
            path: path.into(),
            kind: Some(kind.into()),
            move_path: None,
            diff: diff.map(Into::into),
            diff_stats: DiffStats::default(),
        }
    }

    #[test]
    fn keeps_full_git_patches_verbatim() {
        let patch = "diff --git a/a.ts b/a.ts\n--- a/a.ts\n+++ b/a.ts\n@@ -1 +1 @@\n-x\n+y\n";
        let text = renderable_patch_text(&change("a.ts", "update", Some(patch))).unwrap();
        assert_eq!(text.patch, patch);
        assert!(!text.disable_line_numbers);
    }

    #[test]
    fn wraps_bare_hunks_with_headers() {
        let text = renderable_patch_text(&change(
            "\\src\\a.ts",
            "update",
            Some("@@ -3,2 +3,2 @@\n a\n-b\n+c\n"),
        ))
        .unwrap();
        assert_eq!(
            text.patch,
            "diff --git a/src/a.ts b/src/a.ts\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -3,2 +3,2 @@\n a\n-b\n+c\n"
        );
        let files = parse_unified_patch(&text.patch);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].display_path(), Some("src/a.ts"));
        let lines = &files[0].hunks[0].lines;
        assert_eq!(
            lines
                .iter()
                .map(|line| (line.kind, line.old_line, line.new_line))
                .collect::<Vec<_>>(),
            vec![
                (PatchLineKind::Context, Some(3), Some(3)),
                (PatchLineKind::Removed, Some(4), None),
                (PatchLineKind::Added, None, Some(4)),
            ]
        );
    }

    #[test]
    fn synthesizes_created_and_deleted_patches() {
        let created = renderable_patch_text(&change("/new.md", "add", Some("one\ntwo\n"))).unwrap();
        assert_eq!(
            created.patch,
            "diff --git a/new.md b/new.md\n--- /dev/null\n+++ b/new.md\n@@ -1,0 +1,2 @@\n+one\n+two\n"
        );
        assert!(created.disable_line_numbers);
        let deleted =
            renderable_patch_text(&change("old.md", "delete", Some("-gone\n kept\n"))).unwrap();
        assert_eq!(
            deleted.patch,
            "diff --git a/old.md b/old.md\n--- a/old.md\n+++ /dev/null\n@@ -1,1 +1,0 @@\n-gone\n"
        );
        let parsed = renderable_diff(&change("/new.md", "add", Some("one\ntwo\n"))).unwrap();
        assert!(parsed.files[0].is_new);
        assert_eq!(parsed.files[0].stats(), (2, 0));
        assert!(
            parsed.files[0].hunks[0]
                .lines
                .iter()
                .all(|line| line.new_line.is_none())
        );
    }

    #[test]
    fn synthesizes_update_patches_and_falls_back_to_plain_text() {
        let update =
            renderable_patch_text(&change("a.ts", "update", Some("-before\n+after"))).unwrap();
        assert_eq!(
            update.patch,
            "diff --git a/a.ts b/a.ts\n--- a/a.ts\n+++ b/a.ts\n@@ -1,1 +1,1 @@\n-before\n+after\n"
        );
        let plain = change("a.ts", "update", Some("just text\n"));
        assert_eq!(renderable_patch_text(&plain), None);
        assert_eq!(
            plain_diff_fallback(&plain, false).as_deref(),
            Some("just text")
        );
        assert_eq!(plain_diff_fallback(&plain, true), None);
        assert_eq!(renderable_patch_text(&change("a.ts", "update", None)), None);
    }

    #[test]
    fn ends_hunks_by_line_counts() {
        let patch = "--- a/one.txt\n+++ b/one.txt\n@@ -1 +1 @@\n-a\n+b\n--- a/two.txt\n+++ b/two.txt\n@@ -1,2 +1 @@\n-x\n y\n";
        let files = parse_unified_patch(patch);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].hunks[0].lines.len(), 2);
        assert_eq!(files[0].display_path(), Some("one.txt"));
        assert_eq!(files[1].display_path(), Some("two.txt"));
        assert_eq!(files[1].stats(), (0, 1));
    }

    #[test]
    fn parses_multi_file_patches_with_metadata() {
        let patch = "diff --git a/old.rs b/new.rs\nsimilarity index 90%\nrename from old.rs\nrename to new.rs\n--- a/old.rs\n+++ b/new.rs\n@@ -10,3 +10,3 @@ fn main() {\n ctx\n-old\n+new\n\\ No newline at end of file\ndiff --git a/gone.rs b/gone.rs\ndeleted file mode 100644\n--- a/gone.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-bye\n";
        let files = parse_unified_patch(patch);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].old_path.as_deref(), Some("old.rs"));
        assert_eq!(files[0].new_path.as_deref(), Some("new.rs"));
        assert_eq!(files[0].hunks[0].section, "fn main() {");
        assert_eq!(files[0].hunks[0].lines[3].kind, PatchLineKind::NoNewline);
        assert!(files[1].is_deleted);
        assert_eq!(files[1].display_path(), Some("gone.rs"));
        assert_eq!(files[1].hunks[0].old_count, 1);
        assert_eq!(files[1].stats(), (0, 1));
    }
}
