use bb_review_core::{
    Anchor, AnchorError, AnnotationAnchorError, Limits, ReviewPatch, Side, codec::*,
};

fn ann(file: &str, target: Target, body: &str) -> Annotation {
    Annotation {
        file: file.to_owned(),
        target,
        body: body.to_owned(),
    }
}
fn lines(kind: LineType, start: u32, end: Option<u32>) -> Target {
    Target::Lines { kind, start, end }
}
fn parse(input: &str) -> Imported {
    parse_annotations(
        input.as_bytes(),
        Compatibility::Pinned507f8a3,
        CodecLimits::default(),
    )
    .unwrap()
}

#[test]
fn pinned_golden_file_range_type_and_body_escaping() {
    let fixture = include_str!("fixtures/revdiff.md");
    let expected = vec![
        ann("a.go", Target::File, "file note"),
        ann("a.go", lines(LineType::Added, 10, None), "line note"),
        ann("b.go", lines(LineType::Removed, 5, None), "b note"),
        ann(
            "plan.md",
            lines(LineType::Context, 3, Some(5)),
            "context\n## nested.md:8 (+)\n ## indented\n### unchanged",
        ),
    ];
    assert_eq!(parse(fixture).annotations, expected);
    assert_eq!(
        format_annotations(
            &expected,
            Compatibility::Pinned507f8a3,
            CodecLimits::default()
        )
        .unwrap()
        .markdown,
        fixture
    );
}

#[test]
fn parse_preserves_duplicate_records_and_tolerates_non_header_body_headings() {
    let parsed = parse("## a:3 (+)\nold\n## invalid heading\n\n## a:3 (+)\nnew\n");
    assert_eq!(
        parsed.annotations,
        vec![
            ann(
                "a",
                lines(LineType::Added, 3, None),
                "old\n## invalid heading"
            ),
            ann("a", lines(LineType::Added, 3, None), "new")
        ]
    );
}

#[test]
fn numeric_file_names_preserve_semantic_file_line_and_range_in_both_modes() {
    for mode in [Compatibility::Pinned507f8a3, Compatibility::V1_3_0] {
        for path in ["a:12", "a:12-34", "a:12:34"] {
            let input = vec![
                ann(path, Target::File, "file"),
                ann(path, lines(LineType::Added, 2, None), "line"),
                ann(path, lines(LineType::Context, 3, Some(4)), "range"),
            ];
            let formatted = format_annotations(&input, mode, CodecLimits::default()).unwrap();
            let parsed =
                parse_annotations(formatted.markdown.as_bytes(), mode, CodecLimits::default())
                    .unwrap();
            assert_eq!(parsed.annotations, input);
            assert_eq!(
                (parsed.compatibility, formatted.compatibility),
                (mode, mode)
            );
            assert!(parsed.losses.is_empty() && formatted.losses.is_empty());
        }
    }
}

#[test]
fn same_store_key_comments_are_aggregated_stably_and_loss_reported() {
    let target = lines(LineType::Removed, 4, Some(6));
    let mut comments = vec![
        Comment {
            id: "z".into(),
            annotation: ann("a", target, "second"),
        },
        Comment {
            id: "a".into(),
            annotation: ann("a", target, "first"),
        },
    ];
    let exported =
        export_comments(&comments, Compatibility::V1_3_0, CodecLimits::default()).unwrap();
    assert_eq!(exported.markdown, "## a:4-6 (-)\nfirst\n\n---\n\nsecond\n");
    assert_eq!(
        exported.losses,
        vec![
            Loss::CommentIdsOmitted {
                ids: vec!["a".into(), "z".into()]
            },
            Loss::Aggregated {
                ids: vec!["a".into(), "z".into()]
            }
        ]
    );
    comments.reverse();
    assert_eq!(
        export_comments(&comments, Compatibility::V1_3_0, CodecLimits::default()).unwrap(),
        exported
    );
}

#[test]
fn valid_subset_roundtrip_property_and_explicit_last_newline_loss() {
    for file in ["a", "path with spaces", "юникод:12", "a:12:23"] {
        for prefix in ["", " ", "  ", "\t"] {
            for body in [
                "",
                "text",
                "## heading",
                "## a:8 (+)",
                "a\n\ntext",
                "### heading",
            ] {
                for target in [
                    Target::File,
                    lines(LineType::Added, 1, None),
                    lines(LineType::Removed, 2, Some(7)),
                    lines(LineType::Context, 5, Some(5)),
                ] {
                    let annotations = vec![ann(file, target, &format!("{prefix}{body}"))];
                    let output = format_annotations(
                        &annotations,
                        Compatibility::Pinned507f8a3,
                        CodecLimits::default(),
                    )
                    .unwrap();
                    assert_eq!(
                        parse(&output.markdown).annotations,
                        annotations,
                        "{}",
                        output.markdown
                    );
                    assert!(output.losses.is_empty());
                }
            }
        }
    }
    let output = format_annotations(
        &[ann("a", Target::File, "note\n")],
        Compatibility::Pinned507f8a3,
        CodecLimits::default(),
    )
    .unwrap();
    assert_eq!(output.losses, vec![Loss::TrailingBodyNewline { record: 0 }]);
    assert_eq!(parse(&output.markdown).annotations[0].body, "note");
}

#[test]
fn codec_rejects_invalid_boundaries_and_enforces_limits() {
    for (input, kind) in [
        ("text\n", CodecErrorKind::InvalidHeader),
        ("## a:0 (+)\nnote\n", CodecErrorKind::InvalidRange),
        ("## a:8-2 (-)\nnote\n", CodecErrorKind::InvalidRange),
        ("## a:4294967296 (+)\n", CodecErrorKind::InvalidHeader),
        ("## a\tname (file-level)\nx\n", CodecErrorKind::InvalidPath),
    ] {
        assert_eq!(
            parse_annotations(
                input.as_bytes(),
                Compatibility::Pinned507f8a3,
                CodecLimits::default()
            )
            .unwrap_err()
            .kind,
            kind,
            "{input}"
        );
    }
    let input = b"## a:1 (+)\ntext\n";
    let limits = CodecLimits {
        input_bytes: input.len(),
        output_bytes: input.len(),
        line_bytes: 10,
        body_bytes: 4,
        records: 1,
    };
    assert!(parse_annotations(input, Compatibility::Pinned507f8a3, limits).is_ok());
    for limits in [
        CodecLimits {
            input_bytes: input.len() - 1,
            ..limits
        },
        CodecLimits {
            line_bytes: 9,
            ..limits
        },
        CodecLimits {
            body_bytes: 3,
            ..limits
        },
        CodecLimits {
            records: 0,
            ..limits
        },
    ] {
        assert_eq!(
            parse_annotations(input, Compatibility::Pinned507f8a3, limits)
                .unwrap_err()
                .kind,
            CodecErrorKind::LimitExceeded
        );
    }
    let a = ann("a", lines(LineType::Added, 1, None), "text");
    assert!(
        format_annotations(
            std::slice::from_ref(&a),
            Compatibility::Pinned507f8a3,
            limits
        )
        .is_ok()
    );
    assert_eq!(
        format_annotations(
            &[a],
            Compatibility::Pinned507f8a3,
            CodecLimits {
                output_bytes: input.len() - 1,
                ..limits
            }
        )
        .unwrap_err()
        .kind,
        CodecErrorKind::LimitExceeded
    );
    for body in ["nul\0", "cr\r"] {
        assert_eq!(
            format_annotations(
                &[ann("a", Target::File, body)],
                Compatibility::Pinned507f8a3,
                CodecLimits::default()
            )
            .unwrap_err()
            .kind,
            CodecErrorKind::InvalidBody
        );
    }
}

#[test]
fn anchors_validate_both_sides_ranges_gaps_and_revdiff_mapping() {
    let patch=ReviewPatch::parse(b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,3 +1,4 @@\n first\n-old\n+new\n+insert\n last\n@@ -8 +9 @@\n-before\n+after\n",Limits::default()).unwrap();
    let old = Anchor::Lines {
        file: 0,
        side: Side::Old,
        start: 3,
        end: 3,
    };
    let coordinates = patch.validate_anchor(old).unwrap();
    assert_eq!((coordinates[0].old, coordinates[0].new), (Some(3), Some(4)));
    let annotation = patch.annotation_for_anchor(old, "note".into()).unwrap();
    assert_eq!(
        annotation,
        ann("a", lines(LineType::Context, 4, None), "note")
    );
    assert_eq!(
        patch.anchor_for_annotation(&annotation).unwrap(),
        Anchor::Lines {
            file: 0,
            side: Side::New,
            start: 4,
            end: 4
        }
    );
    for side in [Side::Old, Side::New] {
        assert_eq!(
            patch.validate_anchor(Anchor::Lines {
                file: 0,
                side,
                start: 3,
                end: 8
            }),
            Err(AnchorError::UnavailableLines)
        );
        assert_eq!(
            patch.validate_anchor(Anchor::Lines {
                file: 0,
                side,
                start: 0,
                end: 1
            }),
            Err(AnchorError::InvalidRange)
        );
    }
    let removed = ann("a", lines(LineType::Removed, 2, None), "old side");
    assert_eq!(
        patch.anchor_for_annotation(&removed).unwrap(),
        Anchor::Lines {
            file: 0,
            side: Side::Old,
            start: 2,
            end: 2
        }
    );
    assert_eq!(
        patch.anchor_for_annotation(&ann("a", lines(LineType::Added, 1, None), "wrong kind")),
        Err(AnnotationAnchorError::Unrepresentable)
    );
    assert_eq!(
        patch.annotation_for_anchor(
            Anchor::Lines {
                file: 0,
                side: Side::Old,
                start: 1,
                end: 3
            },
            "".into()
        ),
        Err(AnnotationAnchorError::MixedLineTypes)
    );
    assert_eq!(
        patch.validate_anchor(Anchor::File { file: 1 }),
        Err(AnchorError::MissingFile)
    );
}

#[test]
fn metadata_only_files_allow_file_anchors_and_non_utf8_never_collides() {
    let patch=ReviewPatch::parse(b"diff --git a/a b/a\nBinary files a/a and b/a differ\ndiff --git \"a/\\377\" \"b/\\377\"\nold mode 100644\nnew mode 100755\n",Limits::default()).unwrap();
    assert_eq!(patch.validate_anchor(Anchor::File { file: 0 }), Ok(vec![]));
    assert_eq!(
        patch.validate_anchor(Anchor::Lines {
            file: 0,
            side: Side::New,
            start: 1,
            end: 1
        }),
        Err(AnchorError::UnavailableLines)
    );
    assert_eq!(
        patch.annotation_for_anchor(Anchor::File { file: 1 }, "note".into()),
        Err(AnnotationAnchorError::Unrepresentable)
    );
    assert_eq!(
        patch.anchor_for_annotation(&ann("�", Target::File, "")),
        Err(AnnotationAnchorError::MissingPath)
    );
}

#[test]
fn independent_pinned_go_corpus_matches_semantic_records_and_store_safe_format() {
    let cases = [
        (
            include_str!("fixtures/pinned/0.input.md"),
            include_str!("fixtures/pinned/0.parsed.tsv"),
            Some(include_str!("fixtures/pinned/0.store.md")),
        ),
        (
            include_str!("fixtures/pinned/1.input.md"),
            include_str!("fixtures/pinned/1.parsed.tsv"),
            Some(include_str!("fixtures/pinned/1.store.md")),
        ),
        (
            include_str!("fixtures/pinned/2.input.md"),
            include_str!("fixtures/pinned/2.parsed.tsv"),
            Some(include_str!("fixtures/pinned/2.store.md")),
        ),
        (
            include_str!("fixtures/pinned/3.input.md"),
            include_str!("fixtures/pinned/3.parsed.tsv"),
            Some(include_str!("fixtures/pinned/3.store.md")),
        ),
        (
            include_str!("fixtures/pinned/4.input.md"),
            include_str!("fixtures/pinned/4.parsed.tsv"),
            None,
        ),
        (
            "## a (file-level)\ntrailing\n\n",
            include_str!("fixtures/pinned/5.parsed.tsv"),
            Some(include_str!("fixtures/pinned/5.store.md")),
        ),
        (
            include_str!("fixtures/pinned/6.input.md"),
            include_str!("fixtures/pinned/6.parsed.tsv"),
            Some(include_str!("fixtures/pinned/6.store.md")),
        ),
    ];
    for mode in [Compatibility::Pinned507f8a3, Compatibility::V1_3_0] {
        for (input, expected, store) in cases {
            let parsed = parse_annotations(input.as_bytes(), mode, CodecLimits::default()).unwrap();
            let mut records = String::new();
            for a in &parsed.annotations {
                let (line, end, kind) = match a.target {
                    Target::File => (0, 0, ""),
                    Target::Lines { kind, start, end } => (
                        start,
                        end.unwrap_or(0),
                        match kind {
                            LineType::Added => "+",
                            LineType::Removed => "-",
                            LineType::Context => " ",
                        },
                    ),
                };
                let body = a
                    .body
                    .replace('\\', "\\\\")
                    .replace('\n', "\\n")
                    .replace('\t', "\\t");
                records.push_str(&format!(
                    "{}\t{}\t{}\t{}\t{}\n",
                    a.file, line, end, kind, body
                ));
            }
            assert_eq!(records, expected, "{input}");
            if let Some(store) = store {
                assert_eq!(
                    format_annotations(&parsed.annotations, mode, CodecLimits::default())
                        .unwrap()
                        .markdown,
                    store
                );
            } else {
                assert_eq!(parsed.annotations.len(), 2);
            }
        }
    }
}

#[test]
fn different_same_start_ranges_export_under_one_point_with_exact_original_metadata() {
    let comments = [
        Comment {
            id: "z\n## fake:1 (+)".into(),
            annotation: ann(
                "a",
                lines(LineType::Removed, 5, Some(9)),
                "long\n## b:2 (+)",
            ),
        },
        Comment {
            id: "a\"\\".into(),
            annotation: ann("a", lines(LineType::Removed, 5, Some(6)), "short"),
        },
    ];
    let exported =
        export_comments(&comments, Compatibility::V1_3_0, CodecLimits::default()).unwrap();
    let records = parse(&exported.markdown).annotations;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].target, lines(LineType::Removed, 5, None));
    assert_eq!(
        records[0].body,
        "BB comment {\"id\":\"a\\\"\\\\\",\"file\":\"a\",\"type\":\"-\",\"start\":5,\"end\":6}\n\nshort\n\n---\n\nBB comment {\"id\":\"z\\n## fake:1 (+)\",\"file\":\"a\",\"type\":\"-\",\"start\":5,\"end\":9}\n\nlong\n## b:2 (+)"
    );
    assert_eq!(
        export_comments(
            &[comments[1].clone(), comments[0].clone()],
            Compatibility::V1_3_0,
            CodecLimits::default()
        )
        .unwrap(),
        exported
    );
    assert_eq!(
        exported.losses,
        vec![
            Loss::StructuredIdsInBody {
                ids: vec![comments[1].id.clone(), comments[0].id.clone()]
            },
            Loss::RangesAggregated {
                file: "a".into(),
                exported: lines(LineType::Removed, 5, None),
                originals: vec![
                    OriginalRange {
                        id: comments[1].id.clone(),
                        target: comments[1].annotation.target
                    },
                    OriginalRange {
                        id: comments[0].id.clone(),
                        target: comments[0].annotation.target
                    }
                ]
            },
            Loss::Aggregated {
                ids: vec![comments[1].id.clone(), comments[0].id.clone()]
            },
        ]
    );
    let exact = CodecLimits {
        body_bytes: records[0].body.len(),
        ..CodecLimits::default()
    };
    assert!(export_comments(&comments, Compatibility::V1_3_0, exact).is_ok());
    assert_eq!(
        export_comments(
            &comments,
            Compatibility::V1_3_0,
            CodecLimits {
                body_bytes: exact.body_bytes - 1,
                ..exact
            }
        )
        .unwrap_err()
        .kind,
        CodecErrorKind::LimitExceeded
    );
}

#[test]
fn mixed_line_type_bb_ranges_are_valid_but_not_silently_retyped_for_revdiff() {
    let patch = ReviewPatch::parse(
        b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -5,2 +5,2 @@\n-old\n context\n+new\n",
        Limits::default(),
    )
    .unwrap();
    let conversions: Vec<_> = [
        Anchor::Lines {
            file: 0,
            side: Side::Old,
            start: 5,
            end: 6,
        },
        Anchor::Lines {
            file: 0,
            side: Side::New,
            start: 5,
            end: 6,
        },
    ]
    .into_iter()
    .map(|anchor| {
        assert_eq!(patch.validate_anchor(anchor).unwrap().len(), 2);
        let kind = match anchor {
            Anchor::Lines {
                side: Side::Old, ..
            } => LineType::Removed,
            _ => LineType::Context,
        };
        assert_eq!(
            patch.anchor_for_annotation(&ann("a", lines(kind, 5, Some(6)), "body")),
            Err(AnnotationAnchorError::MixedLineTypes)
        );
        patch
            .annotation_for_anchor(anchor, "body".into())
            .unwrap_err()
    })
    .collect();
    assert_eq!(conversions, vec![AnnotationAnchorError::MixedLineTypes; 2]);
}
