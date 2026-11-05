# bb-diff

Dependency-free unified diff parsing shared by bb-view and bb-review-core.
The models and display behavior were extracted from
`apps/tui/crates/bb-view/src/patch.rs` at BB commit
`41d46f432f543ac9fff9f225534b6e9fe56d8500`.

`parse_patch(bytes, limits)` validates UTF-8, hunk grammar, counts on both sides,
1-based coordinates, ordering and unchanged gaps between hunks, header/path
consistency, paired rename/copy/mode metadata, and EOF markers. Errors include a
kind, 1-based input line and zero-based byte offset. No partial success is
returned. Empty bytes are a valid empty diff. Patch records must end in LF;
Git's no-newline marker represents a source file without final LF.
Text payload CR bytes are preserved, including CRLF source content.
Callers retain the original input bytes for snapshot hashing and rendering.

Git `a/` and `b/` prefixes are required for text paths. C-quoted Git paths decode
to bytes (including non-UTF8 octal escapes); lossy labels are for display only.
No filesystem lookup or path normalization is performed. Absolute paths, NUL,
empty/dot/dotdot components, malformed quoting, ambiguous Git header splitting,
timestamps and raw control characters in unquoted paths are refused.
Rename/copy paths, modes and index metadata are retained. `Binary files ... differ`
supports file-level review; binary text hunks are refused. Git binary payloads,
combined merge patches and unknown extensions receive typed refusals.
Submodule text is parseable as a patch, not expanded into another repository.
The parser cannot verify source blob content; the snapshot service must supply
matching immutable blobs and mark missing/non-UTF8 content explicitly.

Default limits: 8 MiB input, 5 MiB per file, 64 KiB per patch line, 256 files,
65,536 hunks and 200,000 input lines. Each limit fails the entire parse.
These are resource limits, not measured latency guarantees.

`parse_display_patch(str)` uses the same scanner, hunk builder and models in
legacy tolerant mode: CRLF normalization, incomplete hunks, saturating counters,
unprefixed paths and skipped unknown metadata are retained for TUI display.
Display results must never validate review anchors or approval.
`parse_hunk_header` remains available to display callers; it alone does not
validate a patch.

This package has an explicit standalone workspace so both the TUI and server
workspaces can depend on it without importing each other or the Deno spike.
