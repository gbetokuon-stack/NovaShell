//! Pure undo-journal format & parser (mirrors WinRust's `common/src/journal.rs`).
//! Format (one change per line, oldest first; uninstall replays newest first):
//!   reg|<key>|<name>|-              value did not exist before: undo deletes it
//!   reg|<key>|<name>|<TYPE>|<data>  undo restores value

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Entry {
    Reg {
        key: String,
        name: String,
        old: Option<(String, String)>,
    },
    Svc {
        name: String,
        mode: String,
    },
}

const TYPES: [&str; 3] = ["REG_SZ", "REG_EXPAND_SZ", "REG_DWORD"];

impl Entry {
    pub fn line(&self) -> Option<String> {
        let ok = |s: &str| !s.contains(['\r', '\n']);
        match self {
            Entry::Reg { key, name, old } => {
                if !ok(key) || !ok(name) || key.contains('|') || name.contains('|') {
                    return None;
                }
                match old {
                    None => Some(format!("reg|{key}|{name}|-")),
                    Some((ty, d)) if TYPES.contains(&ty.as_str()) && ok(d) => {
                        Some(format!("reg|{key}|{name}|{ty}|{d}"))
                    }
                    Some(_) => None,
                }
            }
            Entry::Svc { name, mode } => (ok(name)
                && !name.contains('|')
                && ["auto", "delayed-auto", "demand", "disabled"].contains(&mode.as_str()))
            .then(|| format!("svc|{name}|{mode}")),
        }
    }

    pub fn parse(line: &str) -> Option<Entry> {
        let f: Vec<&str> = line.trim_end_matches(['\r', '\n']).splitn(5, '|').collect();
        let s = |i: usize| f[i].to_string();
        match f.as_slice() {
            ["reg", _, _, "-"] => Some(Entry::Reg {
                key: s(1),
                name: s(2),
                old: None,
            }),
            ["reg", _, _, ty, _] if TYPES.contains(ty) => Some(Entry::Reg {
                key: s(1),
                name: s(2),
                old: Some((s(3), s(4))),
            }),
            ["svc", _, _] => Some(Entry::Svc {
                name: s(1),
                mode: s(2),
            })
            .filter(|e| e.line().is_some()),
            _ => None,
        }
    }

    pub fn same(&self, other: &Entry) -> bool {
        match (self, other) {
            (Entry::Reg { key: a, name: b, .. }, Entry::Reg { key: c, name: d, .. }) => {
                a.eq_ignore_ascii_case(c) && b.eq_ignore_ascii_case(d)
            }
            (Entry::Svc { name: a, .. }, Entry::Svc { name: b, .. }) => a.eq_ignore_ascii_case(b),
            _ => false,
        }
    }
}

pub fn parse_all(text: &str) -> Result<Vec<Entry>, usize> {
    text.split_inclusive('\n')
        .enumerate()
        .map(|(i, line)| line.strip_suffix('\n').and_then(Entry::parse).ok_or(i + 1))
        .collect()
}

pub fn svc_mode(start: Option<u32>, delayed: Option<u32>) -> Option<&'static str> {
    match (start?, delayed.unwrap_or(0)) {
        (2, 0) => Some("auto"),
        (2, _) => Some("delayed-auto"),
        (3, _) => Some("demand"),
        (4, _) => Some("disabled"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_reg_and_svc() {
        let samples = [
            Entry::Reg { key: r"HKLM\SOFTWARE\X".into(), name: "Debugger".into(), old: None },
            Entry::Reg { key: r"HKCU\Software\Classes\Directory\shell\open\command".into(), name: String::new(), old: Some(("REG_SZ".into(), r#""C:\a|b.exe" "%1""#.into())) },
            Entry::Svc { name: "WSearch".into(), mode: "delayed-auto".into() },
        ];
        for e in samples {
            assert_eq!(Entry::parse(&e.line().unwrap()), Some(e));
        }
    }

    #[test]
    fn parses_crlf_and_rejects_broken() {
        assert_eq!(parse_all(""), Ok(vec![]));
        assert_eq!(parse_all("reg|K|V|REG_SZ|a|b\r\nsvc|S|auto\r\n").unwrap().len(), 2);
        assert_eq!(parse_all("broken\n"), Err(1));
    }
}
