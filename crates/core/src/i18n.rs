//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Locale {
    #[default]
    En = 0,
    Pl = 1,
    Zh = 2,
}

static LOCALE: AtomicU8 = AtomicU8::new(Locale::En as u8);

#[cfg(test)]
pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn set_locale(l: Locale) {
    LOCALE.store(l as u8, Ordering::Relaxed);
}
pub fn locale() -> Locale {
    match LOCALE.load(Ordering::Relaxed) {
        1 => Locale::Pl,
        2 => Locale::Zh,
        _ => Locale::En,
    }
}
pub fn polish() -> bool {
    locale() == Locale::Pl
}
pub fn chinese() -> bool {
    locale() == Locale::Zh
}

fn table_pl() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| include_str!("pl.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}
fn table_zh() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| include_str!("zh.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}

pub fn tr(en: &'static str) -> &'static str {
    match locale() {
        Locale::En => en,
        Locale::Pl => table_pl().get(en).copied().unwrap_or(en),
        Locale::Zh => table_zh().get(en).copied().unwrap_or(en),
    }
}
pub fn known(en: &str) -> bool {
    table_pl().contains_key(en) && table_zh().contains_key(en)
}

/// `n` of something, with Polish plural forms and a Chinese counter.
pub fn plural(n: u64, one: &str, many: &str, pl: [&str; 3], zh: &str) -> String {
    match locale() {
        Locale::Zh => format!("{n}{zh}"),
        Locale::Pl => {
            let word = match (n, n % 10, n % 100) {
                (1, ..) => pl[0],
                (_, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
                _ => pl[2],
            };
            format!("{n} {word}")
        }
        Locale::En => format!("{n} {}", if n == 1 { one } else { many }),
    }
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const MONTHS_ZH: [&str; 12] = ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const DAYS_ZH: [&str; 7] = ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];
const SHORT_ZH: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];

pub fn weekday(w: usize) -> &'static str {
    match locale() {
        Locale::En => DAYS[w % 7],
        Locale::Pl => DAYS_PL[w % 7],
        Locale::Zh => DAYS_ZH[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match locale() {
        Locale::En => &DAYS[w % 7][..3],
        Locale::Pl => SHORT_PL[w % 7],
        Locale::Zh => SHORT_ZH[w % 7],
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match locale() {
        Locale::En => MONTHS[i],
        Locale::Pl => MONTHS_PL_NOM[i],
        Locale::Zh => MONTHS_ZH[i],
    }
}
/// Polish names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `czwartek, 24 grudnia` / `12月24日 星期四`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    match locale() {
        Locale::En => format!("{}, {} {}", weekday(d.weekday()), MONTHS[i], d.d),
        Locale::Pl => format!("{}, {} {}", weekday(d.weekday()), d.d, MONTHS_PL[i]),
        Locale::Zh => format!("{}月{}日 {}", d.m, d.d, weekday(d.weekday())),
    }
}
/// `Thu 24` / `czw. 24` / `12月24日 周四`.
pub fn short_date(d: crate::date::Date) -> String {
    match locale() {
        Locale::Zh => format!("{}月{}日 {}", d.m, d.d, weekday_short(d.weekday())),
        Locale::En | Locale::Pl => format!("{} {}", weekday_short(d.weekday()), d.d),
    }
}
/// `December 2026` / `Grudzień 2026` / `2026年12月`.
pub fn month_year(d: crate::date::Date) -> String {
    match locale() {
        Locale::Zh => format!("{}年{}月", d.y, d.m),
        Locale::En | Locale::Pl => format!("{} {}", month(d.m), d.y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let p = ["plik", "pliki", "plików"];
        let f = |n| plural(n, "file", "files", p, "个文件");
        set_locale(Locale::En);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        set_locale(Locale::Pl);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");
        set_locale(Locale::Zh);
        assert_eq!((f(1), f(5)), ("1个文件".into(), "5个文件".into()));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "12月24日 星期四");
        assert_eq!(short_date(crate::date::Date::new(2026, 12, 24)), "12月24日 周四");
        assert_eq!(month_year(crate::date::Date::new(2026, 12, 24)), "2026年12月");
        set_locale(Locale::En);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
    }
}
