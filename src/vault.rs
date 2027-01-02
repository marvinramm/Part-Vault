//! What is stored beside the designs. Several computers may share the workspace, and a plugin can
//! not lock a file, so no list is written by two of them: each computer has its own list of the
//! parts it checked in (`_part-vault/c1/computer.json`), and the panel shows all of them as one. A
//! part's versions (`versions/bracket.json`) are written by whoever holds the newest number.
//!
//! A number is taken with claims: a computer makes a folder of its own for it, then looks for the
//! others'. Of two at the same moment at least one sees the other and gives up, whatever the share
//! can lock. It has to be a folder: SolidCraft writes a plugin's files only when its run ends, but
//! makes their folders at once, and removes them again when the run fails.

use serde::{Deserialize, Serialize, de::DeserializeOwned};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Version {
    pub n: u32,
    pub label: String,
    pub saved: String,
    /// The computer, as named in Label settings.
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub comment: String,
}

/// One part's versions, oldest first.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct History {
    pub format: u32,
    #[serde(default)]
    pub versions: Vec<Version>,
}

/// A part's line in the workspace's list.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Part {
    /// The working file, relative to the workspace.
    pub path: String,
    #[serde(default)]
    pub part_number: String,
    pub newest: Version,
    /// Moved away or deleted. The line stays, as another computer's list may have the part too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
}

/// One computer's list, or several put together.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Parts {
    pub format: u32,
    /// Whose list this is.
    #[serde(default)]
    pub computer: String,
    #[serde(default)]
    pub parts: Vec<Part>,
}

impl Default for History {
    fn default() -> Self {
        History { format: 1, versions: vec![] }
    }
}

impl Default for Parts {
    fn default() -> Self {
        Parts { format: 1, computer: String::new(), parts: vec![] }
    }
}

/// Reads one of the two lists. A damaged or newer one is refused, so that it is not replaced.
pub fn parse<T: DeserializeOwned>(bytes: &[u8], file: &str) -> Result<T, String> {
    let damaged = |e: serde_json::Error| format!("{file} in the workspace is damaged ({e}). Rename it, and Part Vault writes it anew");
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(damaged)?;
    match value["format"].as_u64() {
        Some(f) if f > 1 => Err(format!("{file} was written by a newer Part Vault (format {f}). Update the plugin")),
        _ => serde_json::from_value(value).map_err(damaged),
    }
}

impl Parts {
    /// Puts in the part's line. An older line than the one there changes nothing, and a part that is
    /// gone stays so until a newer version is checked in. Returns whether the list changed.
    pub fn put(&mut self, part: Part) -> bool {
        match self.parts.iter_mut().find(|p| p.path == part.path) {
            Some(there) if there.newest.n > part.newest.n || *there == part => return false,
            Some(there) if there.gone && there.newest.n == part.newest.n => return false,
            Some(there) => *there = part,
            None => self.parts.push(part),
        }
        true
    }

    /// The list as a tree: each folder once, its parts under it, folders first.
    pub fn tree(&self) -> Vec<Row<'_>> {
        let mut all: Vec<(Vec<&str>, &Part)> = self.parts.iter().filter(|p| !p.gone).map(|p| (p.path.split('/').collect(), p)).collect();
        // Level by level: a folder comes before a file, then by name without regard to case.
        all.sort_by_cached_key(|(names, _)| names.iter().enumerate().map(|(i, n)| (i + 1 == names.len(), n.to_lowercase(), n.to_string())).collect::<Vec<_>>());
        let mut rows = vec![];
        let mut open: Vec<&str> = vec![];
        for (names, part) in all {
            let (folders, file) = names.split_at(names.len() - 1);
            let same = open.iter().zip(folders).take_while(|(a, b)| a == b).count();
            rows.extend(folders.iter().enumerate().skip(same).map(|(indent, name)| Row::Folder { name, indent }));
            open = folders.to_vec();
            rows.push(Row::Part { part, name: file[0].strip_suffix(".sc").unwrap_or(file[0]), indent: folders.len() });
        }
        rows
    }
}

#[derive(Debug, PartialEq)]
pub enum Row<'a> {
    Folder { name: &'a str, indent: usize },
    Part { part: &'a Part, name: &'a str, indent: usize },
}

/// Both lists as one, each number once, oldest first. `a` wins where both have a number.
pub fn merge(a: &[Version], b: &[Version]) -> Vec<Version> {
    let mut all = a.to_vec();
    all.extend(b.iter().filter(|v| !a.iter().any(|w| w.n == v.n)).cloned());
    all.sort_by_key(|v| v.n);
    all
}

/// The number the next check in gets: the one the model already shows when it was never stored
/// (the first check in, or a number the user set by hand), else one more than the last.
pub fn next(versions: &[Version], shown: u32) -> u32 {
    let last = last(versions);
    if shown > last { shown } else { last + 1 }
}

/// The newest version when the open design does not build on it, because another computer checked
/// it in meanwhile.
pub fn newer<'a>(stored: &'a [Version], open: &[Version]) -> Option<&'a Version> {
    stored.iter().max_by_key(|v| v.n).filter(|v| v.n > last(open))
}

fn last(versions: &[Version]) -> u32 {
    versions.iter().map(|v| v.n).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(n: u32) -> Version {
        Version { n, label: format!("P_v{n:03}"), saved: "2027-01-01 20:30".into(), by: String::new(), comment: String::new() }
    }

    fn p(path: &str, n: u32) -> Part {
        Part { path: path.into(), part_number: String::new(), newest: v(n), gone: false }
    }

    #[test]
    fn the_first_check_in_takes_the_number_on_the_model() {
        assert_eq!(next(&[], 1), 1);
        assert_eq!(next(&[], 0), 1);
    }

    #[test]
    fn later_check_ins_count_up() {
        assert_eq!(next(&[v(1)], 1), 2);
        assert_eq!(next(&[v(1), v(2), v(3)], 2), 4);
    }

    #[test]
    fn a_number_set_by_hand_is_used() {
        assert_eq!(next(&[v(1)], 10), 10);
    }

    #[test]
    fn merging_keeps_each_number_once_in_order() {
        let mut other = v(2);
        other.comment = "other".into();
        assert_eq!(merge(&[v(3), v(2)], &[other, v(1)]), vec![v(1), v(2), v(3)]);
    }

    #[test]
    fn a_version_from_another_computer_is_newer_than_the_open_design() {
        assert_eq!(newer(&[v(1), v(2)], &[v(1)]), Some(&v(2)));
        assert_eq!(newer(&[v(1)], &[]), Some(&v(1)));
        assert_eq!(newer(&[v(1), v(2)], &[v(1), v(2)]), None);
        assert_eq!(newer(&[], &[v(1)]), None);
        assert_eq!(newer(&[], &[]), None);
    }

    #[test]
    fn a_damaged_or_newer_list_is_refused() {
        assert!(parse::<Parts>(b"{", "part-vault.json").unwrap_err().contains("part-vault.json"));
        assert!(parse::<History>(br#"{"format": 2, "versions": "?"}"#, "a.json").unwrap_err().contains("newer"));
        assert_eq!(parse::<Parts>(br#"{"format": 1}"#, "a.json").unwrap(), Parts::default());
    }

    #[test]
    fn a_part_has_one_line_and_an_older_one_does_not_replace_it() {
        let mut parts = Parts::default();
        assert!(parts.put(p("a.sc", 1)));
        assert!(parts.put(p("b.sc", 1)));
        assert!(parts.put(p("a.sc", 2)));
        assert!(!parts.put(p("a.sc", 1)));
        assert!(!parts.put(p("a.sc", 2)));
        assert_eq!(parts.parts, vec![p("a.sc", 2), p("b.sc", 1)]);
    }

    #[test]
    fn a_part_that_is_gone_is_hidden_until_a_newer_check_in() {
        let gone = Part { gone: true, ..p("a.sc", 2) };
        for lines in [[p("a.sc", 2), gone.clone()], [gone.clone(), p("a.sc", 2)]] {
            let mut parts = Parts::default();
            for line in lines {
                parts.put(line);
            }
            assert!(parts.tree().is_empty());
            assert!(parts.put(p("a.sc", 3)));
            assert_eq!(parts.tree().len(), 1);
        }
    }

    #[test]
    fn parts_are_shown_under_their_folders() {
        let mut parts = Parts::default();
        for path in ["z.sc", "GATE/case/lid.sc", "GATE/board.sc", "GATE/case/Base.sc", "arm.sc"] {
            parts.put(p(path, 1));
        }
        let rows: Vec<String> = parts
            .tree()
            .iter()
            .map(|r| match r {
                Row::Folder { name, indent } => format!("{}{name}/", "  ".repeat(*indent)),
                Row::Part { name, indent, .. } => format!("{}{name}", "  ".repeat(*indent)),
            })
            .collect();
        assert_eq!(rows, ["GATE/", "  case/", "    Base", "    lid", "  board", "arm", "z"]);
    }
}
