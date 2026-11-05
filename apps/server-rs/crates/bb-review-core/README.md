# bb-review-core

Pure Rust, std-only review parsing, anchor validation and revdiff annotation
compatibility. No filesystem, subprocess, network, DB, TUI, Go, Node or Deno/V8
runtime dependency. The standalone server workspace excludes the Deno spike.

`ReviewPatch::parse` admits only strict bb-diff results. `files()` is immutable.
`validate_anchor` accepts file indices and 1-based inclusive old/new ranges;
line ranges must be fully represented by numbered patch lines. Gaps, binary
lines and metadata-only line anchors fail explicitly. Each validated line
retains both coordinates where available. File indices address parsed files;
snapshot file IDs/blob IDs/context digests belong to the server service.

`annotation_for_anchor` uses old numbers for removals and new numbers for
additions/context. Old context ranges map to new only if every line is context
and the new coordinates are contiguous. Correct mixed-type BB ranges remain
valid in `validate_anchor`, but revdiff conversion returns typed `MixedLineTypes`
for removed+context or context+added ranges. Canonical BB ranges are unchanged.
`anchor_for_annotation` matches exact UTF-8 path bytes, rejects ambiguous files,
validates range coverage and the declared type of every line, returning
`MixedLineTypes` when a covered range mixes types.
Non-UTF8 path labels never resolve through replacement characters.

## Markdown codec

The independent interchange model has file, line/range (+/-/space), and body.
It does not contain authorship, decisions, timestamps, threads or approval.
`parse_annotations` preserves duplicate records in source order, removes one
separator blank line and one escaping space before body `## ` headings, and
folds non-grammar headings inside a record into the body. CRLF transport is
accepted. Invalid UTF-8, invalid positive ranges and size limits are errors.

`format_annotations` formats raw records in stable file/line order. It is for
interchange records, not persistence. `export_comments` is the Store-safe BB
export: comments sharing file/start/type are sorted by ID and grouped with
`\n\n---\n\n`, with explicit ID-omission and aggregation loss records.
Different end ranges under the same Store key use one **single-line** header,
never a falsely precise union range. Each original comment gets a JSON-escaped
metadata line in its body, in ID order:

```
BB comment {"id":"comment-1","file":"a","type":"-","start":5,"end":9}

original body
```

`end:null` denotes an original single-line comment. Original bodies are appended
unchanged, with the same explicit separator. Transport escaping of `## ` lines
is reversed by the codec. Quotes/backslashes/control characters in metadata are
JSON-escaped, preventing forged annotation headers. Input/body/output limits
also cover metadata expansion before allocation. `RangesAggregated` reports the
actual single-line target and each original ID/target; `StructuredIdsInBody`
means identity exists only as text rather than structured BB identity.
`CommentIdsOmitted` applies only to groups whose IDs are absent from the text.
The metadata text is not trusted or automatically promoted into BB identity.
Full structured BB comments must remain the canonical copy. Import never
creates a decision or authenticates a reviewer.

Compatibility is explicit: `Pinned507f8a3` and `V1_3_0`, echoed in results.
Both share the independently verified codec subset. Numeric-suffix paths
`a:12`, `a:12-34` and `a:12:34` preserve full file names for file/line/range
headers in both real oracles; they are supported without loss. The design's
earlier assumed legacy failure was not reproduced; see THIRD_PARTY.md.
Paths with control characters and bodies containing NUL/CR
are refused because this interchange cannot reliably preserve them. A trailing
body newline in the last sorted record is lost by upstream Parse; export
reports `TrailingBodyNewline`. The lossless roundtrip subset excludes that case.

Default codec limits: 8 MiB input/output, 64 KiB line/body, 10,000 records.
Export accounts for the extra escaping space and refuses over-limit output.
Comment export also bounds total UTF-8 ID/path/body input and grouped body size
before allocating aggregated copies.

## Verification

Run sequentially with an external CARGO_TARGET_DIR on the approved build disk:

```
cargo test --manifest-path packages/rust/bb-diff/Cargo.toml
cargo test --manifest-path apps/server-rs/Cargo.toml -p bb-review-core
cargo test --manifest-path apps/tui/Cargo.toml -p bb-view
```

`tests/contracts.rs` owns codec/anchor proof; bb-diff owns parser proof; existing
bb-view tests own retained display behavior. The corpus includes typed negative
cases, exact limits, deterministic generated coordinates/count mutations,
roundtrips and bounded arbitrary bytes. No test-only production hooks are used.
`tests/tools/installed_smoke.py <empty-evidence-directory>` runs the installed
revdiff in an isolated PTY and fixture Git repositories, saves raw terminal
transcripts, and prints command/exit/input/output JSON. It requires Linux,
Python, Git and `/usr/bin/revdiff`; it is not part of the production crate or
normal Cargo tests. Always use a fresh evidence directory.
