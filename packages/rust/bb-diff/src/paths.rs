use crate::ErrorKind;

pub(crate) fn quoted(input: &str) -> Result<(Vec<u8>, &str), ErrorKind> {
    let bytes = input.as_bytes();
    if bytes.first() != Some(&b'"') {
        return Err(ErrorKind::InvalidPath);
    }
    let mut result = Vec::new();
    let mut i = 1;
    while i < bytes.len() {
        let b = bytes[i];
        i += 1;
        match b {
            b'"' => return Ok((result, &input[i..])),
            b'\\' => {
                let c = *bytes.get(i).ok_or(ErrorKind::InvalidPath)?;
                i += 1;
                let escaped = match c {
                    b'a' => 7,
                    b'b' => 8,
                    b't' => b'\t',
                    b'n' => b'\n',
                    b'v' => 11,
                    b'f' => 12,
                    b'r' => b'\r',
                    b'\\' | b'"' => c,
                    b'0'..=b'3' => {
                        let tail = bytes.get(i..i + 2).ok_or(ErrorKind::InvalidPath)?;
                        if !tail.iter().all(|v| matches!(v, b'0'..=b'7')) {
                            return Err(ErrorKind::InvalidPath);
                        }
                        i += 2;
                        (c - b'0') * 64 + (tail[0] - b'0') * 8 + (tail[1] - b'0')
                    }
                    _ => return Err(ErrorKind::InvalidPath),
                };
                result.push(escaped);
            }
            _ => result.push(b),
        }
    }
    Err(ErrorKind::InvalidPath)
}

pub(crate) fn validate(path: &[u8]) -> Result<(), ErrorKind> {
    if path.is_empty()
        || path.contains(&0)
        || path.starts_with(b"/")
        || path
            .split(|b| *b == b'/')
            .any(|p| p.is_empty() || p == b".." || p == b".")
    {
        return Err(ErrorKind::InvalidPath);
    }
    Ok(())
}

pub(crate) fn path(input: &str, prefix: Option<u8>) -> Result<Option<Vec<u8>>, ErrorKind> {
    if input == "/dev/null" {
        return Ok(None);
    }
    let bytes = if input.starts_with('"') {
        let (bytes, rest) = quoted(input)?;
        if !rest.is_empty() {
            return Err(ErrorKind::InvalidPath);
        }
        bytes
    } else {
        if input.bytes().any(|b| b.is_ascii_control()) {
            return Err(ErrorKind::InvalidPath);
        }
        input.as_bytes().to_vec()
    };
    let bytes = if let Some(p) = prefix {
        if !bytes.starts_with(&[p, b'/']) {
            return Err(ErrorKind::InvalidPath);
        }
        bytes[2..].to_vec()
    } else {
        bytes
    };
    validate(&bytes)?;
    Ok(Some(bytes))
}

pub(crate) fn file_header_path(input: &str, prefix: u8) -> Result<Option<Vec<u8>>, ErrorKind> {
    let input = if let Some(name) = input.strip_suffix('\t') {
        if !name.contains(' ') {
            return Err(ErrorKind::InvalidPath);
        }
        name
    } else {
        input
    };
    path(input, Some(prefix))
}

pub(crate) fn git_paths(input: &str) -> Result<(Vec<u8>, Vec<u8>), ErrorKind> {
    if !input.starts_with('"') {
        if input.len() % 2 == 1 {
            let mid = input.len() / 2;
            if input.is_char_boundary(mid) && input.as_bytes()[mid] == b' ' {
                if let (Ok(Some(old)), Ok(Some(new))) = (
                    path(&input[..mid], Some(b'a')),
                    path(&input[mid + 1..], Some(b'b')),
                ) {
                    if old == new {
                        return Ok((old, new));
                    }
                }
            }
        }
        let mut candidates = Vec::new();
        for (i, _) in input.match_indices(' ') {
            let rest = &input[i + 1..];
            if !(rest.starts_with("b/") || rest.starts_with("\"b/")) {
                continue;
            }
            if let (Ok(Some(old)), Ok(Some(new))) =
                (path(&input[..i], Some(b'a')), path(rest, Some(b'b')))
            {
                candidates.push((old, new));
                if candidates.len() > 1 {
                    return Err(ErrorKind::InvalidPath);
                }
            }
        }
        if let Some(equal) = candidates.iter().find(|(a, b)| a == b) {
            return Ok(equal.clone());
        }
        if candidates.len() == 1 {
            return Ok(candidates.remove(0));
        }
        return Err(ErrorKind::InvalidPath);
    }
    let (old, rest) = quoted(input)?;
    let rest = rest.strip_prefix(' ').ok_or(ErrorKind::InvalidPath)?;
    if !old.starts_with(b"a/") {
        return Err(ErrorKind::InvalidPath);
    }
    let old = old[2..].to_vec();
    validate(&old)?;
    let new = path(rest, Some(b'b'))?.ok_or(ErrorKind::InvalidPath)?;
    Ok((old, new))
}

pub(crate) fn binary_paths(
    input: &str,
    old: Option<&[u8]>,
    new: Option<&[u8]>,
) -> Result<(), ErrorKind> {
    let split = if input.starts_with('"') {
        let (_, rest) = quoted(input)?;
        input.len() - rest.len()
    } else {
        match old {
            Some(path) => 2usize
                .checked_add(path.len())
                .ok_or(ErrorKind::InvalidPath)?,
            None => "/dev/null".len(),
        }
    };
    let first = input.get(..split).ok_or(ErrorKind::InvalidPath)?;
    let rest = input
        .get(split..)
        .and_then(|s| s.strip_prefix(" and "))
        .ok_or(ErrorKind::InvalidPath)?;
    let parsed_old = path(first, Some(b'a'))?;
    let parsed_new = path(rest, Some(b'b'))?;
    if parsed_old.as_deref() != old || parsed_new.as_deref() != new {
        return Err(ErrorKind::InvalidPath);
    }
    Ok(())
}
