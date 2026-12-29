//! Mainland Chinese calendar. Observances and announced days off are independent.
//! No network access or regional assumptions outside the Simplified Chinese view.
mod dates;

use crate::date::Date;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Break {
    pub start: Date,
    pub days: u8,
    pub name: &'static str,
}
impl Break {
    pub fn end(self) -> Date {
        self.start.add(self.days as i64 - 1)
    }
}

const fn holiday(y: i32, m: u8, d: u8, days: u8, name: &'static str) -> Break {
    Break { start: Date { y, m, d }, days, name }
}

// State Council General Office notices 国办发明电〔2023〕7号, 〔2024〕12号,
// 〔2025〕7号 and 〔2026〕10号. Include the weekends explicitly joined to each break.
const BREAKS: &[Break] = &[
    holiday(2023, 12, 30, 3, "元旦"),
    holiday(2024, 2, 10, 8, "春节"),
    holiday(2024, 4, 4, 3, "清明"),
    holiday(2024, 5, 1, 5, "劳动节"),
    holiday(2024, 6, 8, 3, "端午"),
    holiday(2024, 9, 15, 3, "中秋"),
    holiday(2024, 10, 1, 7, "国庆"),
    holiday(2025, 1, 1, 1, "元旦"),
    holiday(2025, 1, 28, 8, "春节"),
    holiday(2025, 4, 4, 3, "清明"),
    holiday(2025, 5, 1, 5, "劳动节"),
    holiday(2025, 5, 31, 3, "端午"),
    holiday(2025, 10, 1, 8, "国庆中秋"),
    holiday(2026, 1, 1, 3, "元旦"),
    holiday(2026, 2, 15, 9, "春节"),
    holiday(2026, 4, 4, 3, "清明"),
    holiday(2026, 5, 1, 5, "劳动节"),
    holiday(2026, 6, 19, 3, "端午"),
    holiday(2026, 9, 25, 3, "中秋"),
    holiday(2026, 10, 1, 7, "国庆"),
    holiday(2027, 1, 1, 3, "元旦"),
    holiday(2027, 2, 5, 9, "春节"),
    holiday(2027, 4, 3, 3, "清明"),
    holiday(2027, 5, 1, 5, "劳动节"),
    holiday(2027, 6, 9, 1, "端午"),
    holiday(2027, 9, 15, 1, "中秋"),
    holiday(2027, 10, 1, 7, "国庆"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Off(Break),
    Makeup,
    Weekend,
    Weekday,
}

pub fn kind(d: Date) -> Kind {
    let makeup: &[u16] = match d.y {
        2024 => &[204, 218, 407, 428, 511, 914, 929, 1012],
        2025 => &[126, 208, 427, 928, 1011],
        2026 => &[104, 214, 228, 509, 920, 1010],
        2027 => &[131, 214, 508, 926, 1009],
        _ => &[],
    };
    if makeup.contains(&(u16::from(d.m) * 100 + u16::from(d.d))) {
        return Kind::Makeup;
    }
    if let Some(b) = BREAKS.iter().rev().find(|b| b.start <= d).filter(|b| d <= b.end()) {
        return Kind::Off(*b);
    }
    if d.weekday() >= 5 {
        Kind::Weekend
    } else {
        Kind::Weekday
    }
}

pub fn published(year: i32) -> bool {
    (2024..=2027).contains(&year)
}
pub fn next_break(d: Date) -> Option<Break> {
    BREAKS.iter().find(|b| b.start > d && b.start.days() - d.days() <= 120).copied()
}
pub fn days_off(d: Date) -> Option<usize> {
    published(d.y).then(|| (1..=d.month_len()).filter(|&day| matches!(kind(Date { d: day, ..d }), Kind::Weekend | Kind::Off(_))).count())
}

const MONTHS: [&str; 12] = ["正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "冬月", "腊月"];
#[rustfmt::skip]
const DAYS: [&str; 30] = [
    "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十",
    "十一", "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十",
    "廿一", "廿二", "廿三", "廿四", "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
];
#[rustfmt::skip]
const TERMS: [&str; 24] = [
    "小寒", "大寒", "立春", "雨水", "惊蛰", "春分", "清明", "谷雨", "立夏", "小满", "芒种", "夏至",
    "小暑", "大暑", "立秋", "处暑", "白露", "秋分", "寒露", "霜降", "立冬", "小雪", "大雪", "冬至",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lunar {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub leap: bool,
    eve: bool,
}
impl Lunar {
    fn month_name(self) -> String {
        format!("{}{}", if self.leap { "闰" } else { "" }, MONTHS[self.month as usize - 1])
    }
    pub fn short(self) -> String {
        if self.day == 1 {
            self.month_name()
        } else {
            DAYS[self.day as usize - 1].into()
        }
    }
    pub fn full(self) -> String {
        let year = (self.year - 4) as usize;
        let stem = "甲乙丙丁戊己庚辛壬癸".chars().nth(year % 10).unwrap();
        let branch = "子丑寅卯辰巳午未申酉戌亥".chars().nth(year % 12).unwrap();
        let animal = "鼠牛虎兔龙蛇马羊猴鸡狗猪".chars().nth(year % 12).unwrap();
        format!("{stem}{branch}{animal}年  {}{}", self.month_name(), DAYS[self.day as usize - 1])
    }
}

pub fn lunar(d: Date) -> Option<Lunar> {
    if !(2020..=2040).contains(&d.y) {
        return None;
    }
    let start = |year: i32| Date::new(year, 1, 1).days() + dates::YEARS[(year - 2019) as usize].0 as i64 - 1;
    let year = d.y - i32::from(d.days() < start(d.y));
    let mut day = d.days() - start(year);
    let (_, leap, lengths) = dates::YEARS[(year - 2019) as usize];
    for (i, &len) in lengths.iter().enumerate() {
        if day < len as i64 {
            let month = i as u8 + 1 - u8::from(leap != 0 && i >= leap as usize);
            let eve = i + 1 == lengths.len() && day + 1 == len as i64;
            return Some(Lunar { year, month, day: day as u8 + 1, leap: leap != 0 && i == leap as usize, eve });
        }
        day -= len as i64;
    }
    None
}

pub fn term(d: Date) -> Option<&'static str> {
    let dates = dates::TERMS.get(d.y.checked_sub(2020)? as usize)?;
    let i = (d.m.checked_sub(1)? as usize) * 2;
    (i..i + 2).find(|&k| dates.get(k) == Some(&d.d)).map(|k| TERMS[k])
}

/// The festival wins over a solar term in the small cell. Both remain in the detail line.
pub fn festival(d: Date) -> Option<&'static str> {
    if let Some(l) = lunar(d).filter(|l| !l.leap) {
        match (l.month, l.day) {
            _ if l.eve => return Some("除夕"),
            (1, 1) => return Some("春节"),
            (1, 15) => return Some("元宵节"),
            (2, 2) => return Some("龙抬头"),
            (5, 5) => return Some("端午节"),
            (7, 7) => return Some("七夕"),
            (7, 15) => return Some("中元节"),
            (8, 15) => return Some("中秋节"),
            (9, 9) => return Some("重阳节"),
            (12, 8) => return Some("腊八节"),
            _ => {}
        }
    }
    Some(match (d.m, d.d) {
        (1, 1) => "元旦",
        (2, 14) => "情人节",
        (3, 8) => "妇女节",
        (3, 12) => "植树节",
        (5, 1) => "劳动节",
        (5, 4) => "青年节",
        (5, 8..=14) if d.weekday() == 6 => "母亲节",
        (6, 1) => "儿童节",
        (6, 15..=21) if d.weekday() == 6 => "父亲节",
        (7, 1) => "建党节",
        (8, 1) => "建军节",
        (9, 10) => "教师节",
        (10, 1) => "国庆节",
        (12, 24) => "平安夜",
        (12, 25) => "圣诞节",
        _ if term(d) == Some("清明") => "清明节",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn breaks_include_weekends_but_not_makeup_workdays() {
        for (year, off, work) in [(2024, 30, 8), (2025, 28, 5), (2026, 33, 6), (2027, 29, 5)] {
            let jan = Date::new(year, 1, 1);
            let dates = (0..366).map(|n| jan.add(n)).take_while(|d| d.y == year);
            assert_eq!(dates.clone().filter(|&d| matches!(kind(d), Kind::Off(_))).count(), off, "{year}");
            assert_eq!(dates.filter(|&d| kind(d) == Kind::Makeup).count(), work);
        }
        assert_eq!(kind(Date::new(2027, 1, 31)), Kind::Makeup);
        assert_eq!(kind(Date::new(2027, 2, 14)), Kind::Makeup);
        assert_eq!(days_off(Date::new(2027, 2, 6)), Some(13));
        assert_eq!(days_off(Date::new(2028, 2, 6)), None);
        assert_eq!(next_break(Date::new(2026, 12, 29)).unwrap().start, Date::new(2027, 1, 1));
    }
    #[test]
    fn lunar_year_and_leap_month_boundaries() {
        assert_eq!(festival(Date::new(2027, 2, 5)), Some("除夕"));
        assert_eq!(festival(Date::new(2027, 2, 6)), Some("春节"));
        assert_eq!(lunar(Date::new(2025, 7, 25)).unwrap().short(), "闰六月");
        assert_eq!(festival(Date::new(2026, 9, 25)), Some("中秋节"));
        assert_eq!(term(Date::new(2026, 12, 22)), Some("冬至"));
        assert_eq!(festival(Date::new(2027, 4, 5)), Some("清明节"));
        assert!(lunar(Date::new(2041, 1, 1)).is_none());
        for y in 2020..=2040 {
            let days = (0..366).map(|n| Date::new(y, 1, 1).add(n)).take_while(|d| d.y == y);
            assert_eq!(days.clone().filter(|&d| term(d).is_some()).count(), 24);
            assert_eq!(days.clone().filter(|&d| festival(d) == Some("春节")).count(), 1);
            assert!(days.into_iter().all(|d| lunar(d).is_some()));
        }
    }
}
