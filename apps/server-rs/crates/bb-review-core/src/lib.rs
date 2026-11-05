#![forbid(unsafe_code)]

pub mod codec;

pub use bb_diff::{Diagnostic, ErrorKind, Limits, PatchFile, PatchHunk, PatchLine, PatchLineKind};

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const UPSTREAM_SOURCE_SHA: &str = "507f8a3c85be195807bd124ccd782a7781e29341";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewPatch {
    files: Vec<PatchFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Old,
    New,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    File {
        file: usize,
    },
    Lines {
        file: usize,
        side: Side,
        start: u32,
        end: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorError {
    MissingFile,
    InvalidRange,
    UnavailableLines,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Coordinates {
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub kind: PatchLineKind,
}

impl ReviewPatch {
    pub fn parse(input: &[u8], limits: Limits) -> Result<Self, Diagnostic> {
        Ok(Self {
            files: bb_diff::parse_patch(input, limits)?,
        })
    }

    pub fn files(&self) -> &[PatchFile] {
        &self.files
    }

    pub fn validate_anchor(&self, anchor: Anchor) -> Result<Vec<Coordinates>, AnchorError> {
        let (file, side, start, end) = match anchor {
            Anchor::File { file } => {
                self.files.get(file).ok_or(AnchorError::MissingFile)?;
                return Ok(Vec::new());
            }
            Anchor::Lines {
                file,
                side,
                start,
                end,
            } => (file, side, start, end),
        };
        let file = self.files.get(file).ok_or(AnchorError::MissingFile)?;
        if start == 0 || end < start {
            return Err(AnchorError::InvalidRange);
        }
        if file.is_binary {
            return Err(AnchorError::UnavailableLines);
        }
        let mut next = u64::from(start);
        let mut result = Vec::new();
        for line in file.hunks.iter().flat_map(|h| &h.lines) {
            let number = match side {
                Side::Old => line.old_line,
                Side::New => line.new_line,
            };
            if let Some(number) = number.filter(|n| *n >= start && *n <= end) {
                if u64::from(number) != next {
                    return Err(AnchorError::UnavailableLines);
                }
                result.push(Coordinates {
                    old: line.old_line,
                    new: line.new_line,
                    kind: line.kind,
                });
                next += 1;
            }
        }
        if next != u64::from(end) + 1 {
            return Err(AnchorError::UnavailableLines);
        }
        Ok(result)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnotationAnchorError {
    Anchor(AnchorError),
    Unrepresentable,
    MixedLineTypes,
    MissingPath,
    AmbiguousPath,
}

impl ReviewPatch {
    pub fn annotation_for_anchor(
        &self,
        anchor: Anchor,
        body: String,
    ) -> Result<codec::Annotation, AnnotationAnchorError> {
        let coordinates = self
            .validate_anchor(anchor)
            .map_err(AnnotationAnchorError::Anchor)?;
        let (file, target) = match anchor {
            Anchor::File { file } => (file, codec::Target::File),
            Anchor::Lines {
                file,
                side,
                start,
                end,
            } => {
                let first = coordinates
                    .first()
                    .ok_or(AnnotationAnchorError::Unrepresentable)?;
                if coordinates.iter().any(|line| line.kind != first.kind) {
                    return Err(AnnotationAnchorError::MixedLineTypes);
                }
                let kind = match first.kind {
                    PatchLineKind::Removed => codec::LineType::Removed,
                    PatchLineKind::Added => codec::LineType::Added,
                    PatchLineKind::Context => codec::LineType::Context,
                    PatchLineKind::NoNewline => return Err(AnnotationAnchorError::Unrepresentable),
                };
                let (start, end) = if side == Side::Old && kind == codec::LineType::Context {
                    let new_start = first.new.ok_or(AnnotationAnchorError::Unrepresentable)?;
                    for (i, c) in coordinates.iter().enumerate() {
                        if c.kind != PatchLineKind::Context
                            || c.new.map(u64::from) != Some(u64::from(new_start) + i as u64)
                        {
                            return Err(AnnotationAnchorError::Unrepresentable);
                        }
                    }
                    (
                        new_start,
                        coordinates
                            .last()
                            .and_then(|c| c.new)
                            .ok_or(AnnotationAnchorError::Unrepresentable)?,
                    )
                } else {
                    (start, end)
                };
                (
                    file,
                    codec::Target::Lines {
                        kind,
                        start,
                        end: (end != start).then_some(end),
                    },
                )
            }
        };
        let file = &self.files[file];
        let path = file
            .new_path_bytes
            .as_deref()
            .or(file.old_path_bytes.as_deref())
            .ok_or(AnnotationAnchorError::MissingPath)?;
        let path = std::str::from_utf8(path).map_err(|_| AnnotationAnchorError::Unrepresentable)?;
        Ok(codec::Annotation {
            file: path.to_owned(),
            target,
            body,
        })
    }

    pub fn anchor_for_annotation(
        &self,
        annotation: &codec::Annotation,
    ) -> Result<Anchor, AnnotationAnchorError> {
        let mut matches = self.files.iter().enumerate().filter(|(_, f)| {
            f.new_path_bytes.as_deref().or(f.old_path_bytes.as_deref())
                == Some(annotation.file.as_bytes())
        });
        let (file, _) = matches.next().ok_or(AnnotationAnchorError::MissingPath)?;
        if matches.next().is_some() {
            return Err(AnnotationAnchorError::AmbiguousPath);
        }
        let anchor = match annotation.target {
            codec::Target::File => Anchor::File { file },
            codec::Target::Lines { kind, start, end } => Anchor::Lines {
                file,
                side: if kind == codec::LineType::Removed {
                    Side::Old
                } else {
                    Side::New
                },
                start,
                end: end.unwrap_or(start),
            },
        };
        let coordinates = self
            .validate_anchor(anchor)
            .map_err(AnnotationAnchorError::Anchor)?;
        if let codec::Target::Lines { kind, .. } = annotation.target {
            let expected = match kind {
                codec::LineType::Removed => PatchLineKind::Removed,
                codec::LineType::Added => PatchLineKind::Added,
                codec::LineType::Context => PatchLineKind::Context,
            };
            if coordinates.first().map(|c| c.kind) != Some(expected) {
                return Err(AnnotationAnchorError::Unrepresentable);
            }
            if coordinates.iter().any(|c| c.kind != expected) {
                return Err(AnnotationAnchorError::MixedLineTypes);
            }
        }
        Ok(anchor)
    }
}
