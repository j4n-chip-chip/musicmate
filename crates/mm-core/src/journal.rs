//! Practice journal (T1.10): sessions, goals, streaks and weekly totals.
//!
//! A session belongs to the calendar day where it was played: its start
//! time in the time zone the phone was in then. So flying, time-zone changes
//! and daylight saving never move or double-count a day.

use jiff::civil::Date;
use jiff::civil::Weekday;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use mm_store::{Store, StoreError, Table};

pub use jiff::Timestamp as Time;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the player was using.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// The tuner was listening.
    Tuner,
    /// The metronome was playing.
    Metronome,
    /// The drone was playing.
    Drone,
    /// Typed in by the player.
    Manual,
    /// A score from the library was open.
    Score,
}

/// One practice session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
    /// When it started.
    pub start: Timestamp,
    /// How long, in whole minutes.
    pub minutes: u32,
    /// What was used.
    pub source: Source,
    /// Time zone name (like `Asia/Manila`) where it was played.
    pub zone: String,
    /// The player's note.
    pub note: String,
}

impl Session {
    /// The local calendar day of the session.
    ///
    /// ```
    /// use mm_core::journal::{Session, Source};
    /// let start: jiff::Timestamp = "2026-12-21T15:30:00Z".parse().unwrap();
    /// let s = Session { start, minutes: 5, source: Source::Manual, zone: "Asia/Manila".into(), note: String::new() };
    /// // 15:30 UTC is 23:30 in Manila: still the 21st there.
    /// assert_eq!(s.day(), jiff::civil::date(2026, 12, 21));
    /// ```
    pub fn day(&self) -> Date {
        // shortcut: an unknown zone name counts in UTC; fine unless the phone's tz database lacks the zone.
        let tz = TimeZone::get(&self.zone).unwrap_or(TimeZone::UTC);
        self.start.to_zoned_datetime(tz).date()
    }
}

/// Practice goals in minutes; 0 means no goal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Goals {
    /// Minutes per day. A day only counts for the streak once this is reached.
    pub per_day: u32,
    /// Minutes per week (Monday to Sunday).
    pub per_week: u32,
}

/// Minutes played on each day.
///
/// ```
/// assert!(mm_core::journal::day_totals(&[]).is_empty());
/// ```
pub fn day_totals(sessions: &[Session]) -> BTreeMap<Date, u32> {
    let mut days = BTreeMap::new();
    for s in sessions {
        *days.entry(s.day()).or_insert(0u32) += s.minutes;
    }
    days
}

/// Days in a row that met the daily goal (at least 1 minute without one),
/// ending today, or yesterday while today is not done yet.
///
/// ```
/// use mm_core::journal::{Goals, streak};
/// assert_eq!(streak(&[], Goals::default(), jiff::civil::date(2026, 12, 21)), 0);
/// ```
pub fn streak(sessions: &[Session], goals: Goals, today: Date) -> u32 {
    let days = day_totals(sessions);
    let need = goals.per_day.max(1);
    let done = |d: &Date| days.get(d).is_some_and(|&m| m >= need);
    let mut day = if done(&today) {
        Some(today)
    } else {
        today.yesterday().ok()
    };
    let mut count = 0;
    while let Some(d) = day.filter(done) {
        count += 1;
        day = d.yesterday().ok();
    }
    count
}

/// Minutes for each day, Monday to Sunday, of the week holding `today`.
///
/// ```
/// use mm_core::journal::week_totals;
/// assert_eq!(week_totals(&[], jiff::civil::date(2026, 12, 21)), [0; 7]);
/// ```
pub fn week_totals(sessions: &[Session], today: Date) -> [u32; 7] {
    let days = day_totals(sessions);
    let mut out = [0; 7];
    let mut day = Some(today);
    for _ in 0..Weekday::Monday.until(today.weekday()) {
        day = day.and_then(|d| d.yesterday().ok());
    }
    for slot in &mut out {
        if let Some(d) = day {
            *slot = days.get(&d).copied().unwrap_or(0);
            day = d.tomorrow().ok();
        }
    }
    out
}

/// Times one automatic session (tuner, metronome or drone in use).
#[derive(Debug, Default)]
pub struct Timer {
    running: Option<(Source, Timestamp)>,
}

impl Timer {
    /// Start timing, unless already running.
    ///
    /// ```
    /// let mut t = mm_core::journal::Timer::default();
    /// t.start(mm_core::journal::Source::Tuner, jiff::Timestamp::UNIX_EPOCH);
    /// ```
    pub fn start(&mut self, source: Source, now: Timestamp) {
        self.running.get_or_insert((source, now));
    }

    /// Stop. Gives the session if it lasted at least a minute.
    ///
    /// ```
    /// use mm_core::journal::{Source, Timer};
    /// let mut t = Timer::default();
    /// let t0 = jiff::Timestamp::UNIX_EPOCH;
    /// t.start(Source::Drone, t0);
    /// let s = t.stop(t0 + jiff::SignedDuration::from_secs(120), "UTC").unwrap();
    /// assert_eq!(s.minutes, 2);
    /// ```
    pub fn stop(&mut self, now: Timestamp, zone: &str) -> Option<Session> {
        let (source, start) = self.running.take()?;
        let secs = now.duration_since(start).as_secs();
        (secs >= 60).then(|| Session {
            start,
            minutes: u32::try_from((secs + 30) / 60).unwrap_or(u32::MAX),
            source,
            zone: zone.to_string(),
            note: String::new(),
        })
    }
}

const GOALS_ID: &str = "goals";

/// Save a session.
///
/// ```
/// use mm_core::journal::*;
/// # let dir = std::env::temp_dir().join(format!("mm-core-doc-{}", std::process::id()));
/// let store = mm_store::Store::open(&dir.join("doc.db")).unwrap();
/// let s = Session { start: Time::UNIX_EPOCH, minutes: 5, source: Source::Manual, zone: "UTC".into(), note: "scales".into() };
/// save_session(&store, &s).unwrap();
/// assert_eq!(load_sessions(&store).unwrap(), vec![s]);
/// save_goals(&store, Goals { per_day: 20, per_week: 0 }).unwrap();
/// assert_eq!(load_goals(&store).unwrap().per_day, 20);
/// # drop(store);
/// # std::fs::remove_dir_all(dir).unwrap();
/// ```
pub fn save_session(store: &Store, s: &Session) -> Result<(), StoreError> {
    // Zero-padded milliseconds: ids sort oldest first.
    let id = format!("{:020}", s.start.as_millisecond());
    store.put(Table::PracticeSessions, &id, s)
}

/// Every session, oldest first.
/// See [`save_session`] for an example.
pub fn load_sessions(store: &Store) -> Result<Vec<Session>, StoreError> {
    Ok(store
        .all(Table::PracticeSessions)?
        .into_iter()
        .map(|(_, s)| s)
        .collect())
}

/// Save the goals.
/// See [`save_session`] for an example.
pub fn save_goals(store: &Store, g: Goals) -> Result<(), StoreError> {
    store.put(Table::Goals, GOALS_ID, &g)
}

/// The saved goals, or none set.
/// See [`save_session`] for an example.
pub fn load_goals(store: &Store) -> Result<Goals, StoreError> {
    Ok(store.get(Table::Goals, GOALS_ID)?.unwrap_or_default())
}

/// Open the app's database.
///
/// ```no_run
/// let store = mm_core::journal::open_store().unwrap();
/// ```
pub fn open_store() -> Result<Store, StoreError> {
    let dir = mm_store::data_dir()
        .ok_or_else(|| StoreError::Io(std::io::Error::other("no data folder")))?;
    Store::open(&dir.join("musicmate.db"))
}

/// The phone's time zone name now, and today's date there.
///
/// ```
/// let (zone, _today) = mm_core::journal::here_now();
/// assert!(!zone.is_empty());
/// ```
pub fn here_now() -> (String, Date) {
    let now = ZonedDateTime::now();
    let zone = now.time_zone().iana_name().unwrap_or("UTC").to_string();
    (zone, now.date())
}
