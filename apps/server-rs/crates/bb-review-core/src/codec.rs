use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compatibility {
    Pinned507f8a3,
    V1_3_0,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LineType {
    Added,
    Removed,
    Context,
}

impl LineType {
    fn marker(self) -> &'static str {
        match self {
            Self::Added => "+",
            Self::Removed => "-",
            Self::Context => " ",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    File,
    Lines {
        kind: LineType,
        start: u32,
        end: Option<u32>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotation {
    pub file: String,
    pub target: Target,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub id: String,
    pub annotation: Annotation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodecLimits {
    pub input_bytes: usize,
    pub output_bytes: usize,
    pub line_bytes: usize,
    pub body_bytes: usize,
    pub records: usize,
}

impl Default for CodecLimits {
    fn default() -> Self {
        Self {
            input_bytes: 8 * 1024 * 1024,
            output_bytes: 8 * 1024 * 1024,
            line_bytes: 64 * 1024,
            body_bytes: 64 * 1024,
            records: 10_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecErrorKind {
    InvalidUtf8,
    InvalidHeader,
    InvalidPath,
    InvalidRange,
    LimitExceeded,
    DuplicateId,
    InvalidBody,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecError {
    pub kind: CodecErrorKind,
    pub line: usize,
}

impl std::fmt::Display for CodecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} at line {}", self.kind, self.line)
    }
}
impl std::error::Error for CodecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginalRange {
    pub id: String,
    pub target: Target,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loss {
    CommentIdsOmitted {
        ids: Vec<String>,
    },
    StructuredIdsInBody {
        ids: Vec<String>,
    },
    RangesAggregated {
        file: String,
        exported: Target,
        originals: Vec<OriginalRange>,
    },
    Aggregated {
        ids: Vec<String>,
    },
    TrailingBodyNewline {
        record: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    pub compatibility: Compatibility,
    pub annotations: Vec<Annotation>,
    pub losses: Vec<Loss>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exported {
    pub compatibility: Compatibility,
    pub markdown: String,
    pub losses: Vec<Loss>,
}

fn fail(kind: CodecErrorKind) -> CodecError {
    CodecError { kind, line: 0 }
}

fn numeric_suffix(path: &str) -> Option<(&str, u32, Option<u32>)> {
    let (file, suffix) = path.rsplit_once(':')?;
    let parse = |s: &str| {
        if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
            s.parse().ok()
        } else {
            None
        }
    };
    let (start, end) = match suffix.split_once('-') {
        Some((a, b)) => (parse(a)?, Some(parse(b)?)),
        None => (parse(suffix)?, None),
    };
    if file.is_empty() {
        return None;
    }
    Some((file, start, end))
}

fn validate(annotation: &Annotation, limits: CodecLimits) -> Result<(), CodecError> {
    if annotation.file.is_empty() || annotation.file.chars().any(|c| c.is_control()) {
        return Err(fail(CodecErrorKind::InvalidPath));
    }
    if let Target::Lines { start, end, .. } = annotation.target {
        if start == 0 || end.is_some_and(|e| e < start) {
            return Err(fail(CodecErrorKind::InvalidRange));
        }
    }
    if annotation.file.len() > limits.line_bytes {
        return Err(fail(CodecErrorKind::LimitExceeded));
    }
    if annotation.body.contains('\r') || annotation.body.contains('\0') {
        return Err(fail(CodecErrorKind::InvalidBody));
    }
    if annotation.body.len() > limits.body_bytes
        || annotation
            .body
            .split('\n')
            .any(|l| l.len() > limits.line_bytes)
    {
        return Err(fail(CodecErrorKind::LimitExceeded));
    }
    Ok(())
}

fn header(line: &str) -> Result<Option<(Annotation, Option<Loss>)>, CodecError> {
    let Some(content) = line.strip_prefix("## ") else {
        return Ok(None);
    };
    let Some((path, marker)) = content.strip_suffix(')').and_then(|s| s.rsplit_once(" (")) else {
        return Ok(None);
    };
    let (file, target, loss) = match marker {
        "file-level" => (path, Target::File, None),
        "+" | "-" | " " => {
            let Some((file, start, end)) = numeric_suffix(path) else {
                return Ok(None);
            };
            let kind = match marker {
                "+" => LineType::Added,
                "-" => LineType::Removed,
                _ => LineType::Context,
            };
            (file, Target::Lines { kind, start, end }, None)
        }
        _ => return Ok(None),
    };
    if file.is_empty() {
        return Ok(None);
    }
    Ok(Some((
        Annotation {
            file: file.to_owned(),
            target,
            body: String::new(),
        },
        loss,
    )))
}

pub fn parse_annotations(
    input: &[u8],
    compatibility: Compatibility,
    limits: CodecLimits,
) -> Result<Imported, CodecError> {
    if input.len() > limits.input_bytes {
        return Err(fail(CodecErrorKind::LimitExceeded));
    }
    let text = std::str::from_utf8(input).map_err(|_| fail(CodecErrorKind::InvalidUtf8))?;
    let mut result = Imported {
        compatibility,
        annotations: Vec::new(),
        losses: Vec::new(),
    };
    let mut current: Option<Annotation> = None;
    let mut body: Vec<&str> = Vec::new();
    let mut body_bytes = 0usize;
    let flush = |current: &mut Option<Annotation>, body: &mut Vec<&str>, result: &mut Imported| {
        if let Some(mut annotation) = current.take() {
            if body.last() == Some(&"") {
                body.pop();
            }
            annotation.body = body.join("\n");
            body.clear();
            result.annotations.push(annotation);
        }
    };
    for (i, raw) in text.split_terminator('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let error = |kind| CodecError { kind, line: i + 1 };
        if line.len() > limits.line_bytes {
            return Err(error(CodecErrorKind::LimitExceeded));
        }
        if let Some((annotation, loss)) = header(line)? {
            validate(&annotation, limits).map_err(|e| error(e.kind))?;
            flush(&mut current, &mut body, &mut result);
            if result.annotations.len() >= limits.records {
                return Err(error(CodecErrorKind::LimitExceeded));
            }
            if let Some(loss) = loss {
                result.losses.push(loss);
            }
            current = Some(annotation);
            body_bytes = 0;
        } else if current.is_none() {
            if !line.trim().is_empty() {
                return Err(error(CodecErrorKind::InvalidHeader));
            }
        } else {
            let line = if line.starts_with(' ') && line.trim_start_matches(' ').starts_with("## ") {
                &line[1..]
            } else {
                line
            };
            body_bytes = body_bytes
                .checked_add(line.len() + usize::from(!body.is_empty()))
                .ok_or(error(CodecErrorKind::LimitExceeded))?;
            if body_bytes > limits.body_bytes.saturating_add(1) {
                return Err(error(CodecErrorKind::LimitExceeded));
            }
            body.push(line);
        }
    }
    flush(&mut current, &mut body, &mut result);
    for annotation in &result.annotations {
        validate(annotation, limits)?;
    }
    Ok(result)
}

pub fn format_annotations(
    annotations: &[Annotation],
    compatibility: Compatibility,
    limits: CodecLimits,
) -> Result<Exported, CodecError> {
    if annotations.len() > limits.records {
        return Err(fail(CodecErrorKind::LimitExceeded));
    }
    let mut result = Exported {
        compatibility,
        markdown: String::new(),
        losses: Vec::new(),
    };
    let mut ordered: Vec<_> = annotations.iter().enumerate().collect();
    ordered.sort_by_key(|(_, a)| {
        (
            &a.file,
            match a.target {
                Target::File => 0,
                Target::Lines { start, .. } => start,
            },
        )
    });
    let last = ordered.len().saturating_sub(1);
    for (position, (i, a)) in ordered.into_iter().enumerate() {
        validate(a, limits)?;
        let header = match a.target {
            Target::File => format!("## {} (file-level)\n", a.file),
            Target::Lines {
                kind,
                start,
                end: None,
            } => format!("## {}:{} ({})\n", a.file, start, kind.marker()),
            Target::Lines {
                kind,
                start,
                end: Some(end),
            } => format!("## {}:{}-{} ({})\n", a.file, start, end, kind.marker()),
        };
        if header.len() - 1 > limits.line_bytes {
            return Err(fail(CodecErrorKind::LimitExceeded));
        }
        if !result.markdown.is_empty() {
            result.markdown.push('\n');
        }
        result.markdown.push_str(&header);
        for (n, line) in a.body.split('\n').enumerate() {
            if n > 0 {
                result.markdown.push('\n');
            }
            if line.trim_start_matches(' ').starts_with("## ") {
                if line.len() == limits.line_bytes {
                    return Err(fail(CodecErrorKind::LimitExceeded));
                }
                result.markdown.push(' ');
            }
            result.markdown.push_str(line);
        }
        result.markdown.push('\n');
        if a.body.ends_with('\n') && position == last {
            result.losses.push(Loss::TrailingBodyNewline { record: i });
        }
        if result.markdown.len() > limits.output_bytes {
            return Err(fail(CodecErrorKind::LimitExceeded));
        }
    }
    Ok(result)
}

fn append_body(output: &mut String, value: &str, limit: usize) -> Result<(), CodecError> {
    if output
        .len()
        .checked_add(value.len())
        .is_none_or(|len| len > limit)
    {
        return Err(fail(CodecErrorKind::LimitExceeded));
    }
    output.push_str(value);
    Ok(())
}

fn json_string(output: &mut String, value: &str, limit: usize) -> Result<(), CodecError> {
    append_body(output, "\"", limit)?;
    for ch in value.chars() {
        let mut bytes = [0; 4];
        let escaped = match ch {
            '\"' => "\\\"",
            '\\' => "\\\\",
            '\n' => "\\n",
            '\r' => "\\r",
            '\t' => "\\t",
            ch if ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}') => {
                append_body(output, &format!("\\u{:04x}", ch as u32), limit)?;
                continue;
            }
            ch => ch.encode_utf8(&mut bytes),
        };
        append_body(output, escaped, limit)?;
    }
    append_body(output, "\"", limit)
}

fn original_range_body(
    output: &mut String,
    comment: &Comment,
    limit: usize,
) -> Result<(), CodecError> {
    let Target::Lines { kind, start, end } = comment.annotation.target else {
        return Err(fail(CodecErrorKind::InvalidRange));
    };
    append_body(output, "BB comment {\"id\":", limit)?;
    json_string(output, &comment.id, limit)?;
    append_body(output, ",\"file\":", limit)?;
    json_string(output, &comment.annotation.file, limit)?;
    append_body(output, ",\"type\":", limit)?;
    json_string(output, kind.marker(), limit)?;
    append_body(output, &format!(",\"start\":{start},\"end\":"), limit)?;
    append_body(
        output,
        &end.map(|end| end.to_string())
            .unwrap_or_else(|| "null".to_owned()),
        limit,
    )?;
    append_body(output, "}\n\n", limit)
}

pub fn export_comments(
    comments: &[Comment],
    compatibility: Compatibility,
    limits: CodecLimits,
) -> Result<Exported, CodecError> {
    if comments.len() > limits.records {
        return Err(fail(CodecErrorKind::LimitExceeded));
    }
    let mut input_bytes = 0usize;
    let mut seen_ids = BTreeSet::new();
    let mut groups: BTreeMap<(&str, u32, Option<LineType>), Vec<&Comment>> = BTreeMap::new();
    for c in comments {
        input_bytes = input_bytes
            .checked_add(c.id.len())
            .and_then(|n| n.checked_add(c.annotation.file.len()))
            .and_then(|n| n.checked_add(c.annotation.body.len()))
            .ok_or(fail(CodecErrorKind::LimitExceeded))?;
        if input_bytes > limits.input_bytes {
            return Err(fail(CodecErrorKind::LimitExceeded));
        }
        if c.id.is_empty() || !seen_ids.insert(c.id.as_str()) {
            return Err(fail(CodecErrorKind::DuplicateId));
        }
        validate(&c.annotation, limits)?;
        let (line, kind) = match c.annotation.target {
            Target::File => (0, None),
            Target::Lines { kind, start, .. } => (start, Some(kind)),
        };
        groups
            .entry((&c.annotation.file, line, kind))
            .or_default()
            .push(c);
    }
    let mut annotations = Vec::new();
    let mut group_losses = Vec::new();
    let mut omitted_ids = Vec::new();
    let mut structured_ids = Vec::new();
    for mut group in groups.into_values() {
        group.sort_by_key(|c| &c.id);
        let mut annotation = group[0].annotation.clone();
        let ranges_differ = group
            .iter()
            .any(|c| c.annotation.target != annotation.target);
        if ranges_differ {
            let Target::Lines { kind, start, .. } = annotation.target else {
                return Err(fail(CodecErrorKind::InvalidRange));
            };
            annotation.target = Target::Lines {
                kind,
                start,
                end: None,
            };
            group_losses.push(Loss::RangesAggregated {
                file: annotation.file.clone(),
                exported: annotation.target,
                originals: group
                    .iter()
                    .map(|c| OriginalRange {
                        id: c.id.clone(),
                        target: c.annotation.target,
                    })
                    .collect(),
            });
        }
        let mut body = String::new();
        for (i, c) in group.iter().enumerate() {
            if i > 0 {
                append_body(&mut body, "\n\n---\n\n", limits.body_bytes)?;
            }
            if ranges_differ {
                original_range_body(&mut body, c, limits.body_bytes)?;
                structured_ids.push(c.id.clone());
            } else {
                omitted_ids.push(c.id.clone());
            }
            append_body(&mut body, &c.annotation.body, limits.body_bytes)?;
        }
        annotation.body = body;
        if group.len() > 1 {
            group_losses.push(Loss::Aggregated {
                ids: group.iter().map(|c| c.id.clone()).collect(),
            });
        }
        annotations.push(annotation);
    }
    omitted_ids.sort();
    structured_ids.sort();
    let mut losses = Vec::new();
    if !omitted_ids.is_empty() {
        losses.push(Loss::CommentIdsOmitted { ids: omitted_ids });
    }
    if !structured_ids.is_empty() {
        losses.push(Loss::StructuredIdsInBody {
            ids: structured_ids,
        });
    }
    losses.append(&mut group_losses);
    let mut result = format_annotations(&annotations, compatibility, limits)?;
    losses.append(&mut result.losses);
    result.losses = losses;
    Ok(result)
}
