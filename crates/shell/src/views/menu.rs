//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::color::rgb;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;
use smooth_platform::jump::{Action, Group, List, Section};

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)), None];
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

const SECTION: f32 = 28.0;
const FILE: f32 = 42.0;

fn rows(v: &[Option<Item>]) -> f32 {
    v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum()
}

fn destinations<'a>(st: &'a State, m: &Menu) -> Option<&'a List> {
    let id = m.jump_id()?;
    st.jump_list.as_ref().filter(|j| j.id == id && !j.groups.is_empty())
}

fn height(list: &List) -> f32 {
    list.groups.iter().map(|group| SECTION + group.items.iter().map(|i| if i.action.path().is_some() { FILE } else { ROW }).sum::<f32>()).sum()
}

fn section_title(group: &Group, projects: bool) -> &str {
    match &group.section {
        Section::Pinned => tr("Pinned"),
        Section::Recent if projects => tr("Recent projects"),
        Section::Recent => tr("Recent"),
        Section::Frequent => tr("Frequent"),
        Section::Tasks => tr("Tasks"),
        Section::Custom(title) if title.trim().is_empty() || title.starts_with('@') => tr("Recent"),
        Section::Custom(title) => title,
    }
}

/// Keep the last components of long paths so equally named solutions can be told apart.
fn parent(path: &str) -> String {
    let parent = std::path::Path::new(path).parent().and_then(|p| p.to_str()).unwrap_or("");
    match parent.char_indices().rev().nth(33) {
        Some((start, _)) => format!("…{}", &parent[start..]),
        None => parent.to_owned(),
    }
}

pub fn jump_list(ui: &mut Ui, m: &Menu) {
    let Some(list) = destinations(ui.st, m) else { return };
    let c = ui.c;
    let mut area = ui.p.area();
    for group in &list.groups {
        let mut heading = area.cut_top(SECTION).inset(11., 0.);
        let count = heading.cut_right(32.).center(28., 18.);
        ui.p.fill(count, 9., c.accent.alpha(0.11));
        ui.center(&group.items.len().to_string(), count, 11.0, 600, c.accent);
        ui.text(section_title(group, list.projects), heading, 12., 600, c.dim);
        for item in &group.items {
            let path = item.action.path();
            let r = area.cut_top(if path.is_some() { FILE } else { ROW }).inset(1., 0.);
            let spot = ui.spot(r, &item.title, 10., Act::Jump(item.action.clone()));
            if let Some(path) = path {
                spot.detail = path.to_owned();
                spot.tip = Some(path.to_owned());
            } else {
                spot.tip = Some(item.title.clone());
            }
            let mut line = r.inset(10., 0.);
            let badge = line.cut_left(26.).center(26., 26.);
            line.cut_left(9.);
            let glyph = match item.action {
                Action::Folder(_) => g::FOLDER,
                Action::Task(..) if group.section == Section::Tasks => g::LINK,
                Action::Task(..) => g::RIGHT,
                _ if list.projects => g::CODE,
                _ => g::FILE,
            };
            let tint = if list.projects {
                if c.dark {
                    rgb(0xc7afff)
                } else {
                    rgb(0x7042a3)
                }
            } else {
                c.accent
            };
            ui.p.fill(badge, 8., tint.alpha(0.105));
            ui.p.icon(glyph, badge, 14., tint);
            if group.section == Section::Pinned {
                ui.p.icon(g::PIN, line.cut_right(20.), 11., c.dim);
            }
            if let Some(path) = path {
                let mut lines = line.center(line.w, 35.);
                ui.text(&item.title, lines.cut_top(19.), 13., 600, c.text);
                ui.text(&parent(path), lines, 11., 400, c.dim);
            } else {
                ui.text(&item.title, line, 13., 400, c.text);
            }
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    let (w, h) = (w.ceil() + 68., rows(&v) + 14.);
    let Some(list) = destinations(st, m) else { return (w, h) };
    let free = ctx.h - crate::layout::STRIP - 24. - h - GAP;
    let visible = height(list).min(SECTION + FILE * 7.).min(free.max(0.));
    (w.max(318.).min(ctx.w - 16.), h + visible + GAP)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    let v = items(ui.st, ui.ctx.monitor, m);
    if let Some(list) = destinations(ui.st, m) {
        let n = a.h - rows(&v) - GAP;
        if n > 0. {
            ui.out.body = Some((a.cut_top(n), height(list)));
        }
        let divider = a.cut_top(GAP);
        ui.p.fill(rect(divider.x + 8., divider.cy() - 0.5, divider.w - 16., 1.), 0., c.line);
    }
    for i in v {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_platform::{jump, util::SystemLook};

    #[test]
    fn only_a_matching_app_menu_can_display_destinations() {
        let look = SystemLook { dark: true, transparency: true, animations: false, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let id = "VisualStudio.Test".to_string();
        let app = Menu::App(id.clone());
        assert!(destinations(&st, &app).is_none());
        let item = jump::Item { title: "Atlas.sln".into(), action: Action::Document("devenv.exe".into(), r"D:\Work\Atlas.sln".into()) };
        let group = Group { section: Section::Recent, items: vec![item] };
        st.jump_list = Some(List { id: id.clone(), projects: true, groups: vec![group] });
        assert_eq!(height(destinations(&st, &app).unwrap()), SECTION + FILE);
        assert!(destinations(&st, &Menu::StartApp(id)).is_some());
        assert!(destinations(&st, &Menu::App("Other".into())).is_none());
        assert!(destinations(&st, &Menu::Bar).is_none());
    }
}
