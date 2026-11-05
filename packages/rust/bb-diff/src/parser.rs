use crate::{Diagnostic, ErrorKind, Limits, PatchFile, PatchHunk, PatchLine, PatchLineKind, paths};
use std::borrow::Cow;

fn number(value: &str) -> Option<u32> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

fn parse_range(value: &str) -> Option<(u32, u32)> {
    match value.split_once(',') {
        Some((start, count)) => Some((number(start)?, number(count)?)),
        None => Some((number(value)?, 1)),
    }
}

pub fn parse_hunk_header(line: &str) -> Option<(u32, u32, u32, u32, String)> {
    let rest = line.strip_prefix("@@ -")?;
    let (ranges, section) = rest.split_once(" @@")?;
    if !section.is_empty() && !section.starts_with(' ') {
        return None;
    }
    let (old, new) = ranges.split_once(" +")?;
    let (old_start, old_count) = parse_range(old)?;
    let (new_start, new_count) = parse_range(new)?;
    Some((
        old_start,
        old_count,
        new_start,
        new_count,
        section.trim().to_owned(),
    ))
}

#[derive(Default)]
struct FileState {
    file: PatchFile,
    git: bool,
    git_old: Option<Vec<u8>>,
    git_new: Option<Vec<u8>>,
    old_header: bool,
    new_header: bool,
    rename_from: bool,
    rename_to: bool,
    copy_from: bool,
    copy_to: bool,
    eof_old: bool,
    eof_new: bool,
    bytes: usize,
}

struct Parser {
    strict: bool,
    limits: Limits,
    files: Vec<PatchFile>,
    current: Option<FileState>,
    old: u32,
    new: u32,
    old_remaining: u32,
    new_remaining: u32,
    in_hunk: bool,
    total_hunks: usize,
    total_lines: usize,
}

impl Parser {
    fn require(&self, valid: bool, kind: ErrorKind) -> Result<(), ErrorKind> {
        if self.strict && !valid {
            Err(kind)
        } else {
            Ok(())
        }
    }

    fn finish_hunk(&self) -> Result<(), ErrorKind> {
        self.require(
            self.old_remaining == 0 && self.new_remaining == 0,
            ErrorKind::CountMismatch,
        )
    }

    fn finish_file(&mut self) -> Result<(), ErrorKind> {
        self.finish_hunk()?;
        if let Some(state) = self.current.take() {
            self.require(state.git, ErrorKind::InvalidHeader)?;
            let f = &state.file;
            self.require(
                f.old_path_bytes.is_some() || f.new_path_bytes.is_some(),
                ErrorKind::InvalidPath,
            )?;
            self.require(
                state.old_header == state.new_header,
                ErrorKind::InvalidHeader,
            )?;
            self.require(
                state.rename_from == state.rename_to && state.copy_from == state.copy_to,
                ErrorKind::InvalidMetadata,
            )?;
            self.require(!(f.is_new && f.is_deleted), ErrorKind::InvalidMetadata)?;
            self.require(
                !state.git || !(f.is_new || f.is_deleted) || state.git_old == state.git_new,
                ErrorKind::InvalidPath,
            )?;
            self.require(
                !f.hunks.is_empty()
                    || f.is_binary
                    || state.rename_from
                    || state.copy_from
                    || f.old_mode.is_some()
                    || f.new_mode.is_some(),
                ErrorKind::InvalidHeader,
            )?;
            self.require(
                f.old_path_bytes == f.new_path_bytes
                    || f.is_new
                    || f.is_deleted
                    || state.rename_from
                    || state.copy_from,
                ErrorKind::InvalidMetadata,
            )?;
            self.require(
                !((state.rename_from || state.copy_from) && (f.is_new || f.is_deleted))
                    && !(state.rename_from && state.copy_from),
                ErrorKind::InvalidMetadata,
            )?;
            self.require(
                !f.is_binary || f.hunks.is_empty(),
                ErrorKind::InvalidMetadata,
            )?;
            self.require(
                f.old_mode.is_some() == f.new_mode.is_some() || f.is_new || f.is_deleted,
                ErrorKind::InvalidMetadata,
            )?;
            if self.files.len() >= self.limits.files {
                return Err(ErrorKind::LimitExceeded);
            }
            self.files.push(state.file);
        }
        self.in_hunk = false;
        Ok(())
    }

    fn set_path(
        &mut self,
        old: bool,
        value: Option<Vec<u8>>,
        compare: bool,
    ) -> Result<(), ErrorKind> {
        let strict = self.strict;
        let state = self.current.get_or_insert_with(FileState::default);
        let previous = if old {
            &mut state.file.old_path_bytes
        } else {
            &mut state.file.new_path_bytes
        };
        if strict && compare && previous.is_some() && value.is_some() && *previous != value {
            return Err(ErrorKind::InvalidPath);
        }
        *previous = value.clone();
        let label = value.map(|p| String::from_utf8_lossy(&p).into_owned());
        if old {
            state.file.old_path = label;
        } else {
            state.file.new_path = label;
        }
        Ok(())
    }

    fn file_path(&mut self, line: &str, old: bool) -> Result<(), ErrorKind> {
        if self.strict && !self.current.as_ref().is_some_and(|s| s.git) {
            return Err(ErrorKind::InvalidHeader);
        }
        if old
            && self
                .current
                .as_ref()
                .is_some_and(|s| !s.file.hunks.is_empty())
        {
            if self.strict {
                return Err(ErrorKind::CountMismatch);
            }
            self.finish_file()?;
        }
        if self.strict
            && self.current.as_ref().is_some_and(|s| {
                if old {
                    s.file.is_new && line != "/dev/null"
                } else {
                    s.file.is_deleted && line != "/dev/null"
                }
            })
        {
            return Err(ErrorKind::InvalidPath);
        }
        let prefix = if old { 'a' } else { 'b' };
        let value = if self.strict {
            paths::file_header_path(line, prefix as u8)?
        } else {
            let line = line.split('\t').next().unwrap_or(line).trim_end();
            if line == "/dev/null" {
                None
            } else {
                Some(
                    line.strip_prefix("a/")
                        .or_else(|| line.strip_prefix("b/"))
                        .unwrap_or(line)
                        .as_bytes()
                        .to_vec(),
                )
            }
        };
        let state = self.current.get_or_insert_with(FileState::default);
        if self.strict
            && (if old {
                state.old_header || state.new_header
            } else {
                !state.old_header || state.new_header
            })
        {
            return Err(ErrorKind::InvalidHeader);
        }
        if old {
            state.old_header = true;
        } else {
            state.new_header = true;
        }
        if value.is_none() {
            if old {
                state.file.is_new = true;
            } else {
                state.file.is_deleted = true;
            }
        }
        self.set_path(old, value, true)
    }

    fn hunk(&mut self, line: &str) -> Result<(), ErrorKind> {
        self.finish_hunk()?;
        let Some((os, oc, ns, nc, section)) = parse_hunk_header(line) else {
            return self.require(false, ErrorKind::InvalidHeader);
        };
        self.require(
            (oc == 0 || os > 0) && (nc == 0 || ns > 0) && (oc != 0 || nc != 0),
            ErrorKind::InvalidCoordinate,
        )?;
        self.require(
            os.checked_add(oc).is_some() && ns.checked_add(nc).is_some(),
            ErrorKind::InvalidCoordinate,
        )?;
        let state = self.current.get_or_insert_with(FileState::default);
        if self.strict {
            if !state.old_header || !state.new_header || state.file.is_binary {
                return Err(ErrorKind::InvalidHeader);
            }
            if (state.file.is_new && oc > 0) || (state.file.is_deleted && nc > 0) {
                return Err(ErrorKind::InvalidCoordinate);
            }
            let position = |start: u32, count: u32| u64::from(start) + u64::from(count == 0);
            let (old_end, new_end) = state
                .file
                .hunks
                .last()
                .map(|last| {
                    (
                        position(last.old_start, last.old_count) + u64::from(last.old_count),
                        position(last.new_start, last.new_count) + u64::from(last.new_count),
                    )
                })
                .unwrap_or((1, 1));
            let old_start = position(os, oc);
            let new_start = position(ns, nc);
            if old_start < old_end
                || new_start < new_end
                || old_start - old_end != new_start - new_end
            {
                return Err(ErrorKind::InvalidCoordinate);
            }
        }
        self.total_hunks += 1;
        if self.total_hunks > self.limits.hunks {
            return Err(ErrorKind::LimitExceeded);
        }
        state.file.hunks.push(PatchHunk {
            header: line.to_owned(),
            section,
            old_start: os,
            old_count: oc,
            new_start: ns,
            new_count: nc,
            lines: Vec::new(),
        });
        self.old = os;
        self.new = ns;
        self.old_remaining = oc;
        self.new_remaining = nc;
        self.in_hunk = oc > 0 || nc > 0;
        Ok(())
    }

    fn body(&mut self, line: &str) -> Result<(), ErrorKind> {
        let strict = self.strict;
        let state = self.current.as_mut().ok_or(ErrorKind::UnexpectedLine)?;
        let hunk = state
            .file
            .hunks
            .last_mut()
            .ok_or(ErrorKind::UnexpectedLine)?;
        let (kind, text, old, new) = match line.as_bytes().first() {
            Some(b'+') => (PatchLineKind::Added, &line[1..], false, true),
            Some(b'-') => (PatchLineKind::Removed, &line[1..], true, false),
            Some(b' ') => (PatchLineKind::Context, &line[1..], true, true),
            Some(b'\\') if !strict => (PatchLineKind::NoNewline, line, false, false),
            _ if !strict => (PatchLineKind::Context, line, true, true),
            _ => return Err(ErrorKind::UnexpectedLine),
        };
        if strict && ((old && self.old_remaining == 0) || (new && self.new_remaining == 0)) {
            return Err(ErrorKind::CountMismatch);
        }
        if strict && ((old && state.eof_old) || (new && state.eof_new)) {
            return Err(ErrorKind::InvalidEof);
        }
        hunk.lines.push(PatchLine {
            kind,
            text: text.to_owned(),
            old_line: old.then_some(self.old),
            new_line: new.then_some(self.new),
        });
        if old {
            self.old = self.old.saturating_add(1);
            self.old_remaining = self.old_remaining.saturating_sub(1);
        }
        if new {
            self.new = self.new.saturating_add(1);
            self.new_remaining = self.new_remaining.saturating_sub(1);
        }
        self.in_hunk = self.old_remaining > 0 || self.new_remaining > 0;
        Ok(())
    }

    fn eof(&mut self, line: &str) -> Result<(), ErrorKind> {
        self.require(
            line == "\\ No newline at end of file",
            ErrorKind::InvalidEof,
        )?;
        let Some(state) = self.current.as_mut() else {
            return self.require(false, ErrorKind::InvalidEof);
        };
        let Some(hunk) = state.file.hunks.last_mut() else {
            return if self.strict {
                Err(ErrorKind::InvalidEof)
            } else {
                Ok(())
            };
        };
        if self.strict {
            let last = hunk.lines.last().ok_or(ErrorKind::InvalidEof)?;
            if last.kind == PatchLineKind::NoNewline {
                return Err(ErrorKind::InvalidEof);
            }
            if last.old_line.is_some() {
                state.eof_old = true;
            }
            if last.new_line.is_some() {
                state.eof_new = true;
            }
        }
        hunk.lines.push(PatchLine {
            kind: PatchLineKind::NoNewline,
            text: line.to_owned(),
            old_line: None,
            new_line: None,
        });
        Ok(())
    }

    fn metadata(&mut self, line: &str) -> Result<(), ErrorKind> {
        let strict = self.strict;
        let state = self.current.get_or_insert_with(FileState::default);
        if strict
            && (!state.git
                || state.old_header
                || !state.file.hunks.is_empty()
                || state.file.is_binary)
        {
            return Err(ErrorKind::InvalidMetadata);
        }
        let mut recognized = true;
        if let Some((prefix, old, renamed)) = [
            ("rename from ", true, true),
            ("rename to ", false, true),
            ("copy from ", true, false),
            ("copy to ", false, false),
        ]
        .into_iter()
        .find(|(p, _, _)| line.starts_with(p))
        {
            let value = if strict {
                paths::path(&line[prefix.len()..], None)?
            } else {
                Some(line[prefix.len()..].as_bytes().to_vec())
            };
            if strict && value.is_none() {
                return Err(ErrorKind::InvalidPath);
            }
            let flag = match (old, renamed) {
                (true, true) => &mut state.rename_from,
                (false, true) => &mut state.rename_to,
                (true, false) => &mut state.copy_from,
                (false, false) => &mut state.copy_to,
            };
            if strict && *flag {
                return Err(ErrorKind::InvalidMetadata);
            }
            *flag = true;
            self.set_path(old, value, true)?;
        } else if let Some((prefix, old, new_file, deleted)) = [
            ("new file mode ", false, true, false),
            ("deleted file mode ", true, false, true),
            ("old mode ", true, false, false),
            ("new mode ", false, false, false),
        ]
        .into_iter()
        .find(|(p, _, _, _)| line.starts_with(p))
        {
            let mode = &line[prefix.len()..];
            if strict && !["100644", "100755", "120000", "160000"].contains(&mode) {
                return Err(ErrorKind::InvalidMetadata);
            }
            let slot = if old {
                &mut state.file.old_mode
            } else {
                &mut state.file.new_mode
            };
            if strict && slot.is_some() {
                return Err(ErrorKind::InvalidMetadata);
            }
            *slot = Some(mode.to_owned());
            state.file.is_new |= new_file;
            state.file.is_deleted |= deleted;
            if new_file {
                state.file.old_path = None;
                state.file.old_path_bytes = None;
            }
            if deleted {
                state.file.new_path = None;
                state.file.new_path_bytes = None;
            }
        } else if let Some(rest) = line.strip_prefix("index ") {
            if strict {
                if state.file.metadata.iter().any(|m| m.starts_with("index ")) {
                    return Err(ErrorKind::InvalidMetadata);
                }
                let mut parts = rest.split(' ');
                let (a, b) = parts
                    .next()
                    .and_then(|p| p.split_once(".."))
                    .ok_or(ErrorKind::InvalidMetadata)?;
                if ![a, b].iter().all(|p| {
                    (4..=64).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_hexdigit())
                }) {
                    return Err(ErrorKind::InvalidMetadata);
                }
                if let Some(mode) = parts.next() {
                    if !["100644", "100755", "120000", "160000"].contains(&mode) {
                        return Err(ErrorKind::InvalidMetadata);
                    }
                }
                if parts.next().is_some() {
                    return Err(ErrorKind::InvalidMetadata);
                }
            }
        } else if let Some(rest) = line
            .strip_prefix("similarity index ")
            .or_else(|| line.strip_prefix("dissimilarity index "))
        {
            if strict
                && state.file.metadata.iter().any(|m| {
                    m.starts_with("similarity index ") || m.starts_with("dissimilarity index ")
                })
            {
                return Err(ErrorKind::InvalidMetadata);
            }
            if strict
                && !rest
                    .strip_suffix('%')
                    .and_then(number)
                    .is_some_and(|n| n <= 100)
            {
                return Err(ErrorKind::InvalidMetadata);
            }
        } else {
            recognized = false;
        }
        if strict && !recognized {
            return Err(ErrorKind::UnexpectedLine);
        }
        if recognized {
            self.current
                .as_mut()
                .unwrap()
                .file
                .metadata
                .push(line.to_owned());
        }
        Ok(())
    }

    fn line(&mut self, line: &str, bytes: usize) -> Result<(), ErrorKind> {
        self.total_lines += 1;
        if self.total_lines > self.limits.lines || line.len() > self.limits.line_bytes {
            return Err(ErrorKind::LimitExceeded);
        }
        if line.starts_with("diff --cc ")
            || line.starts_with("diff --combined ")
            || line.starts_with("@@@")
        {
            return self.require(false, ErrorKind::UnsupportedPatch);
        }
        if let Some(rest) = line.strip_prefix("diff --git ") {
            self.finish_file()?;
            self.current = Some(FileState {
                git: true,
                ..FileState::default()
            });
            match paths::git_paths(rest) {
                Ok((old, new)) => {
                    let state = self.current.as_mut().unwrap();
                    state.git_old = Some(old.clone());
                    state.git_new = Some(new.clone());
                    self.set_path(true, Some(old), false)?;
                    self.set_path(false, Some(new), false)?;
                }
                Err(e) if self.strict => return Err(e),
                _ => {}
            }
        } else if line.starts_with("@@") {
            self.hunk(line)?;
        } else if line.starts_with('\\') {
            self.eof(line)?;
        } else if self.in_hunk {
            self.body(line)?;
        } else if let Some(rest) = line.strip_prefix("--- ") {
            self.file_path(rest, true)?;
        } else if let Some(rest) = line.strip_prefix("+++ ") {
            self.file_path(rest, false)?;
        } else if line == "GIT binary patch" {
            if self.strict {
                return Err(ErrorKind::UnsupportedPatch);
            }
            self.current
                .get_or_insert_with(FileState::default)
                .file
                .is_binary = true;
        } else if line.starts_with("Binary files ") && line.ends_with(" differ") {
            if self.strict && self.current.is_none() {
                return Err(ErrorKind::InvalidHeader);
            }
            let state = self.current.get_or_insert_with(FileState::default);
            if self.strict {
                if !state.git
                    || state.old_header
                    || !state.file.hunks.is_empty()
                    || state.file.is_binary
                {
                    return Err(ErrorKind::InvalidMetadata);
                }
                let body = &line[13..line.len() - 7];
                paths::binary_paths(
                    body,
                    state.file.old_path_bytes.as_deref(),
                    state.file.new_path_bytes.as_deref(),
                )?;
            }
            state.file.is_binary = true;
        } else if self.strict
            && self
                .current
                .as_ref()
                .is_some_and(|s| !s.file.hunks.is_empty())
            && line.starts_with(['+', '-', ' '])
        {
            return Err(ErrorKind::CountMismatch);
        } else {
            self.metadata(line)?;
        }
        if let Some(state) = self.current.as_mut() {
            state.bytes = state
                .bytes
                .checked_add(bytes)
                .ok_or(ErrorKind::LimitExceeded)?;
            if state.bytes > self.limits.file_bytes {
                return Err(ErrorKind::LimitExceeded);
            }
        }
        Ok(())
    }
}

fn parse(input: &str, strict: bool, limits: Limits) -> Result<Vec<PatchFile>, Diagnostic> {
    let text = if strict {
        Cow::Borrowed(input)
    } else {
        Cow::Owned(input.replace("\r\n", "\n"))
    };
    let mut parser = Parser {
        strict,
        limits,
        files: Vec::new(),
        current: None,
        old: 0,
        new: 0,
        old_remaining: 0,
        new_remaining: 0,
        in_hunk: false,
        total_hunks: 0,
        total_lines: 0,
    };
    let mut offset = 0;
    let mut line_no = 0;
    for raw in text.split_inclusive('\n') {
        line_no += 1;
        let line = raw.strip_suffix('\n').unwrap_or(raw);
        let error = |kind| Diagnostic {
            kind,
            line: line_no,
            byte_offset: offset,
        };
        if strict && !raw.ends_with('\n') {
            return Err(error(ErrorKind::InvalidEof));
        }
        parser.line(line, raw.len()).map_err(error)?;
        offset += raw.len();
    }
    parser.finish_file().map_err(|kind| Diagnostic {
        kind,
        line: line_no + 1,
        byte_offset: offset,
    })?;
    Ok(parser.files)
}

pub fn parse_patch(input: &[u8], limits: Limits) -> Result<Vec<PatchFile>, Diagnostic> {
    if input.len() > limits.input_bytes {
        return Err(Diagnostic {
            kind: ErrorKind::LimitExceeded,
            line: 1,
            byte_offset: 0,
        });
    }
    let text = std::str::from_utf8(input).map_err(|e| Diagnostic {
        kind: ErrorKind::InvalidUtf8,
        line: input[..e.valid_up_to()]
            .iter()
            .filter(|b| **b == b'\n')
            .count()
            + 1,
        byte_offset: e.valid_up_to(),
    })?;
    parse(text, true, limits)
}

pub fn parse_display_patch(input: &str) -> Vec<PatchFile> {
    let limits = Limits {
        input_bytes: usize::MAX,
        file_bytes: usize::MAX,
        line_bytes: usize::MAX,
        files: usize::MAX,
        hunks: usize::MAX,
        lines: usize::MAX,
    };
    parse(input, false, limits).unwrap_or_default()
}
