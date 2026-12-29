//! Jump Lists for the app whose icon was clicked. Only ordinary strings leave the COM worker.
//! Neither the list nor the arguments of an application task are written to disk.
use crate::util::{self, reg_u32, take, text};
use smooth_core::tasks::EXPLORER;
use std::collections::HashSet;
use std::path::Path;
use windows::core::*;
use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::Shell::{Common::IObjectArray, PropertiesSystem::IPropertyStore, *};

const LIMIT: u32 = 32;

pub struct List {
    pub id: String,
    pub projects: bool,
    pub groups: Vec<Group>,
}

pub struct Group {
    pub section: Section,
    pub items: Vec<Item>,
}

#[derive(PartialEq, Eq)]
pub enum Section {
    Pinned,
    Recent,
    Frequent,
    Custom(String),
    Tasks,
}

pub struct Item {
    pub title: String,
    pub action: Action,
}

/// A link published by the application is different from a document to open with it.
#[derive(Clone)]
pub enum Action {
    Folder(String),
    Document(String, String),
    Packaged(String, String),
    Task(String, String),
}

impl Action {
    pub fn path(&self) -> Option<&str> {
        match self {
            Self::Folder(path) | Self::Document(_, path) | Self::Packaged(_, path) => Some(path),
            Self::Task(..) => None,
        }
    }

    pub fn open(&self) -> bool {
        match self {
            Self::Folder(path) => Path::new(path).is_dir() && util::open(path),
            Self::Document(exe, path) => {
                // Preserve the selected IDE/version and pass exactly one argument, including spaces.
                Path::new(path).exists() && std::process::Command::new(exe).arg(path).spawn().is_ok()
            }
            Self::Packaged(id, path) => activate_file(id, path).is_ok(),
            Self::Task(exe, args) => util::run(exe, args, false),
        }
    }
}

fn activate_file(id: &str, path: &str) -> Result<()> {
    unsafe {
        let manager: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let files: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item)?;
        manager.ActivateForFile(&HSTRING::from(id), &files, w!("open"))?;
        Ok(())
    }
}

fn history_enabled() -> bool {
    let explorer = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
    let policy = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
    reg_u32(HKEY_CURRENT_USER, explorer, "Start_TrackDocs") != Some(0)
        && ![HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].iter().any(|&key| reg_u32(key, policy, "NoRecentDocsHistory") == Some(1) || reg_u32(key, policy, "NoRecentDocsMenu") == Some(1))
}

struct Reader {
    list: List,
    exe: String,
    seen: HashSet<String>,
    fixed: Vec<char>,
}

fn program(s: &str) -> bool {
    Path::new(s).is_absolute() && Path::new(s).extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}

// Skip missing local files. Never connect to a network path or wake removable media
// to populate a menu, and don't mistake an access error for a deleted document.
fn available(path: &str, fixed: &[char]) -> bool {
    let Some(letter) = path.chars().next().filter(|ch| ch.is_ascii_alphabetic() && path.as_bytes().get(1) == Some(&b':')) else { return true };
    !fixed.contains(&letter.to_ascii_uppercase()) || Path::new(path).try_exists().unwrap_or(true)
}

impl Reader {
    fn new(id: String, exe: String) -> Self {
        let projects = Path::new(&exe).file_name().is_some_and(|n| n.eq_ignore_ascii_case("devenv.exe"));
        Self { list: List { id, projects, groups: Vec::new() }, exe, seen: HashSet::new(), fixed: Vec::new() }
    }

    fn document(&self, path: String) -> Option<Item> {
        let file = Path::new(&path);
        if !file.is_absolute() || path.contains(['\0', '"']) {
            return None;
        }
        let title = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
        let action = if self.list.id.eq_ignore_ascii_case(EXPLORER) {
            Action::Folder(path)
        } else if self.list.id.contains('!') {
            Action::Packaged(self.list.id.clone(), path)
        } else if program(&self.exe) {
            Action::Document(self.exe.clone(), path)
        } else {
            return None;
        };
        Some(Item { title, action })
    }

    fn task(&self, title: String, target: &str, args: String) -> Option<Item> {
        // Do not run another executable just because a shortcut points at it.
        if title.trim().is_empty() || !program(&self.exe) || !self.exe.eq_ignore_ascii_case(target) {
            return None;
        }
        Some(Item { title, action: Action::Task(self.exe.clone(), args) })
    }

    fn read(&self, objects: &IObjectArray, i: u32) -> Option<Item> {
        unsafe {
            if let Ok(link) = objects.GetAt::<IShellLinkW>(i) {
                let store: IPropertyStore = link.cast().ok()?;
                let title = store.GetValue(&PKEY_Title).ok()?.to_string();
                let mut path = vec![0u16; 32768];
                link.GetPath(&mut path, std::ptr::null_mut(), 0).ok()?;
                let mut args = vec![0u16; 32768];
                link.GetArguments(&mut args).ok()?;
                return self.task(title, &text(&path), text(&args));
            }
            let item: IShellItem = objects.GetAt(i).ok()?;
            self.document(take(item.GetDisplayName(SIGDN_FILESYSPATH).ok()?))
        }
    }

    fn append(&mut self, section: Section, items: Vec<Item>) {
        let items: Vec<_> = items.into_iter().filter(|i| i.action.path().is_none_or(|p| self.seen.insert(p.to_lowercase()))).collect();
        if !items.is_empty() {
            self.list.groups.push(Group { section, items });
        }
    }

    fn collect(&mut self, section: Section, objects: &IObjectArray) {
        let count = unsafe { objects.GetCount() }.unwrap_or(0).min(LIMIT);
        let items = (0..count).filter_map(|i| self.read(objects, i)).filter(|item| section == Section::Pinned || item.action.path().is_none_or(|path| available(path, &self.fixed))).collect();
        self.append(section, items);
    }

    fn automatic(&mut self, app: PCWSTR, section: Section) {
        let kind = if section == Section::Frequent { ADLT_FREQUENT } else { ADLT_RECENT };
        let documents = || -> Result<IObjectArray> {
            unsafe {
                let lists: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
                lists.SetAppID(app)?;
                lists.GetList(kind, LIMIT)
            }
        };
        if let Ok(objects) = documents() {
            self.collect(section, &objects);
        }
    }
}

/// Use the app's categories in preference to unrelated file associations. An application
/// with no custom list (e.g. Visual Studio) gets its own system Recent list.
pub fn load(id: String, exe: String, recent: bool) -> List {
    let app = HSTRING::from(&id);
    let name = PCWSTR(app.as_ptr());
    let mut reader = Reader::new(id, exe);
    let history = recent && history_enabled();
    if history {
        reader.fixed = crate::stats::fixed();
    }
    if let Some(objects) = native::pinned(name) {
        reader.collect(Section::Pinned, &objects);
    }
    let mut actions = None;
    let mut has_categories = false;
    for (section, objects) in native::categories(name, history) {
        match section {
            Section::Tasks => actions = objects,
            Section::Recent | Section::Frequent => {
                has_categories = true;
                reader.automatic(name, section);
            }
            Section::Custom(_) => {
                if let Some(objects) = objects {
                    let before = reader.list.groups.len();
                    reader.collect(section, &objects);
                    has_categories |= reader.list.groups.len() != before;
                }
            }
            Section::Pinned => {}
        }
    }
    if history && !has_categories {
        reader.automatic(name, Section::Recent);
    }
    if let Some(objects) = actions {
        reader.collect(Section::Tasks, &objects);
        // Keep short commands (new private window, etc.) within reach even for a long history.
        reader.list.groups.sort_by_key(|g| match g.section {
            Section::Pinned => 0,
            Section::Tasks => 1,
            _ => 2,
        });
    }
    reader.list
}

// Windows 10/11 expose pins and app-defined categories separately from the documented
// IApplicationDocumentLists API. Query only these exact interfaces and never edit a list.
// On unsupported builds their absence leaves the normal Recent API available.
mod native {
    #![allow(non_snake_case)]
    use super::*;
    use std::ffi::c_void;
    use windows::Win32::UI::Shell::Common::IObjectCollection;
    const AUTO: GUID = GUID::from_u128(0xf0ae1542_f497_484b_a175_a20db09144ba);

    #[repr(C)]
    #[derive(Default)]
    struct Category {
        kind: u32,
        value: usize,
        count: u32,
        reserved: [u32; 12],
    }
    #[interface("507101cd-f6ad-46c8-8e20-eeb9e6bac47f")]
    unsafe trait ICategories: IUnknown {
        fn SetMinimum(&self, n: u32) -> HRESULT;
        fn SetApplicationID(&self, app: PCWSTR) -> HRESULT;
        fn GetSlotCount(&self, n: *mut u32) -> HRESULT;
        fn GetCategoryCount(&self, n: *mut u32) -> HRESULT;
        fn GetCategory(&self, index: u32, flags: u32, cat: *mut Category) -> HRESULT;
        fn DeleteCategory(&self, index: u32) -> HRESULT;
        fn EnumerateCategoryDestinations(&self, index: u32, iid: *const GUID, data: *mut *mut c_void) -> HRESULT;
    }
    #[interface("e9c5ef8d-fd41-4f72-ba87-eb03bad5817c")]
    unsafe trait IAutomaticList: IUnknown {
        fn Initialize(&self, app: PCWSTR, path: PCWSTR, extra: PCWSTR) -> HRESULT;
        fn HasList(&self, has: *mut BOOL) -> HRESULT;
        fn GetList(&self, kind: u32, max: u32, flags: u32, iid: *const GUID, data: *mut *mut c_void) -> HRESULT;
    }

    // A successful call returns one owned reference. No COM pointers cross threads.
    fn collection(call: impl FnOnce(*const GUID, *mut *mut c_void) -> HRESULT) -> Option<IObjectCollection> {
        let mut raw = std::ptr::null_mut();
        call(&IObjectCollection::IID, &mut raw).ok().ok()?;
        if raw.is_null() {
            return None;
        }
        Some(unsafe { IObjectCollection::from_raw(raw) })
    }

    pub(super) fn pinned(app: PCWSTR) -> Option<IObjectCollection> {
        unsafe {
            let pins: IAutomaticList = CoCreateInstance(&AUTO, None, CLSCTX_INPROC_SERVER).ok()?;
            pins.Initialize(app, PCWSTR::null(), PCWSTR::null()).ok().ok()?;
            collection(|iid, out| pins.GetList(0, LIMIT, 1, iid, out))
        }
    }

    pub(super) fn categories(app: PCWSTR, history: bool) -> Vec<(Section, Option<IObjectCollection>)> {
        let mut out = Vec::new();
        unsafe {
            let Ok(list) = CoCreateInstance::<_, ICategories>(&DestinationList, None, CLSCTX_INPROC_SERVER) else { return out };
            let mut count = 0;
            if list.SetApplicationID(app).is_err() || list.GetCategoryCount(&mut count).is_err() {
                return out;
            }
            for index in 0..count.min(16) {
                let mut category = Category::default();
                if list.GetCategory(index, 1, &mut category).is_err() {
                    continue;
                }
                // The union is a COM-allocated name only for a custom category.
                let section = match category.kind {
                    0 => {
                        let name = take(PWSTR(category.value as _));
                        if !history {
                            continue;
                        }
                        let mut buf = [0u16; 512];
                        let name = if name.starts_with('@') && SHLoadIndirectString(&HSTRING::from(&name), &mut buf, None).is_ok() { text(&buf) } else { name };
                        Section::Custom(name)
                    }
                    1 if history && category.value as u32 == 1 => Section::Frequent,
                    1 if history && category.value as u32 == 2 => Section::Recent,
                    2 => Section::Tasks,
                    _ => continue,
                };
                let objects = if category.kind == 1 { None } else { collection(|iid, data| list.EnumerateCategoryDestinations(index, iid, data)) };
                out.push((section, objects));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vs() -> Reader {
        Reader::new("VisualStudio.Test".into(), r"C:\Program Files\VS\devenv.exe".into())
    }

    #[test]
    fn only_stale_local_history_is_hidden() {
        let exe = std::env::current_exe().unwrap();
        let current = exe.to_str().unwrap();
        let drive = current.chars().next().unwrap().to_ascii_uppercase();
        assert!(available(current, &[drive]));
        let gone = exe.with_extension("missing.sln");
        assert!(!available(gone.to_str().unwrap(), &[drive]));
        assert!(available(gone.to_str().unwrap(), &[]));
        assert!(available(r"\\server\offline\demo.sln", &[drive]));
    }

    #[test]
    fn projects_use_the_selected_ide_and_full_path() {
        let v = vs();
        assert!(v.list.projects);
        for ext in ["sln", "slnx", "csproj"] {
            let name = format!("示例 1.{ext}");
            let path = format!(r"D:\Work & Projects\{name}");
            let item = v.document(path.clone()).unwrap();
            assert_eq!(item.title, name);
            assert!(matches!(item.action, Action::Document(app, p) if app == v.exe && p == path));
        }
        assert!(v.document("relative.sln".into()).is_none());
    }

    #[test]
    fn a_pinned_copy_wins_but_same_names_in_other_directories_survive() {
        let mut v = vs();
        v.append(Section::Pinned, vec![v.document(r"D:\Work\Atlas.sln".into()).unwrap()]);
        let recent = [r"d:\work\ATLAS.sln", r"D:\Other\Atlas.sln"].map(|p| v.document(p.into()).unwrap());
        v.append(Section::Recent, recent.into());
        assert_eq!(v.list.groups.len(), 2);
        assert_eq!(v.list.groups[1].items.len(), 1);
        assert_eq!(v.list.groups[1].items[0].action.path(), Some(r"D:\Other\Atlas.sln"));
    }

    #[test]
    fn a_task_only_runs_the_owner_and_does_not_display_its_arguments() {
        let v = vs();
        let task = v.task("New window".into(), &v.exe.to_uppercase(), "/new".into()).unwrap();
        assert!(task.action.path().is_none());
        assert!(matches!(task.action,Action::Task(exe, args) if exe == v.exe && args == "/new"));
        assert!(v.task("New window".into(), r"D:\Other\devenv.exe", String::new()).is_none());
        assert!(v.task(String::new(), &v.exe, String::new()).is_none());
    }

    #[test]
    fn explorer_and_packaged_apps_do_not_pass_paths_to_a_frame_host() {
        let folder = Reader::new(EXPLORER.into(), String::new());
        assert!(matches!(folder.document(r"D:\Work".into()).unwrap().action, Action::Folder(_)));
        let pkg = Reader::new("Example!Editor".into(), r"C:\Windows\System32\ApplicationFrameHost.exe".into());
        let doc = pkg.document(r"D:\Work\test.txt".into()).unwrap();
        assert!(matches!(doc.action, Action::Packaged(id, _) if id == pkg.list.id));
    }
}
