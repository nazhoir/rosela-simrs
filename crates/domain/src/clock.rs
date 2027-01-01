// SPDX-License-Identifier: AGPL-3.0-or-later
//! Attendance by card and by attendance machine: which day a scan belongs
//! to, and what machines write down.

use time::{Date, Duration, OffsetDateTime, PrimitiveDateTime, Time};

/// Scans this close after the clock-in are the same one again.
pub const REPEAT_MINUTES: i32 = 5;
/// How long before its start a shift takes a scan, and after its end.
const EARLY: Duration = Duration::hours(4);
const LATE: Duration = Duration::hours(10);
/// The longest a night without a roster lasts.
const NIGHT: Duration = Duration::hours(16);

/// A rostered shift in real time.
#[derive(Debug, Clone, Copy)]
pub struct Duty {
    pub day: Date,
    pub starts_at: OffsetDateTime,
    pub ends_at: OffsetDateTime,
}

/// An attendance that began in the afternoon or evening before, without a
/// roster.
#[derive(Debug, Clone, Copy)]
pub struct Evening {
    pub clock_in_at: OffsetDateTime,
    pub clock_out_at: Option<OffsetDateTime>,
}

/// The day of the shift a scan belongs to. None when the day it falls on has
/// a shift that is nowhere near it: HR has to look at that one.
///
/// `today` is the calendar day of the scan, `duties` the shifts around it.
pub fn duty_day(
    at: OffsetDateTime,
    today: Date,
    duties: &[Duty],
    evening: Option<Evening>,
) -> Option<Date> {
    let nearest = duties
        .iter()
        .filter(|d| at >= d.starts_at - EARLY && at <= d.ends_at + LATE)
        .min_by_key(|d| (at - d.starts_at).abs().min((at - d.ends_at).abs()));
    if let Some(d) = nearest {
        return Some(d.day);
    }
    if duties.iter().any(|d| d.day == today) {
        return None;
    }
    let still_there = evening.is_some_and(|e| {
        at - e.clock_in_at <= NIGHT && e.clock_out_at.is_none_or(|out| at - out <= Duration::HOUR)
    });
    if still_there {
        today.previous_day()
    } else {
        Some(today)
    }
}

/// One line of an attendance log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    /// The number of the employee in the machine.
    pub pin: String,
    /// On the clock of the machine.
    pub at: PrimitiveDateTime,
}

#[derive(Debug, Default)]
pub struct Log {
    pub lines: Vec<LogLine>,
    /// Lines with something in them that could not be read.
    pub unreadable: usize,
}

/// Reads what a machine pushes as `ATTLOG`, and the same lines in a file
/// taken from it: a number, a day, a time, then things Rosela has no use for
/// (in or out as pressed, how the person was recognised). Separated by tabs,
/// spaces, commas or semicolons.
pub fn read_log(text: &str) -> Log {
    let mut log = Log::default();
    for line in text.lines() {
        let line = line.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}' || c == '\0');
        if line.is_empty() {
            continue;
        }
        match read_line(line) {
            Some(l) => log.lines.push(l),
            None => log.unreadable += 1,
        }
    }
    log
}

fn read_line(line: &str) -> Option<LogLine> {
    let mut parts = line
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '"'))
        .filter(|p| !p.is_empty());
    let pin = parts.next().and_then(pin)?;
    let date = read_date(parts.next()?)?;
    let time = read_time(parts.next()?)?;
    Some(LogLine {
        pin,
        at: PrimitiveDateTime::new(date, time),
    })
}

/// A number as machines know it: up to 24 letters and digits. Zeros in front
/// say nothing, and some machines leave them out.
pub fn pin(text: &str) -> Option<String> {
    let text = text.trim();
    let ok = (1..=24).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric());
    let bare = text.trim_start_matches('0');
    (ok && !bare.is_empty()).then(|| bare.to_ascii_uppercase())
}

fn read_date(text: &str) -> Option<Date> {
    let mut parts = text.split(['-', '/']);
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    if y.len() != 4 || parts.next().is_some() {
        return None;
    }
    let month = time::Month::try_from(m.parse::<u8>().ok()?).ok()?;
    Date::from_calendar_date(y.parse().ok()?, month, d.parse().ok()?).ok()
}

fn read_time(text: &str) -> Option<Time> {
    let mut parts = text.split(':').map(|p| p.parse::<u8>().ok());
    let (h, m) = (parts.next()??, parts.next()??);
    let s = match parts.next() {
        Some(s) => s?,
        None => 0,
    };
    Time::from_hms(h, m, s).ok()
}

/// A serial number as machines send it.
pub fn serial_number(text: &str) -> Option<String> {
    let text = text.trim();
    let ok = (4..=40).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    ok.then(|| text.to_ascii_uppercase())
}

/// An address, or a network such as 192.168.1.0/24.
pub fn network(text: &str) -> Option<String> {
    let text = text.trim();
    let (addr, bits) = match text.split_once('/') {
        Some((a, b)) => (a, Some(b.parse::<u8>().ok()?)),
        None => (text, None),
    };
    let addr: std::net::IpAddr = addr.parse().ok()?;
    let most = if addr.is_ipv4() { 32 } else { 128 };
    let bits = bits.unwrap_or(most);
    (bits <= most).then(|| format!("{addr}/{bits}"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use time::macros::{date, datetime};

    fn duty(day: Date, starts_at: OffsetDateTime, hours: i64) -> Duty {
        Duty {
            day,
            starts_at,
            ends_at: starts_at + Duration::hours(hours),
        }
    }

    #[test]
    fn a_scan_goes_to_the_nearest_shift() {
        // Night on the 1st until 7 on the 2nd, then an afternoon shift at 14.
        let night = duty(date!(2027 - 01 - 01), datetime!(2027-01-01 21:00 +7), 10);
        let noon = duty(date!(2027 - 01 - 02), datetime!(2027-01-02 14:00 +7), 7);
        let day = |at, today| duty_day(at, today, &[night, noon], None);
        let (first, second) = (date!(2027 - 01 - 01), date!(2027 - 01 - 02));
        assert_eq!(day(datetime!(2027-01-01 20:50 +7), first), Some(first));
        assert_eq!(day(datetime!(2027-01-02 07:10 +7), second), Some(first));
        assert_eq!(day(datetime!(2027-01-02 13:40 +7), second), Some(second));
        assert_eq!(day(datetime!(2027-01-02 21:05 +7), second), Some(second));
        // Nowhere near the night shift of its day.
        assert_eq!(day(datetime!(2027-01-01 08:00 +7), first), None);
    }

    #[test]
    fn without_a_roster_an_evening_runs_into_the_morning() {
        let today = date!(2027 - 01 - 02);
        let evening = Evening {
            clock_in_at: datetime!(2027-01-01 21:00 +7),
            clock_out_at: None,
        };
        let day = |at, e| duty_day(at, today, &[], e);
        let out = datetime!(2027-01-02 07:05 +7);
        assert_eq!(day(out, Some(evening)), today.previous_day());
        assert_eq!(day(out, None), Some(today));
        assert_eq!(
            day(datetime!(2027-01-02 15:00 +7), Some(evening)),
            Some(today)
        );
        let gone = Evening {
            clock_out_at: Some(datetime!(2027-01-02 05:00 +7)),
            ..evening
        };
        assert_eq!(day(out, Some(gone)), Some(today));
    }

    #[test]
    fn logs_of_machines_are_read() {
        let text = "\u{feff}12\t2027-01-01 07:01:02\t0\t1\t0\t0\n\
                    \x20      0012\t2027-01-01 14:00:00\t1\t1\t0\t0\r\n\
                    \n\
                    7,2027/01/01,07:30\n\
                    0\t2027-01-01 07:00:00\n\
                    12\t2027-13-01 07:00:00\n\
                    12\t01-01-2027 07:00:00\n\
                    FP PIN=1\tFID=6\tTMP=xxxx\n";
        let log = read_log(text);
        assert_eq!(log.unreadable, 4);
        assert_eq!(log.lines.len(), 3);
        assert_eq!(log.lines[0].at, datetime!(2027-01-01 07:01:02));
        assert_eq!(log.lines[1].pin, "12", "the same person");
        assert_eq!(log.lines[2].at, datetime!(2027-01-01 07:30));
    }

    #[test]
    fn machines_are_named_and_placed() {
        assert_eq!(serial_number(" abc-12345 ").unwrap(), "ABC-12345");
        assert!(serial_number("a b c d").is_none());
        assert_eq!(network("192.168.1.0/24").unwrap(), "192.168.1.0/24");
        assert_eq!(network("10.0.0.7").unwrap(), "10.0.0.7/32");
        assert!(network("10.0.0.7/33").is_none());
        assert!(network("kantor").is_none());
    }
}
