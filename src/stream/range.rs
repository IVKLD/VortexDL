#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteRange {
    Full,
    Partial(u64, u64),
    Unsatisfiable,
}

impl ByteRange {
    pub fn parse(header: Option<&str>, total: u64) -> Self {
        let Some(spec) = header.and_then(|h| h.trim().strip_prefix("bytes=")) else {
            return Self::Full;
        };
        let Some((start, end)) = spec.split_once('-').filter(|_| !spec.contains(',')) else {
            return Self::Full;
        };
        if total == 0 {
            return Self::Unsatisfiable;
        }
        let last = total - 1;
        if start.is_empty() {
            return match end.parse::<u64>() {
                Ok(n) if n > 0 => Self::Partial(total.saturating_sub(n), last),
                _ => Self::Unsatisfiable,
            };
        }
        let Ok(start) = start.parse::<u64>() else {
            return Self::Unsatisfiable;
        };
        if start >= total {
            return Self::Unsatisfiable;
        }
        match end.parse::<u64>() {
            Ok(e) if e >= start => Self::Partial(start, e.min(last)),
            Err(_) if end.is_empty() => Self::Partial(start, last),
            _ => Self::Unsatisfiable,
        }
    }
}
