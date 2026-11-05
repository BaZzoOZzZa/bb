# revdiff provenance

Upstream: https://github.com/umputun/revdiff
Pinned source commit: `507f8a3c85be195807bd124ccd782a7781e29341`.
Go proxy resolution: `v1.14.1-0.20261104062305-507f8a3c85be`, origin Git hash is
the full pinned source commit. Never resolve `latest` for this corpus.

The annotation header grammar, escaping, record separator behavior, numeric
coordinates, range semantics, sort order and Store-key grouping in `src/codec.rs`
are a Rust semantic port of `app/annotation/parse.go` and `store.go` at that pin.
`tests/fixtures/revdiff.md` uses adapted cases from their MIT tests; new negative,
aggregation, anchor and property cases are BB-authored. The full upstream
copyright and MIT license are retained in [LICENSE.revdiff](LICENSE.revdiff).
No Go source or runtime is shipped or invoked by the Rust crates.

The shared diff models and tolerant display behavior originate from BB's
`apps/tui/crates/bb-view/src/patch.rs` at base
`41d46f432f543ac9fff9f225534b6e9fe56d8500`. Strict validation and anchor service
are BB implementation; they do not claim to preserve upstream's permissive
fallback to raw text. Their owner-boundary tests assert typed refusals instead.

## Installed binary, separately observed

`/usr/bin/revdiff --version`: `version: v1.3.0-aur`.
`go version -m /usr/bin/revdiff`: Go `1.26.3-X:nodwarf5`, VCS revision
`726a258d68e96133f868eeb9705f69bdfffbf942`, `vcs.modified=true`.
Consequently this binary must not be equated with an unmodified v1.3.0 tag.

An isolated PTY run with `--annotations=input.md --output=output.md` in
fixture-only Git repositories observed file/old/new/context-range comments and
escaped headings. The numeric-suffix `a:12` file note was displayed as a file
note and its Markdown preserved, contrary to the earlier design's assumed
legacy failure. Text equality alone would not establish semantic anchoring;
the captured screen additionally showed `file: file note` on that file.
The initial compare-mode attempt exited 1 because this binary forbids combining
`--compare-old/--compare-new` with `--annotations`; the successful test used
an isolated Git repository instead. No user's annotations were read or changed.

## Intentional restrictions

Strict patch parsing refuses malformed/truncated hunks, count/coordinate/path
inconsistencies, combined patches, Git binary payloads, unsupported path syntax
and resource overruns. Binary and mode/rename-only entries have no line anchors.
The codec refuses invalid ranges, control-containing paths, NUL/CR bodies,
ambiguous file matches and mixed-type conversion ranges. Conflicting Store-key
ranges aggregate under a single-line target with original IDs/ranges in escaped
body metadata and explicit diagnostics. Export reports aggregation, flattened or
omitted BB IDs and final-body newline loss. Upstream may
accept some of those inputs; permissive acceptance is not an anchor guarantee.

Update process: inspect source changes, resolve full SHA, regenerate independent
oracle corpus, review behavior and lossiness changes, update notices and pin
explicitly. A self-generated Rust roundtrip is not upstream parity evidence.

## Executed pinned oracle

Dev-only harness imports the real module at the resolved pseudo-version, with
`Origin.Hash=507f8a3c85be195807bd124ccd782a7781e29341` verified by
`go mod download -json`. Module checksum:
`h1:vf8nIDPPbpYRNSl0kfivEMFEuGxuq5zCpKj/+04QNDo=`;
go.mod checksum `h1:0EuzRtJzgGd6anKDDfDTx3StRYzvif3zALgwW/hD3Jc=`.
The harness, go.mod/go.sum, module zip/source and build caches are outside this
repository under the approved Games target. The Go guideline CLI was executed
before authoring the harness. No Go code is linked to the Rust crates.

Captured JSON: `tests/fixtures/pinned-oracle.json`; mechanically extracted
input/semantic TSV/Store output: `tests/fixtures/pinned/`. The trailing-blank
case 5 input is an exact escaped literal in the test and full oracle JSON,
so the fixture remains exact without introducing a whitespace-check exception. The TSV is generated
from the Go result, never from Rust. The Rust corpus test checks both explicit
compatibility modes against those records, including duplicates and trailing
blank-line handling. Raw duplicate records intentionally differ from Store's
last-write-wins output (`4.store.md`); BB's Store-safe export aggregates rather
than overwrites. All seven oracle inputs completed without errors, exit 0.

Numeric-suffix paths were preserved by pinned Parse as full `File`, `Line=0`,
`Type=""` for file-level records; line/range records also preserved full `File`.
Expanded installed PTY evidence independently showed file/old/new/context-range
notes for the same three numeric-suffix paths, exit 0 and byte-equal Markdown.
The conservative legacy refusal was removed with manager agreement after this
measurement. The earlier assumed `a:12` defect is not claimed as reproduced.

The real Git patch fixture has four source lines. Pinned diff parsing emits an
extra empty context row at old/new line 5 from the final patch LF and accepts
mutated hunk old_count=5 without complaint. Strict bb-diff intentionally returns
only the five actual payload rows (context/removal/addition/context/context)
and refuses the mutated count. The extra row is not a legitimate source anchor.
The independent coordinates are captured in the full oracle JSON; parser tests
assert the actual source coordinates and typed refusal, rather than reproducing
this tolerance. No upstream bugfix claim is made by the port.

Installed evidence JSON: `tests/fixtures/installed-v1.3.0-aur.json`.
Full PTY logs and exact build commands/outputs are retained in BB thread storage
for `thr_2mghqmqnh9`; completion evidence lists their absolute paths and hashes.

## BB-18 review corrections

Git path fixtures are generated by Git 2.56.0 through
`packages/rust/bb-diff/tests/tools/capture_git_paths.py`: 20 staged diff cases,
modify/add/delete/rename with spaces, quotes, TABs, trailing spaces and Unicode.
The committed `.hex` records are lossless encodings of real raw producer output,
not synthesized patches; their README describes reproduction. This avoids
whitespace exceptions for meaningful header TABs. Git's source rule appends TAB
when the rendered header path contains a space; strict mode accepts exactly
that delimiter and validates the actual bytes against the Git section header.

BB-18 also tightened strict section boundaries and revdiff range semantics.
The bounded export of differing end ranges deliberately differs from upstream
Store's overwrite behavior: single-point target, exact original metadata in
body text, typed lossiness. Mixed-type canonical BB ranges remain valid, while
both conversion directions report `MixedLineTypes`. Existing Go goldens still
pass; the Go oracle and installed PTY were not rerun for these local fixes.
