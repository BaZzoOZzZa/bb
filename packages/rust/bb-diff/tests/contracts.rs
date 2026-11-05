use bb_diff::{ErrorKind as E, Limits, PatchLineKind as K, parse_display_patch, parse_patch};

fn parse(input: &str) -> Vec<bb_diff::PatchFile> {
    parse_patch(input.as_bytes(), Limits::default()).unwrap()
}

#[test]
fn text_coordinates_and_raw_crlf_content() {
    let files = parse(
        "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -2,2 +2,3 @@ section\n ctx\r\n-old\r\n+new\r\n+extra\r\n",
    );
    let h = &files[0].hunks[0];
    assert_eq!(
        (h.old_start, h.old_count, h.new_start, h.new_count),
        (2, 2, 2, 3)
    );
    assert_eq!(h.section, "section");
    assert_eq!(
        h.lines
            .iter()
            .map(|l| (l.kind, l.old_line, l.new_line, l.text.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (K::Context, Some(2), Some(2), "ctx\r"),
            (K::Removed, Some(3), None, "old\r"),
            (K::Added, None, Some(3), "new\r"),
            (K::Added, None, Some(4), "extra\r")
        ]
    );
}

#[test]
fn structural_git_corpus_preserves_metadata_and_paths() {
    let corpus = [
        (
            "diff --git a/new b/new\nnew file mode 100644\nindex 0000000..1234567\n--- /dev/null\n+++ b/new\n@@ -0,0 +1 @@\n+new\n",
            true,
            false,
            false,
            1,
        ),
        (
            "diff --git a/gone b/gone\ndeleted file mode 100755\n--- a/gone\n+++ /dev/null\n@@ -1 +0,0 @@\n-old\n\\ No newline at end of file\n",
            false,
            true,
            false,
            1,
        ),
        (
            "diff --git a/old b/new\nsimilarity index 100%\nrename from old\nrename to new\n",
            false,
            false,
            false,
            0,
        ),
        (
            "diff --git a/old b/new\nsimilarity index 50%\nrename from old\nrename to new\n--- a/old\n+++ b/new\n@@ -1 +1 @@\n-a\n+b\n",
            false,
            false,
            false,
            1,
        ),
        (
            "diff --git a/a b/a\nold mode 100644\nnew mode 100755\n",
            false,
            false,
            false,
            0,
        ),
        (
            "diff --git a/link b/link\nnew file mode 120000\n--- /dev/null\n+++ b/link\n@@ -0,0 +1 @@\n+target\n\\ No newline at end of file\n",
            true,
            false,
            false,
            1,
        ),
        (
            "diff --git a/blob b/blob\nindex 1234567..abcdef0 100644\nBinary files a/blob and b/blob differ\n",
            false,
            false,
            true,
            0,
        ),
        (
            "diff --git a/old b/copy\nsimilarity index 100%\ncopy from old\ncopy to copy\n",
            false,
            false,
            false,
            0,
        ),
    ];
    for (input, new, deleted, binary, hunks) in corpus {
        let files = parse(input);
        let f = &files[0];
        assert_eq!(
            (
                files.len(),
                f.is_new,
                f.is_deleted,
                f.is_binary,
                f.hunks.len()
            ),
            (1, new, deleted, binary, hunks),
            "{input}"
        );
        assert!(!f.metadata.is_empty());
    }
    let mode = parse(corpus[4].0);
    assert_eq!(mode[0].old_mode.as_deref(), Some("100644"));
    assert_eq!(mode[0].new_mode.as_deref(), Some("100755"));
}

#[test]
fn quoted_and_non_utf8_path_bytes_are_not_rewritten() {
    for path in ["space name", "юникод:12", "name b/part"] {
        let input = format!(
            "diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-x\n+y\n"
        );
        assert_eq!(
            parse(&input)[0].new_path_bytes.as_deref(),
            Some(path.as_bytes())
        );
    }
    let files = parse(
        "diff --git \"a/tab\\t\\377\" \"b/tab\\t\\377\"\n--- \"a/tab\\t\\377\"\n+++ \"b/tab\\t\\377\"\n@@ -1 +1 @@\n-x\n+y\n",
    );
    assert_eq!(files[0].new_path_bytes.as_deref(), Some(&b"tab\t\xff"[..]));
    assert_eq!(files[0].hunks[0].lines[0].old_line, Some(1));
}

#[test]
fn strict_negative_corpus_has_typed_diagnostics() {
    let cases = [
        (
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,2 +1 @@\n-x\n+y\n",
            E::CountMismatch,
        ),
        (
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-x\n+y\n+extra\n",
            E::CountMismatch,
        ),
        (
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -0 +1 @@\n-x\n+y\n",
            E::InvalidCoordinate,
        ),
        (
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +2 @@\n-x\n+y\n",
            E::InvalidCoordinate,
        ),
        (
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,x +1 @@\n",
            E::InvalidHeader,
        ),
        (
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -4294967295 +1 @@\n-x\n+y\n",
            E::InvalidCoordinate,
        ),
        ("diff --git a/a b/a\n--- a/../a\n+++ b/a\n", E::InvalidPath),
        (
            "diff --git a/a b/a\n--- \"a/bad\\q\"\n+++ b/a\n",
            E::InvalidPath,
        ),
        (
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-x\n+y",
            E::InvalidEof,
        ),
        (
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n\\ No newline at end of file\n",
            E::InvalidEof,
        ),
        (
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-x\n+y\n\\ nonsense\n",
            E::InvalidEof,
        ),
        (
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-x\n+y\n\\ No newline at end of file\n\\ No newline at end of file\n",
            E::InvalidEof,
        ),
        (
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,2 +1,2 @@\n same\n\\ No newline at end of file\n next\n",
            E::InvalidEof,
        ),
        (
            "diff --git a/a b/a\n--- a/a\n@@ -1 +1 @@\n-x\n+y\n",
            E::InvalidHeader,
        ),
        ("@@ -1 +1 @@\n-x\n+y\n", E::InvalidHeader),
        (
            "diff --git a/a b/a\nindex 1234567..abcdef0\n",
            E::InvalidHeader,
        ),
        ("diff --git a/a b/a\nold mode 100644\n", E::InvalidMetadata),
        ("diff --git a/a b/b\nrename from a\n", E::InvalidMetadata),
        (
            "diff --git a/a b/a\nold mode 999999\nnew mode 100644\n",
            E::InvalidMetadata,
        ),
        (
            "diff --git a/a b/a\nBinary files a/other and b/a differ\n",
            E::InvalidPath,
        ),
        (
            "diff --git a/a b/a\nGIT binary patch\n",
            E::UnsupportedPatch,
        ),
        ("diff --cc a\n", E::UnsupportedPatch),
        ("garbage\n", E::InvalidMetadata),
    ];
    for (input, kind) in cases {
        let error = parse_patch(input.as_bytes(), Limits::default()).unwrap_err();
        assert_eq!(error.kind, kind, "{input}: {error}");
        assert!(error.line > 0 && error.byte_offset <= input.len());
    }
    let error = parse_patch(b"\xff", Limits::default()).unwrap_err();
    assert_eq!((error.kind, error.byte_offset), (E::InvalidUtf8, 0));
}

#[test]
fn zero_counts_and_multiple_hunks_obey_both_side_offsets() {
    let input =
        "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,0 +2,2 @@\n+x\n+y\n@@ -4 +6 @@\n-old\n+new\n";
    let files = parse(input);
    assert_eq!(files[0].hunks[1].lines[1].new_line, Some(6));
    let invalid = input.replace("@@ -4 +6 @@", "@@ -4 +7 @@");
    assert_eq!(
        parse_patch(invalid.as_bytes(), Limits::default())
            .unwrap_err()
            .kind,
        E::InvalidCoordinate
    );
    let overlap = input.replace("@@ -4 +6 @@", "@@ -1 +3 @@");
    assert_eq!(
        parse_patch(overlap.as_bytes(), Limits::default())
            .unwrap_err()
            .kind,
        E::InvalidCoordinate
    );
}

#[test]
fn strict_limits_are_exact_and_never_return_partial_success() {
    let input = b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-x\n+y\n";
    let base = Limits {
        input_bytes: input.len(),
        file_bytes: input.len(),
        line_bytes: 18,
        files: 1,
        hunks: 1,
        lines: 6,
    };
    assert_eq!(parse_patch(input, base).unwrap().len(), 1);
    for limits in [
        Limits {
            input_bytes: input.len() - 1,
            ..base
        },
        Limits {
            file_bytes: input.len() - 1,
            ..base
        },
        Limits {
            line_bytes: 17,
            ..base
        },
        Limits { files: 0, ..base },
        Limits { hunks: 0, ..base },
        Limits { lines: 5, ..base },
    ] {
        assert_eq!(
            parse_patch(input, limits).unwrap_err().kind,
            E::LimitExceeded
        );
    }
}

#[test]
fn generated_valid_coordinates_and_mutated_counts() {
    for context in 0..8u32 {
        for removed in 0..8u32 {
            for added in 0..8u32 {
                if context + removed == 0 || context + added == 0 {
                    continue;
                }
                let mut input = format!(
                    "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,{} +1,{} @@\n",
                    context + removed,
                    context + added
                );
                for _ in 0..context {
                    input.push_str(" c\n");
                }
                for _ in 0..removed {
                    input.push_str("-r\n");
                }
                for _ in 0..added {
                    input.push_str("+a\n");
                }
                let f = parse(&input);
                assert_eq!(f[0].stats(), (added as usize, removed as usize));
                let old: Vec<_> = f[0].hunks[0]
                    .lines
                    .iter()
                    .filter_map(|l| l.old_line)
                    .collect();
                let new: Vec<_> = f[0].hunks[0]
                    .lines
                    .iter()
                    .filter_map(|l| l.new_line)
                    .collect();
                assert_eq!(old, (1..=context + removed).collect::<Vec<_>>());
                assert_eq!(new, (1..=context + added).collect::<Vec<_>>());
                let invalid = input.replacen(
                    &format!("-1,{}", context + removed),
                    &format!("-1,{}", context + removed + 1),
                    1,
                );
                assert_eq!(
                    parse_patch(invalid.as_bytes(), Limits::default())
                        .unwrap_err()
                        .kind,
                    E::CountMismatch
                );
            }
        }
    }
}

#[test]
fn arbitrary_bounded_bytes_and_truncation_never_panic() {
    let valid = b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-old\n+new\n";
    for end in 0..valid.len() {
        let _ = parse_patch(&valid[..end], Limits::default());
    }
    let mut state = 71u64;
    for length in 0..2048 {
        let bytes: Vec<_> = (0..length % 257)
            .map(|_| {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                (state >> 32) as u8
            })
            .collect();
        let _ = parse_patch(&bytes, Limits::default());
    }
}

#[test]
fn display_mode_retains_incomplete_hunks_and_normalizes_crlf() {
    let input = "--- a/a\r\n+++ b/a\r\n@@ -10,3 +10,3 @@\r\n ctx\r\n-old\r\n+new\r\n\\ No newline at end of file\r\n";
    let f = parse_display_patch(input);
    assert_eq!(f[0].hunks[0].lines[0].text, "ctx");
    assert_eq!(f[0].hunks[0].lines.len(), 4);
    assert!(parse_patch(input.as_bytes(), Limits::default()).is_err());
}

#[test]
fn real_git_patch_has_the_same_source_line_coordinates() {
    let input = include_bytes!("fixtures/git.patch");
    let files = parse_patch(input, Limits::default()).unwrap();
    assert_eq!(files[0].display_path(), Some("fixture.txt"));
    assert_eq!(
        files[0].hunks[0]
            .lines
            .iter()
            .map(|l| (l.kind, l.old_line, l.new_line))
            .collect::<Vec<_>>(),
        vec![
            (K::Context, Some(1), Some(1)),
            (K::Removed, Some(2), None),
            (K::Added, None, Some(2)),
            (K::Context, Some(3), Some(3)),
            (K::Context, Some(4), Some(4))
        ]
    );
}

#[test]
fn binary_path_separator_is_resolved_from_exact_header_paths() {
    let path = "x and y and z and more";
    let input =
        format!("diff --git a/{path} b/{path}\nBinary files a/{path} and b/{path} differ\n");
    assert!(parse(&input)[0].is_binary);
    let quoted = "diff --git \"a/a\\tand b\" \"b/a\\tand b\"\nBinary files \"a/a\\tand b\" and \"b/a\\tand b\" differ\n";
    assert!(parse(quoted)[0].is_binary);
}

#[test]
fn a_later_invalid_file_or_limit_never_publishes_the_valid_prefix() {
    let valid = include_str!("fixtures/git.patch");
    let input = format!("{valid}{valid}");
    assert_eq!(
        parse_patch(
            input.as_bytes(),
            Limits {
                files: 1,
                ..Limits::default()
            }
        )
        .unwrap_err()
        .kind,
        E::LimitExceeded
    );
    let invalid = format!("{valid}diff --git a/b b/b\n--- a/b\n+++ b/b\n@@ -1,2 +1 @@\n-x\n+y\n");
    assert_eq!(
        parse_patch(invalid.as_bytes(), Limits::default())
            .unwrap_err()
            .kind,
        E::CountMismatch
    );
}

fn captured_patch(hex: &str) -> Vec<u8> {
    hex.trim_end()
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn real_git_path_delimiters_preserve_exact_modify_add_delete_rename_paths() {
    let corpus = [
        [
            include_str!("fixtures/git-paths/0.hex"),
            include_str!("fixtures/git-paths/1.hex"),
            include_str!("fixtures/git-paths/2.hex"),
            include_str!("fixtures/git-paths/3.hex"),
        ],
        [
            include_str!("fixtures/git-paths/4.hex"),
            include_str!("fixtures/git-paths/5.hex"),
            include_str!("fixtures/git-paths/6.hex"),
            include_str!("fixtures/git-paths/7.hex"),
        ],
        [
            include_str!("fixtures/git-paths/8.hex"),
            include_str!("fixtures/git-paths/9.hex"),
            include_str!("fixtures/git-paths/10.hex"),
            include_str!("fixtures/git-paths/11.hex"),
        ],
        [
            include_str!("fixtures/git-paths/12.hex"),
            include_str!("fixtures/git-paths/13.hex"),
            include_str!("fixtures/git-paths/14.hex"),
            include_str!("fixtures/git-paths/15.hex"),
        ],
        [
            include_str!("fixtures/git-paths/16.hex"),
            include_str!("fixtures/git-paths/17.hex"),
            include_str!("fixtures/git-paths/18.hex"),
            include_str!("fixtures/git-paths/19.hex"),
        ],
    ];
    for (name, cases) in [
        "space name.txt",
        "quote\" space.txt",
        "tab\t space.txt",
        "trailing space.txt ",
        "юни space.txt",
    ]
    .into_iter()
    .zip(corpus)
    {
        for (op, hex) in cases.into_iter().enumerate() {
            let raw = captured_patch(hex);
            let files = parse_patch(&raw, Limits::default()).unwrap();
            assert_eq!(files.len(), 1);
            let old = if op == 3 {
                format!("old {name}")
            } else {
                name.to_owned()
            };
            let new = if op == 3 {
                format!("new {name}")
            } else {
                name.to_owned()
            };
            assert_eq!(
                files[0].old_path_bytes.as_deref(),
                if op == 1 { None } else { Some(old.as_bytes()) }
            );
            assert_eq!(
                files[0].new_path_bytes.as_deref(),
                if op == 2 { None } else { Some(new.as_bytes()) }
            );
            assert!(!files[0].hunks.is_empty());
        }
    }
}

#[test]
fn exhausted_git_hunk_cannot_open_a_phantom_headerless_file() {
    let valid = include_str!("fixtures/git.patch");
    let malformed = format!("{valid}--- a/phantom\n+++ b/phantom\n@@ -1 +1 @@\n-x\n+y\n");
    assert!(parse_patch(malformed.as_bytes(), Limits::default()).is_err());
    assert_eq!(parse_display_patch(&malformed).len(), 2);
    let bare = "--- a/plain\n+++ b/plain\n@@ -1 +1 @@\n-x\n+y\n";
    assert!(parse_patch(bare.as_bytes(), Limits::default()).is_err());
    assert_eq!(parse_display_patch(bare).len(), 1);
}

#[test]
fn git_header_delimiter_is_not_general_whitespace_trimming() {
    let raw = captured_patch(include_str!("fixtures/git-paths/0.hex"));
    let valid = std::str::from_utf8(&raw).unwrap();
    for invalid in [
        valid.replace("\t\n", "\t\t\n"),
        valid.replace("\t\n", "\t1970-01-01\n"),
        valid.replace("+++ b/space name.txt\t", "+++ b/space name.txt \t"),
        valid.replace("+++ b/space name.txt\t", "+++ b/space other.txt\t"),
        include_str!("fixtures/git.patch").replace("+++ b/fixture.txt\n", "+++ b/fixture.txt\t\n"),
    ] {
        assert_eq!(
            parse_patch(invalid.as_bytes(), Limits::default())
                .unwrap_err()
                .kind,
            E::InvalidPath
        );
    }
}
