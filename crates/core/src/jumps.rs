//! What programs offer in the menu of their button on the taskbar: recent folders, sites, things to do.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Jump {
    pub label: String,
    pub exe: String,
    pub args: String,
}
/// Without a title these are the tasks of the program, which stay the same.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    pub title: String,
    pub jumps: Vec<Jump>,
}

impl Group {
    fn named(&self) -> impl Iterator<Item = &Jump> {
        self.jumps.iter().filter(|j| !j.label.is_empty())
    }
    /// A program can supply just tasks and leave the recent files to Windows.
    pub fn has_files(&self) -> bool {
        !self.title.is_empty() && self.named().next().is_some()
    }
}

/// Windows names the file of a program after the CRC-64 of its id in capitals.
pub fn file_name(id: &str) -> String {
    let mut c = u64::MAX;
    for b in id.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes) {
        c ^= b as u64;
        for _ in 0..8 {
            c = if c & 1 == 1 { c >> 1 ^ 0x92C6_4265_D321_39A4 } else { c >> 1 };
        }
    }
    format!("{c:x}.customDestinations-ms")
}

/// Names and paths in order of use. Give the folder too when two files have the same name.
pub fn documents(files: impl IntoIterator<Item = String>) -> Vec<(String, String)> {
    let mut seen = std::collections::HashSet::new();
    let files: Vec<_> = files.into_iter().filter(|p| seen.insert(p.to_lowercase())).collect();
    let mut names = std::collections::HashMap::new();
    for path in &files {
        if let Some((_, name)) = path.rsplit_once('\\') {
            *names.entry(name.to_lowercase()).or_insert(0) += 1;
        }
    }
    files
        .into_iter()
        .filter_map(|path| {
            let (folder, name) = path.rsplit_once('\\')?;
            let label = if names[&name.to_lowercase()] > 1 { format!("{name} — {folder}") } else { name.to_string() };
            Some((label, path))
        })
        .collect()
}

/// What fits in a menu: the program's own order, no more than `most` in all, without `known`, which the menu has already.
pub fn fit(groups: &[Group], most: usize, known: &[&str]) -> Vec<Group> {
    let mut left = most;
    let mut out: Vec<Group> = groups
        .iter()
        .map(|g| {
            let fresh = g.named().filter(|j| !g.title.is_empty() || !known.iter().any(|k| k.to_lowercase() == j.label.to_lowercase()));
            let jumps: Vec<_> = fresh.take(left).cloned().collect();
            left -= jumps.len();
            Group { title: g.title.clone(), jumps }
        })
        .collect();
    out.retain(|g| !g.jumps.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn files_are_named_like_windows_does() {
        assert_eq!(file_name("Microsoft.VisualStudioCode"), "1ced32d74a95c7bc.customDestinations-ms");
        assert_eq!(file_name("chrome"), "5d696d521de238c3.customDestinations-ms");
    }
    #[test]
    fn tasks_and_placeholders_leave_the_files_to_windows() {
        let mut g = Group::default();
        assert!(!g.has_files());
        g.jumps.push(Jump { label: "New window".into(), ..Default::default() });
        assert!(!g.has_files());
        g.title = "Recent".into();
        assert!(g.has_files());
        g.jumps[0].label.clear();
        assert!(!g.has_files());
    }
    #[test]
    fn recent_projects_keep_their_paths_and_windows_order() {
        let files = [r"D:\My work\画板.slnx", r"C:\One\Demo.sln", r"c:\one\DEMO.sln", r"C:\Two\Demo.sln"];
        let docs = documents(files.map(String::from));
        assert_eq!(docs.len(), 3);
        assert_eq!(docs[0], ("画板.slnx".into(), files[0].into()));
        assert_ne!(docs[1].0, docs[2].0);
        assert_eq!(docs[1].1, files[1]);
        assert_eq!(docs[2].1, files[3]);
    }
    #[test]
    fn a_menu_takes_what_fits() {
        let g = |title: &str, labels: &[&str]| Group { title: title.into(), jumps: labels.iter().map(|l| Jump { label: l.to_string(), ..Default::default() }).collect() };
        let all = [g("", &["New Window", "Agents"]), g("Recent", &["a", "", "New window", "b", "c"]), g("More", &["d"])];
        assert_eq!(fit(&all, 4, &["New window"]), [g("", &["Agents"]), g("Recent", &["a", "New window", "b"])]);
        assert_eq!(fit(&all, 0, &[]), []);
    }
}
