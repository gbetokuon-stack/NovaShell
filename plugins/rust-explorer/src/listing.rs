//! Pure natural comparison & truncation helpers for rust-explorer.

use std::cmp::Ordering;
use std::path::PathBuf;

/// Normalizes a CLI start path argument on Windows.
///
/// Windows Shell `"%1"` on a drive root expands to `"C:\"`, where `\"` escapes the
/// closing quote in `CommandLineToArgvW` and arrives as `C:"`. Normalizing trailing
/// quotes and bare drive prefixes (`C:`) turns that back into `C:\`.
pub fn normalize_start_arg(raw: &str) -> PathBuf {
    let trimmed = raw.trim().trim_matches('"').trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        PathBuf::from(format!("{trimmed}\\"))
    } else {
        PathBuf::from(trimmed)
    }
}

/// Natural ordering: "file2" < "file10".
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let na: String = std::iter::from_fn(|| ai.next_if(|c| c.is_ascii_digit())).collect();
                let nb: String = std::iter::from_fn(|| bi.next_if(|c| c.is_ascii_digit())).collect();
                let o = na
                    .trim_start_matches('0')
                    .len()
                    .cmp(&nb.trim_start_matches('0').len())
                    .then_with(|| na.trim_start_matches('0').cmp(nb.trim_start_matches('0')));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                ai.next();
                bi.next();
            }
        }
    }
}

pub fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_order_places_2_before_10() {
        assert_eq!(natural_cmp("file2.txt", "file10.txt"), Ordering::Less);
        assert_eq!(natural_cmp("a002", "a2"), Ordering::Equal);
    }

    #[test]
    fn normalize_drive_root_from_shell_quote_escape() {
        assert_eq!(normalize_start_arg("C:\""), PathBuf::from("C:\\"));
        assert_eq!(normalize_start_arg("D:"), PathBuf::from("D:\\"));
        assert_eq!(normalize_start_arg("  \"E:\\Data\"  "), PathBuf::from("E:\\Data"));
    }
}
