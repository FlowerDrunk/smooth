//! The Simplified Chinese calendar, shared between Home and the clock.
use crate::state::Act;
use crate::ui::{g, Ctx, Kind, Role, Ui};
use smooth_core::cn_calendar::{self as cn, Kind as Day};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::date::Date;
use smooth_core::i18n::{language_code, long_date, month_year, tr, weekday_short};
use smooth_core::{rect, Rect};

pub const WEEK_H: f32 = 116.0;

pub fn enabled() -> bool {
    language_code() == "zh-cn"
}

pub fn size(ctx: Ctx) -> (f32, f32) {
    (464.0f32.min(ctx.w - 24.0), 640.0f32.min(ctx.h - 94.0))
}

fn rose(c: Palette) -> Color {
    if c.dark {
        rgb(0xffaca1)
    } else {
        rgb(0xb03935)
    }
}
fn sea(c: Palette) -> Color {
    if c.dark {
        rgb(0x79d8cb)
    } else {
        rgb(0x076f69)
    }
}
fn work(c: Palette) -> Color {
    if c.dark {
        rgb(0xffc480)
    } else {
        rgb(0x954a07)
    }
}
fn status(d: Date) -> &'static str {
    match cn::kind(d) {
        Day::Off(_) => "假期",
        Day::Makeup => "调休上班",
        Day::Weekend if cn::published(d.y) => "周末休息",
        Day::Weekday if cn::published(d.y) => "工作日",
        Day::Weekend => "周末",
        Day::Weekday => "",
    }
}
fn name(d: Date) -> String {
    let mut names = vec![];
    if let Some(f) = cn::festival(d) {
        names.push(f);
    }
    if let Some(t) = cn::term(d).filter(|t| *t != "清明") {
        names.push(t);
    }
    names.join(" · ")
}
pub fn description(d: Date) -> String {
    let mut items = vec![long_date(d)];
    if let Some(l) = cn::lunar(d) {
        items.push(l.full());
    }
    let special = name(d);
    if !special.is_empty() {
        items.push(special);
    }
    if let Day::Off(b) = cn::kind(d) {
        items.push(format!("{}假期第 {} 天", b.name, d.days() - b.start.days() + 1));
    } else if cn::published(d.y) {
        items.push(status(d).into());
    }
    items.join("  ·  ")
}

fn nav(ui: &mut Ui, r: &mut Rect, month: bool) {
    let d = ui.st.day;
    let step = |n| Act::Day(if month { d.add_months(n) } else { d.add(i64::from(n) * 7) });
    let mut buttons = r.cut_right(124.0).center(124.0, 32.0);
    ui.p.fill(buttons, 16.0, ui.c.card);
    ui.icon_button(buttons.cut_right(34.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(buttons.cut_left(34.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    ui.button(buttons.inset(0.0, 2.0), None, tr("Today"), Kind::Quiet, Act::Day(ui.st.today()));
}

pub fn week(ui: &mut Ui, mut r: Rect) {
    let mut head = r.cut_top(38.0);
    nav(ui, &mut head, false);
    let title = month_year(ui.st.day);
    let mut open = head.cut_left(ui.p.measure(&title, 15.0, 600) + 32.0);
    ui.spot(open, tr("Whole month"), 10.0, Act::Month).tip = Some(tr("Whole month").into());
    ui.p.icon(g::DOWN, open.cut_right(24.0), 11.0, ui.c.dim);
    ui.text(&title, open, 15.0, 600, ui.c.text);
    grid(ui, r, false);
}

fn grid(ui: &mut Ui, mut a: Rect, month: bool) {
    let (st, c) = (ui.st, ui.c);
    let first = if month { Date::new(st.day.y, st.day.m, 1) } else { st.day };
    let start = first.week_start(st.cfg.general.week_starts_monday);
    let rows = if month { ((first.days() - start.days()) as usize + first.month_len() as usize).div_ceil(7).max(5) } else { 1 };
    let headers = a.cut_top(if month { 27.0 } else { 22.0 });
    for (i, r) in headers.columns(7, 2.0).into_iter().enumerate() {
        let day = start.add(i as i64).weekday();
        ui.center(weekday_short(day), r, 11.5, 500, if day >= 5 { rose(c) } else { c.dim });
    }
    let height = a.h / rows as f32;
    for week in 0..rows {
        for (i, r) in a.cut_top(height).columns(7, 2.0).into_iter().enumerate() {
            let d = start.add((week * 7 + i) as i64);
            tile(ui, r.inset(0.0, 1.5), d, month && d.m != st.day.m);
        }
    }
}

fn tile(ui: &mut Ui, r: Rect, d: Date, outside: bool) {
    let (st, c) = (ui.st, ui.c);
    let selected = d == st.day;
    let kind = cn::kind(d);
    let off = matches!(kind, Day::Off(_) | Day::Weekend);
    let marker = match kind {
        Day::Off(_) => Some(("休", rose(c))),
        Day::Makeup => Some(("班", work(c))),
        _ => None,
    };
    let festival = cn::festival(d);
    let term = cn::term(d);
    let sub = match festival.or(term) {
        Some(s) => s.to_owned(),
        None => cn::lunar(d).map_or_else(String::new, |l| l.short()),
    };
    let ink = |normal: Color| {
        if selected {
            c.on_accent
        } else if outside && marker.is_none() {
            c.faint
        } else {
            normal
        }
    };
    if selected {
        ui.p.fill_gradient(r, 13.0, &[(0., c.accent), (1., c.accent.mix(c.text, 0.12))], false);
    } else {
        if let Some((_, color)) = marker {
            ui.p.fill(r, 11.0, color.alpha(if outside { 0.065 } else { 0.11 }));
        } else if off && !outside {
            ui.p.fill(r, 11.0, rose(c).alpha(0.052));
        }
        if d == st.today() {
            ui.p.stroke(r.inset(0.8, 0.8), 11.0, 1.6, c.accent);
        }
    }
    let compact = r.h < 43.0 || r.w < 47.0;
    let size = if compact { 13.5 } else { 16.0 };
    let number = if off {
        rose(c)
    } else if kind == Day::Makeup {
        work(c)
    } else {
        c.text
    };
    let center = r.cy()
        - if sub.is_empty() {
            0.0
        } else if compact {
            6.5
        } else {
            8.5
        };
    let dx = if marker.is_some() && d.d >= 10 { -2.0 } else { 0.0 };
    ui.center(&d.d.to_string(), rect(r.x + dx, center - 10.0, r.w, 20.0), size, 600, ink(number));
    if let Some((mark, color)) = marker {
        let tag = rect(r.right() - 17.0, r.y + 3.0, 14.0, 14.0);
        ui.p.fill(tag, 5.0, ink(color).alpha(if selected { 0.22 } else { 0.12 }));
        ui.center(mark, tag, 9.5, 600, ink(color));
    }
    if !sub.is_empty() {
        let label = if festival.is_some() {
            rose(c)
        } else if term.is_some() {
            sea(c)
        } else {
            c.dim
        };
        let y = center + if compact { 7.0 } else { 10.0 };
        ui.center(&sub, rect(r.x, y, r.w, 15.0), if compact { 10.0 } else { 11.0 }, if festival.or(term).is_some() { 600 } else { 400 }, ink(label));
    }
    let dots = st.event_dots(d);
    for k in 0..dots {
        ui.p.circle(r.cx() + (k as f32 - (dots as f32 - 1.) * 0.5) * 5.0, r.bottom() - 3.5, 1.55, ink(c.accent));
    }
    let label = description(d);
    let spot = ui.spot(r, &label, 11.0, Act::Day(d));
    spot.role = Role::Radio(selected);
    spot.tip = Some(label);
}

pub fn summary(ui: &mut Ui, mut area: Rect) {
    let d = ui.st.day;
    let c = ui.c;
    let current = if let Day::Off(b) = cn::kind(d) { Some(b) } else { None };
    let Some(b) = current.or_else(|| cn::next_break(d)) else {
        let text = if cn::published(d.y) { tr("Nothing planned") } else { "放假和补班以当年公告为准" };
        ui.text(text, area.inset(6.0, 0.0), 12.5, 400, c.dim);
        return;
    };
    let end = b.end();
    let range = if b.days == 1 {
        format!("{}月{}日", b.start.m, b.start.d)
    } else if end.m == b.start.m {
        format!("{}月{}日 – {}日", end.m, b.start.d, end.d)
    } else {
        format!("{}月{}日 – {}月{}日", b.start.m, b.start.d, end.m, end.d)
    };
    let title = format!("{}假期", b.name);
    let time = if current.is_some() {
        format!("第 {} 天", d.days() - b.start.days() + 1)
    } else if d == ui.st.today() {
        format!("还有 {} 天", b.start.days() - d.days())
    } else {
        "查看假期".to_owned()
    };
    ui.p.fill(area, 12.0, c.accent.alpha(0.095));
    ui.spot(area, &format!("{title} {range} {time}"), 12.0, Act::Day(b.start));
    area = area.inset(10.0, 0.0);
    ui.p.icon(g::CALENDAR, area.cut_left(22.0), 15.0, c.accent);
    area.cut_left(5.0);
    ui.p.icon(g::RIGHT, area.cut_right(18.0), 10.0, c.dim);
    ui.right(&time, area.cut_right(78.0), 12.5, 600, c.accent);
    ui.text(&title, area.cut_left(ui.p.measure(&title, 13., 600) + 10.0), 13.0, 600, c.text);
    ui.text(&format!("{range}  ·  {} 天", b.days), area, 12.0, 400, c.dim);
}

fn details(ui: &mut Ui, mut area: Rect) {
    let (d, c) = (ui.st.day, ui.c);
    let special = name(d);
    let day = format!("{}月{}日  {}   {}", d.m, d.d, weekday_short(d.weekday()), special);
    let kind = cn::kind(d);
    let label = if let Day::Off(b) = kind { format!("{}假期", b.name) } else { status(d).to_owned() };
    let color = match kind {
        Day::Makeup => work(c),
        Day::Weekend | Day::Off(_) => rose(c),
        Day::Weekday => c.accent,
    };
    if cn::published(d.y) {
        let w = ui.p.measure(&label, 12., 600) + 22.0;
        let tag = area.cut_right(w).center(w, 26.0);
        ui.p.fill(tag, 13.0, color.alpha(0.12));
        ui.center(&label, tag, 12.0, 600, color);
    }
    let mut lines = area.center(area.w, 44.0);
    ui.text(&day, lines.cut_top(24.0), 16., 600, c.text);
    let lunar = cn::lunar(d).map_or_else(String::new, |l| format!("农历{}   ·   ", l.full()));
    let diff = d.days() - ui.st.today().days();
    let relative = match diff {
        0 => tr("Today").into(),
        n if n > 0 => format!("{n} 天后"),
        n => format!("{} 天前", -n),
    };
    ui.text(&format!("{lunar}{relative}"), lines, 12.5, 400, c.dim);
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let d = st.day;
    let mut area = ui.p.area().inset(18.0, 17.0);
    let mut head = area.cut_top(52.0);
    ui.icon_button(head.cut_right(34.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(6.0);
    nav(ui, &mut head, true);
    ui.text(&month_year(d), head.cut_top(30.0), 22., 600, c.text);
    let stats = match cn::days_off(d) {
        Some(n) => format!("工作 {} 天    ·    休息 {n} 天", d.month_len() as usize - n),
        None => "仅标注节日与周末".into(),
    };
    ui.text(&stats, head, 12.0, 400, c.dim);
    area.cut_top(10.0);
    let add = area.cut_bottom(40.0);
    area.cut_bottom(9.0);
    let count = st.agenda(d).len();
    let rows = if count > 1 && area.h >= 465.0 { 2 } else { 1 };
    let agenda = area.cut_bottom(rows as f32 * 40.0);
    let info = area.cut_bottom(65.0);
    let grid_area = area;
    ui.p.fill(grid_area, 18.0, if c.dark { rgb(0x353942).alpha(0.65) } else { Color::WHITE.alpha(0.65) });
    ui.p.stroke(grid_area.inset(0.5, 0.5), 18.0, 1.0, c.rim);
    grid(ui, grid_area.inset(7.0, 7.0), true);
    details(ui, info.inset(4.0, 0.0));
    if count == 0 {
        summary(ui, agenda);
    } else {
        ui.out.body = Some((agenda, count as f32 * 40.0));
    }
    super::home::add_event(ui, add);
}
