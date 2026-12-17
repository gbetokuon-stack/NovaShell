//! Undo journal wrapper per plugin, using `winrust_common::journal`.
use std::{fs, io::Write, path::PathBuf, process::Command};
use winrust_common::journal::{Entry, parse_all};

pub(crate) struct Journal(PathBuf);

impl Journal {
    pub(crate) fn open(plugin: &str) -> Result<Self, String> {
        let base = crate::install::journal_dir();
        let path = base.join(format!("{plugin}.txt"));
        if !path.exists() {
            fs::create_dir_all(&base).map_err(|e| e.to_string())?;
            fs::write(&path, "").map_err(|e| e.to_string())?;
        }
        Ok(Self(path))
    }

    fn entries(&self) -> Result<Vec<Entry>, String> {
        let text = fs::read_to_string(&self.0).map_err(|e| e.to_string())?;
        parse_all(&text).map_err(|line| format!("invalid journal line {line}"))
    }

    #[allow(dead_code)]
    pub(crate) fn record(&self, e: Entry) -> Result<(), String> {
        if self.entries()?.iter().any(|x| x.same(&e)) {
            return Ok(());
        }
        let line = e.line().ok_or_else(|| format!("cannot serialize {e:?}"))?;
        let mut f = fs::OpenOptions::new().append(true).open(&self.0).map_err(|e| e.to_string())?;
        writeln!(f, "{line}").and_then(|_| f.sync_all()).map_err(|e| e.to_string())
    }

    pub(crate) fn undo_all(&self) -> Result<(), String> {
        let entries = self.entries()?;
        for e in entries.into_iter().rev() {
            match e {
                Entry::Reg { key, name, old: None } => {
                    let _ = Command::new("reg").args(["delete", &key, "/v", &name, "/f"]).output();
                }
                Entry::Reg { key, name, old: Some((ty, data)) } => {
                    let _ = Command::new("reg").args(["add", &key, "/v", &name, "/t", &ty, "/d", &data, "/f"]).output();
                }
                Entry::Svc { name, mode } => {
                    let _ = Command::new("sc.exe").args(["config", &name, "start=", &mode]).output();
                }
            }
        }
        let _ = fs::remove_file(&self.0);
        Ok(())
    }
}
