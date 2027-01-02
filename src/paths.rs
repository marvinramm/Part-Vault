//! Where a design and its versions live inside the workspace folder.

pub const VERSIONS: &str = "versions";

/// A design file as a path relative to the workspace, `/` between the names.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// The working file, `frame/bracket.sc`.
    pub working: String,
    /// The version number, when the open file is a stored version and not the working file.
    pub version: Option<u32>,
}

pub fn place(root: &str, path: &str) -> Result<Place, String> {
    let (root_names, path_names) = (names(root), names(path));
    let windows = root.contains('\\') || path.contains('\\');
    let same = |a: &String, b: &String| if windows { a.to_lowercase() == b.to_lowercase() } else { a == b };
    if path_names.len() <= root_names.len() || !root_names.iter().zip(&path_names).all(|(a, b)| same(a, b)) {
        return Err(format!("{path} is not inside the workspace folder {root}"));
    }
    let inside = &path_names[root_names.len()..];
    if let [folders @ .., versions, file] = inside
        && versions == VERSIONS
        && let Some((stem, n)) = file.strip_suffix(".sc").and_then(|f| f.rsplit_once("_v"))
        && !stem.is_empty()
        && let Ok(version) = n.parse()
    {
        let file = format!("{stem}.sc");
        let working = folders.iter().chain([&file]).cloned().collect::<Vec<_>>().join("/");
        return Ok(Place { working, version: Some(version) });
    }
    Ok(Place { working: inside.join("/"), version: None })
}

fn names(path: &str) -> Vec<String> {
    let path = path.replace('\\', "/");
    let path = path.strip_prefix("//?/").map_or(path.as_str(), |p| p.strip_prefix("UNC/").unwrap_or(p));
    path.split('/').filter(|n| !n.is_empty()).map(String::from).collect()
}

fn beside(working: &str, file: String) -> String {
    match working.rsplit_once('/') {
        Some((folder, _)) => format!("{folder}/{VERSIONS}/{file}"),
        None => format!("{VERSIONS}/{file}"),
    }
}

/// Whether the open file is the design `working`, or a stored version of it, wherever the workspace
/// is. Entries that only read cannot ask for the workspace's folder.
pub fn belongs(path: &str, working: &str) -> bool {
    let (path, working) = (names(path), names(working));
    if working.is_empty() || path.len() < working.len() {
        return false;
    }
    let same = |root: &[String]| place(&root.join("/"), &path.join("/")).is_ok_and(|p| p.working == working.join("/"));
    same(&path[..path.len() - working.len()]) || same(&path[..(path.len() - working.len()).saturating_sub(1)])
}

/// Where a file on a mapped Windows drive may be in a workspace given as a network path, longest
/// first.
pub fn tails(root: &str, path: &str) -> Vec<String> {
    let drive = |p: &str| p.replace("\\\\?\\", "").as_bytes().get(1) == Some(&b':');
    if !root.starts_with("\\\\") || drive(root) || !drive(path) {
        return vec![];
    }
    let names = names(path);
    (1..names.len()).map(|i| names[i..].join("/")).collect()
}

/// `frame/bracket.sc`, 3 -> `frame/versions/bracket_v003.sc`
pub fn version_file(working: &str, version: u32) -> String {
    beside(working, format!("{}_v{version:03}.sc", stem(working)))
}

/// `frame/bracket.sc` -> `frame/versions/bracket.json`, the list of its versions.
pub fn history_file(working: &str) -> String {
    beside(working, format!("{}.json", stem(working)))
}

/// The folder for the plugin's own files. SolidCraft gives a plugin no hidden ones.
pub const OWN: &str = "_part-vault";

/// A computer's own folder in the workspace.
pub fn computer(slot: u32) -> String {
    format!("{OWN}/c{slot}")
}

/// The folder that says computer `slot` is taking this version number of the design at `working`.
pub fn claim(working: &str, version: u32, slot: u32) -> String {
    format!("{OWN}/numbers/{}/v{version:03}/c{slot}", working.strip_suffix(".sc").unwrap_or(working))
}

/// The folder a file is in, empty for the workspace itself.
pub fn folder(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// `frame/bracket.sc` -> `bracket`
pub fn stem(working: &str) -> &str {
    let file = working.rsplit('/').next().unwrap_or(working);
    file.rsplit_once('.').map_or(file, |(stem, _)| stem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_design_in_the_workspace() {
        assert_eq!(place("/home/m/CAD", "/home/m/CAD/frame/bracket.sc").unwrap(), Place { working: "frame/bracket.sc".into(), version: None });
        assert_eq!(place("/home/m/CAD/", "/home/m/CAD/bracket.sc").unwrap().working, "bracket.sc");
    }

    #[test]
    fn windows_paths_ignore_case_and_prefix() {
        let p = place(r"\\?\C:\Users\M\CAD", r"c:\users\m\cad\Frame\Bracket.sc").unwrap();
        assert_eq!(p.working, "Frame/Bracket.sc");
    }

    #[test]
    fn a_folder_with_the_same_start_is_outside() {
        assert!(place("/home/m/CAD", "/home/m/CAD-old/bracket.sc").is_err());
        assert!(place("/home/m/CAD", "/tmp/bracket.sc").unwrap_err().contains("/home/m/CAD"));
    }

    #[test]
    fn a_stored_version_belongs_to_its_working_file() {
        assert_eq!(place("/c", "/c/frame/versions/bracket_v012.sc").unwrap(), Place { working: "frame/bracket.sc".into(), version: Some(12) });
        assert_eq!(place("/c", "/c/versions/my_v2_part_v003.sc").unwrap(), Place { working: "my_v2_part.sc".into(), version: Some(3) });
        // Something else someone keeps in a folder of that name.
        assert_eq!(place("/c", "/c/versions/notes.sc").unwrap(), Place { working: "versions/notes.sc".into(), version: None });
    }

    #[test]
    fn a_path_belongs_to_its_working_file_and_no_other() {
        assert!(belongs("/home/m/CAD/frame/bracket.sc", "frame/bracket.sc"));
        assert!(belongs(r"C:\CAD\frame\versions\bracket_v002.sc", "frame/bracket.sc"));
        assert!(!belongs("/home/m/CAD/frame/bracket2.sc", "frame/bracket.sc"));
        assert!(!belongs("/home/m/CAD/mainframe/bracket.sc", "frame/bracket.sc"));
        assert!(!belongs("/home/m/CAD/frame/bracket.sc", ""));
    }

    #[test]
    fn names_of_stored_files() {
        assert_eq!(version_file("frame/bracket.sc", 3), "frame/versions/bracket_v003.sc");
        assert_eq!(version_file("bracket.sc", 1000), "versions/bracket_v1000.sc");
        assert_eq!(stem("frame/bracket.sc"), "bracket");
        assert_eq!(history_file("frame/bracket.sc"), "frame/versions/bracket.json");
        assert_eq!(computer(2), "_part-vault/c2");
        assert_eq!(claim("frame/bracket.sc", 3, 2), "_part-vault/numbers/frame/bracket/v003/c2");
    }

    #[test]
    fn network_paths_on_windows() {
        let unc = r"\\?\UNC\nas\cad";
        assert_eq!(place(unc, r"\\NAS\cad\frame\bracket.sc").unwrap().working, "frame/bracket.sc");
    }

    #[test]
    fn a_mapped_drive_is_told_apart_from_a_folder_elsewhere() {
        // `Z:` may be the share; the plugin then looks which of these is in it, longest first.
        assert_eq!(tails(r"\\?\UNC\nas\cad", r"Z:\frame\bracket.sc"), ["frame/bracket.sc", "bracket.sc"]);
        assert!(tails(r"C:\CAD", r"Z:\frame\bracket.sc").is_empty());
        assert!(tails("/mnt/cad", "/tmp/bracket.sc").is_empty());
    }
}
