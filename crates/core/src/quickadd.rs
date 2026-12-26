//! "Dentist tomorrow 3pm" / "Dentysta jutro 15:30" / "明天下午3点看牙" → a title, a day and maybe a time.
use crate::date::Date;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub day: Date,
    /// Minutes after midnight. `None` means a thing to do, not an appointment.
    pub minutes: Option<i64>,
}

const DAYS: [&[&str]; 7] = [
    &["monday", "mon", "poniedziałek", "poniedzialek", "pon"],
    &["tuesday", "tue", "wtorek", "wt"],
    &["wednesday", "wed", "środa", "środę", "sroda", "srode", "śr"],
    &["thursday", "thu", "czwartek", "czw"],
    &["friday", "fri", "piątek", "piatek", "pt"],
    &["saturday", "sat", "sobota", "sobotę", "sobote", "sob"],
    &["sunday", "sun", "niedziela", "niedzielę", "niedziele", "nd"],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Period {
    Dawn,
    Am,
    Noon,
    Pm,
}

fn apply_period(h: i64, p: Option<Period>) -> Option<i64> {
    match p {
        None => (0..24).contains(&h).then_some(h),
        Some(Period::Dawn) => match h {
            12 => Some(0),
            0..=11 => Some(h),
            _ => None,
        },
        Some(Period::Am) => match h {
            12 => Some(0),
            0..=11 => Some(h),
            _ => None,
        },
        Some(Period::Noon) => match h {
            11..=13 => Some(h),
            1..=2 => Some(h + 12),
            _ => None,
        },
        Some(Period::Pm) => match h {
            1..=11 => Some(h + 12),
            12..=23 => Some(h),
            _ => None,
        },
    }
}

fn time(tok: &str) -> Option<i64> {
    let t = tok.replace('：', ":").to_lowercase();
    let (body, pm) = if let Some(b) = t.strip_suffix("pm") {
        (b.to_string(), Some(true))
    } else if let Some(b) = t.strip_suffix("am") {
        (b.to_string(), Some(false))
    } else {
        (t, None)
    };
    let (h, m) = match body.split_once([':', '.']) {
        Some((h, m)) if m.len() == 2 => (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?),
        Some(_) => return None,
        None if pm.is_some() => (body.parse().ok()?, 0),
        None => return None,
    };
    let h = match pm {
        Some(p) if (1..=12).contains(&h) => h % 12 + if p { 12 } else { 0 },
        Some(_) => return None,
        None => h,
    };
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

fn zh_digit(c: char) -> Option<i64> {
    match c {
        '零' | '〇' => Some(0),
        '一' => Some(1),
        '二' | '两' | '兩' => Some(2),
        '三' => Some(3),
        '四' => Some(4),
        '五' => Some(5),
        '六' => Some(6),
        '七' => Some(7),
        '八' => Some(8),
        '九' => Some(9),
        _ => None,
    }
}

/// Parses an Arabic or Chinese number (0..=99) at the start of `s`, returning `(value, byte_len)`.
fn take_zh_num(s: &str) -> Option<(i64, usize)> {
    let mut end = 0;
    for (idx, c) in s.char_indices() {
        if c.is_ascii_digit() {
            end = idx + c.len_utf8();
        } else {
            break;
        }
    }
    if end > 0 {
        let v = s[..end].parse::<i64>().ok()?;
        return Some((v, end));
    }
    let mut it = s.char_indices().peekable();
    let (_, first) = *it.peek()?;
    if first == '十' {
        let (_, c) = it.next()?;
        let mut len = c.len_utf8();
        let mut v = 10;
        if let Some(&(_, d)) = it.peek() {
            if let Some(u) = zh_digit(d) {
                v += u;
                len += d.len_utf8();
            }
        }
        return Some((v, len));
    }
    let d1 = zh_digit(first)?;
    let (_, c1) = it.next()?;
    let mut len = c1.len_utf8();
    if let Some(&(_, '十')) = it.peek() {
        len += '十'.len_utf8();
        it.next();
        let mut v = d1 * 10;
        if let Some(&(_, d2)) = it.peek() {
            if let Some(u) = zh_digit(d2) {
                v += u;
                len += d2.len_utf8();
            }
        }
        return Some((v, len));
    }
    Some((d1, len))
}

fn take_zh_weekday(s: &str) -> Option<(usize, usize)> {
    let prefix = ["星期", "礼拜", "周"].iter().find(|p| s.starts_with(**p))?;
    let rest = &s[prefix.len()..];
    let c = rest.chars().next()?;
    let wd = match c {
        '一' | '1' => 0,
        '二' | '2' => 1,
        '三' | '3' => 2,
        '四' | '4' => 3,
        '五' | '5' => 4,
        '六' | '6' => 5,
        '日' | '天' | '7' => 6,
        _ => return None,
    };
    Some((wd, prefix.len() + c.len_utf8()))
}

fn take_zh_date(s: &str, today: Date) -> Option<(Date, Option<Period>, usize)> {
    for (kw, offset, period) in [
        ("大后天", 3, None),
        ("今天", 0, None),
        ("今日", 0, None),
        ("今晚", 0, Some(Period::Pm)),
        ("今早", 0, Some(Period::Am)),
        ("明天", 1, None),
        ("明日", 1, None),
        ("明早", 1, Some(Period::Am)),
        ("明晚", 1, Some(Period::Pm)),
        ("后天", 2, None),
        ("后日", 2, None),
    ] {
        if s.starts_with(kw) {
            return Some((today.add(offset), period, kw.len()));
        }
    }
    if let Some(rest) = s.strip_prefix('下') {
        if let Some((wd, len)) = take_zh_weekday(rest) {
            return Some((today.week_start(true).add(7 + wd as i64), None, '下'.len_utf8() + len));
        }
    }
    for prefix in ["本", "这"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            if let Some((wd, len)) = take_zh_weekday(rest) {
                return Some((today.week_start(true).add(wd as i64), None, prefix.len() + len));
            }
        }
    }
    if let Some((wd, len)) = take_zh_weekday(s) {
        let ahead = (wd as i64 - today.weekday() as i64).rem_euclid(7);
        return Some((today.add(if ahead == 0 { 7 } else { ahead }), None, len));
    }
    // `12月30日` / `1月5号`
    if let Some((m, m_len)) = take_zh_num(s) {
        if (1..=12).contains(&m) {
            let after_m = &s[m_len..];
            if let Some(rest) = after_m.strip_prefix('月') {
                if let Some((d, d_len)) = take_zh_num(rest) {
                    let after_d = &rest[d_len..];
                    let suffix_len = if after_d.starts_with('日') {
                        '日'.len_utf8()
                    } else if after_d.starts_with('号') {
                        '号'.len_utf8()
                    } else {
                        0
                    };
                    if suffix_len > 0 && (1..=31).contains(&d) {
                        let mut cand = Date::new(today.y, m as u8, d as u8);
                        if d as u8 <= cand.month_len() {
                            if cand < today {
                                cand = Date::new(today.y + 1, m as u8, d as u8);
                            }
                            if d as u8 <= cand.month_len() {
                                return Some((cand, None, m_len + '月'.len_utf8() + d_len + suffix_len));
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn take_zh_period(s: &str) -> Option<(Period, usize)> {
    for (kw, p) in [
        ("凌晨", Period::Dawn),
        ("早上", Period::Am),
        ("早晨", Period::Am),
        ("上午", Period::Am),
        ("中午", Period::Noon),
        ("下午", Period::Pm),
        ("午后", Period::Pm),
        ("傍晚", Period::Pm),
        ("晚上", Period::Pm),
        ("晚间", Period::Pm),
    ] {
        if s.starts_with(kw) {
            return Some((p, kw.len()));
        }
    }
    None
}

fn take_zh_time(s: &str, default_period: Option<Period>) -> Option<(i64, usize)> {
    let mut pos = 0;
    let period = if let Some((p, plen)) = take_zh_period(s) {
        pos += plen;
        while s[pos..].starts_with(' ') {
            pos += 1;
        }
        Some(p)
    } else {
        default_period
    };
    let rest = &s[pos..];
    // `14:30` / `下午3:30` / `14：30`
    let mut h_end = 0;
    for (idx, c) in rest.char_indices() {
        if c.is_ascii_digit() {
            h_end = idx + c.len_utf8();
        } else {
            break;
        }
    }
    if h_end > 0 {
        let after_h = &rest[h_end..];
        let sep_len = if after_h.starts_with(':') {
            1
        } else if after_h.starts_with('：') {
            '：'.len_utf8()
        } else {
            0
        };
        if sep_len > 0 {
            let m_part = &after_h[sep_len..];
            if m_part.len() >= 2 && m_part.as_bytes()[0].is_ascii_digit() && m_part.as_bytes()[1].is_ascii_digit() && !m_part.as_bytes().get(2).is_some_and(u8::is_ascii_digit) {
                let h = rest[..h_end].parse::<i64>().ok()?;
                let m = m_part[..2].parse::<i64>().ok()?;
                let h = apply_period(h, period)?;
                if (0..60).contains(&m) {
                    return Some((h * 60 + m, pos + h_end + sep_len + 2));
                }
            }
        }
    }
    // `3点` / `3点半` / `3点15分` / `3点15` / `三点一刻` / `八点整` / `15时30分`
    let (raw_h, h_len) = take_zh_num(rest)?;
    let after_h = &rest[h_len..];
    let unit_len = if after_h.starts_with('点') {
        '点'.len_utf8()
    } else if after_h.starts_with('时') && !after_h.starts_with("时间") {
        '时'.len_utf8()
    } else {
        return None;
    };
    let h = apply_period(raw_h, period)?;
    let after_u = &after_h[unit_len..];
    let (m, extra) = if after_u.starts_with('半') {
        (30, '半'.len_utf8())
    } else if after_u.starts_with("一刻") {
        (15, "一刻".len())
    } else if after_u.starts_with("三刻") {
        (45, "三刻".len())
    } else if after_u.starts_with('整') {
        (0, '整'.len_utf8())
    } else if let Some((m, m_len)) = take_zh_num(after_u) {
        if (0..60).contains(&m) {
            let after_m = &after_u[m_len..];
            if after_m.starts_with("分钟") {
                (m, m_len + "分钟".len())
            } else if after_m.starts_with('分') {
                (m, m_len + '分'.len_utf8())
            } else if after_u[..m_len].bytes().all(|b| b.is_ascii_digit()) {
                (m, m_len)
            } else {
                (0, 0)
            }
        } else {
            (0, 0)
        }
    } else {
        (0, 0)
    };
    Some((h * 60 + m, pos + h_len + unit_len + extra))
}

fn has_cjk(s: &str) -> bool {
    s.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

fn extract_zh(text: &str, today: Date) -> (String, Option<Date>, Option<i64>) {
    let mut day: Option<Date> = None;
    let mut period_hint: Option<Period> = None;
    let mut minutes: Option<i64> = None;
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        if day.is_none() {
            if let Some((d, p, len)) = take_zh_date(rest, today) {
                day = Some(d);
                if p.is_some() {
                    period_hint = p;
                }
                if !out.ends_with(' ') && !out.is_empty() {
                    out.push(' ');
                }
                i += len;
                continue;
            }
        }
        if minutes.is_none() {
            if let Some((m, len)) = take_zh_time(rest, period_hint) {
                minutes = Some(m);
                period_hint = None;
                if !out.ends_with(' ') && !out.is_empty() {
                    out.push(' ');
                }
                i += len;
                continue;
            }
        }
        let c = rest.chars().next().unwrap();
        out.push(c);
        i += c.len_utf8();
    }
    (out, day, minutes)
}

pub fn parse(text: &str, today: Date) -> Option<Entry> {
    let (cleaned, zh_day, zh_min) = if has_cjk(text) { extract_zh(text, today) } else { (text.to_string(), None, None) };
    let mut day = zh_day.unwrap_or(today);
    let mut day_set = zh_day.is_some();
    let mut minutes = zh_min;
    let mut words: Vec<&str> = Vec::new();
    let toks: Vec<&str> = cleaned.split_whitespace().collect();
    let mut i = 0;
    while i < toks.len() {
        let raw = toks[i];
        let low = raw.trim_matches([',', ';', '，', '；']).to_lowercase();
        i += 1;
        if minutes.is_none() {
            // "3 pm"
            if let Some(next) = toks.get(i).map(|t| t.to_lowercase()).filter(|t| t == "pm" || t == "am") {
                if let Some(m) = time(&format!("{low}{next}")) {
                    minutes = Some(m);
                    i += 1;
                    drop_joiner(&mut words);
                    continue;
                }
            }
            if let Some(m) = time(&low) {
                minutes = Some(m);
                drop_joiner(&mut words);
                continue;
            }
        }
        if !day_set {
            let hit = match low.as_str() {
                "today" | "dzisiaj" | "dziś" | "dzis" => Some(today),
                "tomorrow" | "jutro" => Some(today.add(1)),
                "pojutrze" => Some(today.add(2)),
                _ => DAYS.iter().position(|n| n.contains(&low.as_str())).map(|wd| {
                    let ahead = (wd as i64 - today.weekday() as i64).rem_euclid(7);
                    today.add(if ahead == 0 { 7 } else { ahead })
                }),
            };
            if let Some(d) = hit {
                day = d;
                day_set = true;
                drop_joiner(&mut words);
                continue;
            }
        }
        words.push(raw);
    }
    let title = words.join(" ").trim_matches([',', ' ', '，', '、', '：']).to_string();
    (!title.is_empty()).then_some(Entry { title, day, minutes })
}

fn drop_joiner(words: &mut Vec<&str>) {
    if words.last().is_some_and(|w| ["at", "on", "o", "w", "we", "na", "@", "在"].contains(&w.to_lowercase().as_str())) {
        words.pop();
    }
}

/// Extracts the duration part from a Start search timer command, e.g. `timer 10`, `计时 10分钟`, `倒计时5分钟`.
pub fn timer_query(text: &str) -> Option<&str> {
    let q = text.trim();
    if let Some((head, rest)) = q.split_once(char::is_whitespace) {
        let low = head.to_lowercase();
        if ["timer", "minutnik", "计时", "计时器", "倒计时", "定时", "定时器"].contains(&low.as_str()) {
            let r = rest.trim();
            return (!r.is_empty()).then_some(r);
        }
    }
    for prefix in ["倒计时", "计时器", "定时器", "计时", "定时"] {
        if let Some(rest) = q.strip_prefix(prefix) {
            let r = rest.trim();
            if !r.is_empty() {
                return Some(r);
            }
        }
    }
    None
}

fn zh_duration(text: &str) -> Option<i64> {
    let s: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if s.is_empty() {
        return None;
    }
    let mut i = 0;
    let mut total = 0i64;
    while i < s.len() {
        let rest = &s[i..];
        if let Some(after) = rest.strip_prefix("半个小时").or_else(|| rest.strip_prefix("半小时")) {
            total = total.checked_add(1800)?;
            i = s.len() - after.len();
            continue;
        }
        if let Some(after) = rest.strip_prefix("一刻钟") {
            total = total.checked_add(900)?;
            i = s.len() - after.len();
            continue;
        }
        // Decimal Arabic number (e.g. `1.5小时`) or integer/Chinese numeral.
        let (val, num_len) = {
            let mut end = 0;
            let mut dots = 0;
            for (idx, c) in rest.char_indices() {
                if c.is_ascii_digit() {
                    end = idx + c.len_utf8();
                } else if c == '.' && end > 0 && dots == 0 {
                    dots += 1;
                    end = idx + 1;
                } else {
                    break;
                }
            }
            if end > 0 && !rest[..end].ends_with('.') {
                (rest[..end].parse::<f64>().ok()?, end)
            } else {
                let (n, l) = take_zh_num(rest)?;
                (n as f64, l)
            }
        };
        let after_n = &rest[num_len..];
        // `1个半小时` / `一个半小时`
        if let Some(after) = after_n.strip_prefix("个半小时") {
            let secs = ((val + 0.5) * 3600.0).round();
            if !(0.0..=DAY_MAX as f64).contains(&secs) {
                return None;
            }
            total = total.checked_add(secs as i64)?;
            i = s.len() - after.len();
            continue;
        }
        let (unit_secs, after_u) =
            if let Some(a) = after_n.strip_prefix("个小时").or_else(|| after_n.strip_prefix("小时")).or_else(|| after_n.strip_prefix("钟头")).or_else(|| after_n.strip_prefix('时')) {
                (3600i64, a)
            } else if let Some(a) = after_n.strip_prefix("分钟").or_else(|| after_n.strip_prefix('分')) {
                (60i64, a)
            } else {
                let a = after_n.strip_prefix("秒钟").or_else(|| after_n.strip_prefix('秒'))?;
                (1i64, a)
            };
        let (extra, next) = if let Some(a) = after_u.strip_prefix('半') {
            if unit_secs >= 60 {
                (unit_secs / 2, a)
            } else {
                return None;
            }
        } else {
            (0, after_u)
        };
        let secs = (val * unit_secs as f64).round();
        if !(0.0..=DAY_MAX as f64).contains(&secs) {
            return None;
        }
        total = total.checked_add(secs as i64)?.checked_add(extra)?;
        i = s.len() - next.len();
    }
    (total > 0 && total <= DAY_MAX).then_some(total)
}

/// `25`, `10m`, `1h 30m`, `90s`, `1:30`, `1小时30分`, `半小时` → seconds.
pub fn duration(text: &str) -> Option<i64> {
    let t = text.trim().replace('：', ":").to_lowercase();
    if let Ok(m) = t.parse::<i64>() {
        return (1..=1440).contains(&m).then(|| m * 60);
    }
    if let Some((m, s)) = t.split_once(':') {
        let v = m.trim().parse::<i64>().ok()?.checked_mul(60)?.checked_add(s.trim().parse().ok()?)?;
        return (v > 0 && v <= DAY_MAX).then_some(v);
    }
    if has_cjk(&t) {
        return zh_duration(&t);
    }
    let (mut total, mut num) = (0i64, String::new());
    let mut unit = String::new();
    let mut flush = |num: &mut String, unit: &mut String| -> Option<()> {
        if num.is_empty() && unit.is_empty() {
            return Some(());
        }
        let k = match unit.as_str() {
            "h" | "hr" | "hour" | "hours" | "godz" | "g" => 3600,
            "m" | "min" | "mins" | "minutes" | "minut" => 60,
            "s" | "sec" | "secs" | "sek" => 1,
            _ => return None,
        };
        let secs = (num.replace(',', ".").parse::<f64>().ok()? * k as f64).round();
        if !(0.0..=DAY_MAX as f64).contains(&secs) {
            return None;
        }
        total = total.checked_add(secs as i64)?;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in t.chars() {
        if c.is_ascii_digit() {
            if !unit.is_empty() {
                flush(&mut num, &mut unit)?;
            }
            num.push(c);
        } else if matches!(c, '.' | ',') && !num.is_empty() && unit.is_empty() {
            // "1.5h", or "2,5 min" the way it is written in Polish.
            num.push(c);
        } else if c.is_alphabetic() {
            unit.push(c);
        }
    }
    flush(&mut num, &mut unit)?;
    (total > 0 && total <= DAY_MAX).then_some(total)
}
const DAY_MAX: i64 = 86_400;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn understands() {
        let t = Date::new(2026, 12, 24); // Thursday
        let p = |s: &str| parse(s, t).map(|e| (e.title, e.day, e.minutes));
        assert_eq!(p("Dentist 3pm"), Some(("Dentist".into(), t, Some(900))));
        assert_eq!(p("Dentist at 3 pm tomorrow"), Some(("Dentist".into(), t.add(1), Some(900))));
        assert_eq!(p("Dentysta jutro o 15:30"), Some(("Dentysta".into(), t.add(1), Some(930))));
        assert_eq!(p("Call Sam on Friday"), Some(("Call Sam".into(), t.add(1), None)));
        assert_eq!(p("Obiad w czwartek 12.00"), Some(("Obiad".into(), t.add(7), Some(720))));
        assert_eq!(p("Buy 2 tickets"), Some(("Buy 2 tickets".into(), t, None)));
        assert_eq!(p("15:00"), None);
        assert_eq!(p("  "), None);
    }
    #[test]
    fn understands_chinese() {
        let t = Date::new(2026, 12, 24); // Thursday
        let p = |s: &str| parse(s, t).map(|e| (e.title, e.day, e.minutes));
        assert_eq!(p("明天下午3点看牙"), Some(("看牙".into(), t.add(1), Some(15 * 60))));
        assert_eq!(p("后天 14:30 开会"), Some(("开会".into(), t.add(2), Some(14 * 60 + 30))));
        assert_eq!(p("周五晚上8点聚餐"), Some(("聚餐".into(), t.add(1), Some(20 * 60))));
        assert_eq!(p("下周一上午9点半面试"), Some(("面试".into(), Date::new(2026, 12, 28), Some(9 * 60 + 30))));
        assert_eq!(p("今晚7点健身"), Some(("健身".into(), t, Some(19 * 60))));
        assert_eq!(p("12月30日14：30牙医"), Some(("牙医".into(), Date::new(2026, 12, 30), Some(14 * 60 + 30))));
        assert_eq!(p("1月5号上午十点一刻复查"), Some(("复查".into(), Date::new(2027, 1, 5), Some(10 * 60 + 15))));
        assert_eq!(p("买2张票"), Some(("买2张票".into(), t, None)));
        assert_eq!(p("明天下午3点"), None);
    }
    #[test]
    fn durations() {
        for (s, v) in [
            ("25", 1500),
            ("10m", 600),
            ("1h 30m", 5400),
            ("1h30", 0),
            ("90s", 90),
            ("1:30", 90),
            ("1：30", 90),
            ("5 min", 300),
            ("0", 0),
            ("abc", 0),
            ("99999999999999999999h", 0),
            ("1.5h", 5400),
            ("2,5 min", 150),
            ("0.5 h 10m", 2400),
            ("1..5h", 0),
            ("1.5", 0),
            ("10分钟", 600),
            ("1小时30分", 5400),
            ("半小时", 1800),
            ("1个半小时", 5400),
            ("2分半", 150),
            ("一刻钟", 900),
            ("十分钟", 600),
            ("两小时三十分", 9000),
            ("30秒", 30),
            ("1.5小时", 5400),
            ("随机汉字", 0),
        ] {
            assert_eq!(duration(s).unwrap_or(0), v, "{s}");
        }
        assert_eq!(timer_query("timer 10"), Some("10"));
        assert_eq!(timer_query("计时 10分钟"), Some("10分钟"));
        assert_eq!(timer_query("倒计时5分钟"), Some("5分钟"));
        assert_eq!(timer_query("定时1小时"), Some("1小时"));
        assert_eq!(timer_query("计时"), None);
    }
}
