//! The ruler between the photos and their scroll bar, on the timeline and on
//! the pages of a year, a month or a day: the time from the first photo of the page to its last, evenly
//! from top to bottom, whether there are photos or not. A mark tells where
//! the page is, and time is stretched around it only, so that days and hours
//! can be read there. Behind it, a bar for each day tells how many photos it
//! has.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Timelike};
use gettextrs::gettext as tr;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, pango};

const WIDTH: i32 = 160;
const HOUR: f64 = 3600.0;
const DAY: f64 = 24.0 * HOUR;
/// How far from the mark time is stretched, and at most which part of the
/// height that is. Further, time is even.
const STRETCHED: f64 = 200.0;
const MOST_STRETCHED: f64 = 0.25;
/// How that height is shared: evenly over the time it covers, then more and
/// more of it to what is within this many seconds.
const EVENLY: f64 = 0.2;
const LENSES: [(f64, f64); 2] = [(0.35, 8.0 * DAY), (0.45, 8.0 * HOUR)];
/// How far from the mark what is written is larger.
const LARGER_WITHIN: f64 = 140.0;
/// The room of the date and the time at the mark, above and below it.
const MARK_ROOM: f64 = 20.0;
/// Half the height of what is written at an end.
const END_ROOM: f64 = 9.0;
/// On a page of a few days, a bar stands for this long and not for a day.
const FEW_DAYS: f64 = 3.0 * DAY;
/// The bars of days too close to be told apart share rows this high, each as
/// long as that of the fullest day.
const BAR_ROW: f64 = 2.0;
/// The shortest bar, for a single photo to be seen, and the longest.
const BARS: (f64, f64) = (4.0, 150.0);
/// How much of the ink of the text they take: a thin one more, to be seen, and
/// a wide one less, for what is written over it to be read.
const THIN_INK: f64 = 0.45;
const WIDE_INK: f64 = 0.2;
/// How far the pointer goes before a press is a drag.
const DRAGGED: f64 = 4.0;

/// Names a month of a year.
type MonthName = fn(i32, u32) -> String;

/// What the ruler shows: the times at its top and at its bottom, whichever
/// is the later, and that of the mark, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    top: f64,
    bottom: f64,
    now: f64,
    height: f64,
}

/// The photos of a day, or of an hour on a page of a few days: when that
/// begins, how long it is, and how many they are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    start: f64,
    long: f64,
    photos: u32,
}

/// The slots that hold photos, by date.
fn slots(times: &[NaiveDateTime]) -> Vec<Slot> {
    let ends = times.iter().min().zip(times.iter().max());
    let Some((first, last)) = ends.map(|(first, last)| (seconds(*first), seconds(*last))) else {
        return Vec::new();
    };
    let long = if last - first <= FEW_DAYS { HOUR } else { DAY };
    let mut counts: BTreeMap<i64, u32> = BTreeMap::new();
    for time in times {
        *counts
            .entry((seconds(*time) / long).floor() as i64)
            .or_default() += 1;
    }
    let slot = |(rank, photos)| Slot {
        start: rank as f64 * long,
        long,
        photos,
    };
    counts.into_iter().map(slot).collect()
}

/// The bars of the slots: the top, the height and the length of each.
fn bars(scale: &Scale, slots: &[Slot]) -> Vec<(f64, f64, f64)> {
    let most = slots.iter().map(|slot| slot.photos).max().unwrap_or(1);
    let length = |photos: u32| {
        let share = f64::from(photos) / f64::from(most);
        BARS.0 + (BARS.1 - BARS.0) * share
    };
    let (low, high) = (scale.top.min(scale.bottom), scale.top.max(scale.bottom));
    let mut bars = Vec::new();
    let mut rows: BTreeMap<i64, u32> = BTreeMap::new();
    let last_row = ((scale.height / BAR_ROW).ceil() as i64 - 1).max(0);
    for slot in slots {
        let ends = [slot.start, slot.start + slot.long];
        let [one, other] = ends.map(|time| scale.place(time.clamp(low, high)));
        let (top, bottom) = (one.min(other), one.max(other));
        if bottom - top > 2.0 * BAR_ROW {
            // A line between it and the next.
            bars.push((top, bottom - top - 1.0, length(slot.photos)));
        } else {
            let row = (((top + bottom) / 2.0 / BAR_ROW).floor() as i64).min(last_row);
            let photos = rows.entry(row).or_default();
            *photos = slot.photos.max(*photos);
        }
    }
    bars.extend(
        rows.into_iter()
            .map(|(row, photos)| (row as f64 * BAR_ROW, BAR_ROW, length(photos))),
    );
    bars
}

/// How much of the way from the mark to where time is even is done after `gone` seconds
/// of the `whole` that separate them.
fn way(gone: f64, whole: f64) -> f64 {
    if whole <= 0.0 {
        return 0.0;
    }
    let lens = |near: f64| gone / (gone + near) * (whole + near) / whole;
    let stretched: f64 = LENSES.iter().map(|(part, near)| part * lens(*near)).sum();
    EVENLY * gone / whole + stretched
}

impl Scale {
    /// Where a time would be if none was stretched.
    fn even(&self, time: f64) -> f64 {
        self.height * (time - self.top) / (self.bottom - self.top)
    }

    /// The mark goes evenly from one end to the other.
    fn mark(&self) -> f64 {
        self.even(self.now)
    }

    /// The middle of what is written at the mark, that stays on the ruler.
    fn words(&self) -> f64 {
        let lowest = (self.height - MARK_ROOM).max(MARK_ROOM);
        self.mark().clamp(MARK_ROOM, lowest)
    }

    /// The time at which the mark would be there.
    fn time_of_mark(&self, y: f64) -> f64 {
        self.top + (self.bottom - self.top) * (y / self.height).clamp(0.0, 1.0)
    }

    /// Where a time is on the ruler.
    fn place(&self, time: f64) -> f64 {
        let (even, mark) = (self.even(time), self.mark());
        let room = if even < mark {
            mark
        } else {
            self.height - mark
        };
        let stretched = STRETCHED.min(MOST_STRETCHED * self.height).min(room);
        if (even - mark).abs() >= stretched {
            return even;
        }
        let whole = (self.bottom - self.top).abs() * stretched / self.height;
        let away = stretched * way((time - self.now).abs(), whole);
        if even < mark {
            mark - away
        } else {
            mark + away
        }
    }

    /// The time that is there.
    fn time_at(&self, y: f64) -> f64 {
        let (mut before, mut after) = (self.top, self.bottom);
        // Halved until less than a second is left of a century.
        for _ in 0..32 {
            let middle = (before + after) / 2.0;
            match self.place(middle) < y {
                true => before = middle,
                false => after = middle,
            }
        }
        (before + after) / 2.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Unit {
    /// The first photo or the last.
    End,
    Year,
    Month,
    Day,
    Hour,
    Minute,
}

/// A line of the ruler with what is written beside it.
#[derive(Debug, Clone, PartialEq)]
struct Tick {
    y: f64,
    unit: Unit,
    label: String,
    size: f64,
    /// From 0, far from the mark, to 1.
    near: f64,
}

fn seconds(at: NaiveDateTime) -> f64 {
    at.and_utc().timestamp() as f64
}

fn date_of(time: f64) -> NaiveDateTime {
    DateTime::from_timestamp(time as i64, 0)
        .unwrap_or_default()
        .naive_utc()
}

/// The first of these steps that divides `count`: what is on a larger step is
/// written first, for what is left when room lacks to be evenly apart.
fn rank(count: u32, steps: &[u32]) -> usize {
    let on = steps.iter().position(|step| count.is_multiple_of(*step));
    on.unwrap_or(steps.len())
}

/// The lines of the ruler from top to bottom, without those that would be
/// written over others: the two `ends` go first, a year before a month, a
/// month before a day. Each is where its year, month, day or hour begins on
/// the way down.
fn ticks(scale: &Scale, ends: &[String; 2], month_name: impl Fn(i32, u32) -> String) -> Vec<Tick> {
    let down_in_time = scale.top < scale.bottom;
    let (first, last) = match down_in_time {
        true => (scale.top, scale.bottom),
        false => (scale.bottom, scale.top),
    };
    let midnight = |day: NaiveDate| seconds(day.and_time(NaiveTime::MIN));
    // The start of a period, or its end when time goes up.
    let edge = |start: f64, end: f64| if down_in_time { start } else { end };
    let mut wanted: Vec<(f64, (Unit, usize), String)> = Vec::new();
    for (time, said) in [scale.top, scale.bottom].into_iter().zip(ends) {
        wanted.push((time, (Unit::End, 0), said.clone()));
    }

    let (from, to) = (date_of(first), date_of(last));
    let month_at = |count: i32| {
        NaiveDate::from_ymd_opt(count.div_euclid(12), count.rem_euclid(12) as u32 + 1, 1)
            .map(midnight)
    };
    let counted = |at: NaiveDateTime| at.year() * 12 + at.month0() as i32;
    for year in from.year()..=to.year() {
        if let (Some(start), Some(end)) = (month_at(year * 12), month_at(year * 12 + 12)) {
            let rank = rank(year.unsigned_abs(), &[10, 5]);
            wanted.push((edge(start, end), (Unit::Year, rank), format!("{year:04}")));
        }
    }
    for count in counted(from)..=counted(to) {
        if let (Some(start), Some(end)) = (month_at(count), month_at(count + 1)) {
            let month = count.rem_euclid(12) as u32;
            let name = month_name(count.div_euclid(12), month + 1);
            let rank = rank(month, &[6, 3]);
            wanted.push((edge(start, end), (Unit::Month, rank), name));
        }
    }
    // Further from the mark there is no room for days, nor for hours.
    let today = date_of(scale.now).date();
    for away in -40..=40 {
        let day = today + TimeDelta::days(away);
        let start = midnight(day);
        if start + DAY > first && start < last {
            let rank = rank(day.day0(), &[10, 5]);
            let said = day.day().to_string();
            wanted.push((edge(start, start + DAY), (Unit::Day, rank), said));
        }
    }
    let this_hour = midnight(today) + f64::from(date_of(scale.now).hour()) * HOUR;
    for away in -36..=36 {
        let start = this_hour + f64::from(away) * HOUR;
        let hour = date_of(start).hour();
        if start >= first && start <= last && hour != 0 {
            let rank = rank(hour, &[12, 6, 3]);
            wanted.push((start, (Unit::Hour, rank), format!("{hour}:00")));
        }
    }
    for away in -36..=36 {
        let start = this_hour + f64::from(away) * HOUR / 6.0;
        let at = date_of(start);
        if start >= first && start <= last && at.minute() != 0 {
            let rank = rank(at.minute(), &[30]);
            let said = format!("{}:{:02}", at.hour(), at.minute());
            wanted.push((start, (Unit::Minute, rank), said));
        }
    }

    wanted.sort_by_key(|(_, order, _)| *order);
    let mark = scale.mark();
    let mut kept: Vec<Tick> = Vec::new();
    for (time, (unit, _), label) in wanted {
        let y = scale.place(time.clamp(first, last));
        // Written whole on the ruler.
        let y = if unit == Unit::End {
            y.clamp(END_ROOM, (scale.height - END_ROOM).max(END_ROOM))
        } else {
            y
        };
        let near = (1.0 - (y - mark).abs() / LARGER_WITHIN).max(0.0);
        let size = match unit {
            Unit::End => 12.0,
            Unit::Year => 13.0 + 4.0 * near,
            _ => 10.5 + 4.0 * near,
        };
        let free = kept
            .iter()
            .all(|tick| (tick.y - y).abs() >= (tick.size + size) * 0.62);
        if free && (y - scale.words()).abs() >= MARK_ROOM + size * 0.6 {
            kept.push(Tick {
                y,
                unit,
                label,
                size,
                near,
            });
        }
    }
    kept.sort_by(|a, b| a.y.total_cmp(&b.y));
    kept
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Ruler {
        pub scale: Cell<Option<Scale>>,
        /// The date and the time at the mark, in words.
        pub said: RefCell<(String, String)>,
        /// The first photo and the last, in words.
        pub ends: RefCell<[String; 2]>,
        pub slots: RefCell<Vec<Slot>>,
        pub month_name: Cell<Option<MonthName>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Ruler {
        const NAME: &'static str = "RangeeRuler";
        type Type = super::Ruler;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Ruler {}

    impl WidgetImpl for Ruler {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let ruler = self.obj();
            if let (Some(scale), Some(month_name)) = (ruler.scale(), self.month_name.get()) {
                let ticks = ticks(&scale, &self.ends.borrow(), month_name);
                let bars = bars(&scale, &self.slots.borrow());
                draw(&ruler, snapshot, &scale, &bars, &ticks, &self.said.borrow());
            }
        }
    }
}

glib::wrapper! {
    /// The ruler, not shown until it is told what of.
    pub struct Ruler(ObjectSubclass<imp::Ruler>) @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Ruler {
    /// `chosen` is told the time the user points at.
    pub fn new(month_name: MonthName, chosen: impl Fn(NaiveDateTime) + 'static) -> Ruler {
        let ruler: Ruler = glib::Object::new();
        ruler.imp().month_name.set(Some(month_name));
        ruler.set_width_request(WIDTH);
        ruler.set_visible(false);
        ruler.set_overflow(gtk::Overflow::Hidden);
        ruler.set_cursor_from_name(Some("pointer"));
        ruler.set_tooltip_text(Some(&tr("Click or drag to go to a date")));

        // A drag moves the mark itself, which stays under the pointer; a
        // click goes to what is written there.
        let drag = gtk::GestureDrag::new();
        let chosen = Rc::new(chosen);
        let dragged = Rc::new(Cell::new(false));
        let (moves, moved) = (chosen.clone(), dragged.clone());
        drag.connect_drag_update(move |drag, _, by| {
            if let (Some(scale), Some((_, from))) = (scale_under(drag), drag.start_point())
                && (moved.get() || by.abs() > DRAGGED)
            {
                moved.set(true);
                moves(date_of(scale.time_of_mark(from + by)));
            }
        });
        drag.connect_drag_end(move |drag, _, by| {
            if let (false, Some(scale), Some((_, from))) = (
                dragged.replace(false),
                scale_under(drag),
                drag.start_point(),
            ) {
                chosen(date_of(scale.time_at(from + by)));
            }
        });
        ruler.add_controller(drag);
        ruler
    }

    /// What it shows, at the height it has.
    fn scale(&self) -> Option<Scale> {
        let height = f64::from(self.height());
        let scale = self.imp().scale.get().filter(|_| height > 0.0)?;
        Some(Scale { height, ..scale })
    }

    /// Shows the time of these photos, in the order of the page, from the
    /// first to the last; none takes the ruler away. `said` gives a date and
    /// an hour in words.
    pub fn span(&self, times: &[NaiveDateTime], said: fn(NaiveDateTime) -> (String, String)) {
        // Look-alikes stand by how good they are: the page may not begin
        // with its very first photo.
        let ends = (times.iter().min().zip(times.iter().max())).map(|(first, last)| {
            match times.first() <= times.last() {
                true => (*first, *last),
                false => (*last, *first),
            }
        });
        self.imp().slots.replace(slots(times));
        if let Some((top, bottom)) = ends {
            let in_words = [top, bottom].map(|end| {
                let (date, hour) = said(end);
                // The date of a page of one day is its title.
                if top.date() == bottom.date() {
                    hour
                } else {
                    date
                }
            });
            self.imp().ends.replace(in_words);
        }
        self.imp().scale.set(ends.map(|(top, bottom)| {
            let (top, bottom) = (seconds(top), seconds(bottom));
            Scale {
                top,
                // Photos of one moment still need a scale.
                bottom: if top == bottom { top + HOUR } else { bottom },
                now: top,
                height: 0.0,
            }
        }));
        self.set_visible(ends.is_some());
        self.queue_draw();
    }

    /// Puts the mark at this time, told in words: the date, then the hour.
    pub fn mark(&self, at: NaiveDateTime, said: (String, String)) {
        if let Some(scale) = self.imp().scale.get() {
            let (low, high) = (scale.top.min(scale.bottom), scale.top.max(scale.bottom));
            let now = seconds(at).clamp(low, high);
            self.imp().scale.set(Some(Scale { now, ..scale }));
            self.imp().said.replace(said);
            self.queue_draw();
        }
    }
}

fn scale_under(drag: &gtk::GestureDrag) -> Option<Scale> {
    drag.widget().and_downcast::<Ruler>()?.scale()
}

fn draw(
    ruler: &Ruler,
    snapshot: &gtk::Snapshot,
    scale: &Scale,
    bars: &[(f64, f64, f64)],
    ticks: &[Tick],
    (day, hour): &(String, String),
) {
    let (width, ink) = (f64::from(ruler.width()), ruler.color());
    let paler = |alpha: f64| gdk::RGBA::new(ink.red(), ink.green(), ink.blue(), alpha as f32);
    // Written so that it ends at `right`, its middle at `y`.
    let write = |text: &str, right: f64, y: f64, size: f64, bold: bool, color: &gdk::RGBA| {
        let line = ruler.create_pango_layout(Some(text));
        let mut font = pango::FontDescription::new();
        font.set_absolute_size(size * f64::from(pango::SCALE));
        if bold {
            font.set_weight(pango::Weight::Bold);
        }
        line.set_font_description(Some(&font));
        let (wide, tall) = line.pixel_size();
        let (wide, tall) = (f64::from(wide), f64::from(tall));
        let top = (y - tall / 2.0).clamp(0.0, (scale.height - tall).max(0.0));
        snapshot.save();
        snapshot.translate(&graphene::Point::new((right - wide) as f32, top as f32));
        snapshot.append_layout(&line, color);
        snapshot.restore();
    };
    for (top, tall, long) in bars {
        let bar = graphene::Rect::new(
            (width - long) as f32,
            *top as f32,
            *long as f32,
            *tall as f32,
        );
        let thin = *tall <= 2.0 * BAR_ROW;
        snapshot.append_color(&paler(if thin { THIN_INK } else { WIDE_INK }), &bar);
    }
    for tick in ticks {
        let long = match tick.unit {
            Unit::End | Unit::Year => 26.0,
            Unit::Month => 18.0,
            Unit::Day => 14.0,
            Unit::Hour => 9.0,
            Unit::Minute => 5.0,
        } + 8.0 * tick.near;
        let left = (width - long) as f32;
        let line = graphene::Rect::new(left, tick.y.floor() as f32, long as f32, 1.0);
        snapshot.append_color(&paler(0.25 + 0.5 * tick.near), &line);
        let bold = matches!(tick.unit, Unit::End | Unit::Year);
        let color = paler(if tick.unit == Unit::End {
            1.0
        } else {
            0.8 + 0.2 * tick.near
        });
        write(
            &tick.label,
            width - long - 6.0,
            tick.y,
            tick.size,
            bold,
            &color,
        );
    }
    let accent = adw::StyleManager::default().accent_color_rgba();
    let line = graphene::Rect::new(
        (width - 12.0) as f32,
        (scale.mark() - 1.5) as f32,
        12.0,
        3.0,
    );
    snapshot.append_color(&accent, &line);
    let middle = scale.words();
    write(day, width - 18.0, middle - 9.0, 13.0, true, &accent);
    write(hour, width - 18.0, middle + 9.0, 17.0, true, &accent);
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENDS: [&str; 2] = ["first", "last"];

    fn at(year: i32, month: u32, day: u32, hour: u32) -> f64 {
        let day = NaiveDate::from_ymd_opt(year, month, day).unwrap();
        seconds(day.and_hms_opt(hour, 0, 0).unwrap())
    }

    /// Five years, the oldest at the top or the latest.
    fn scale(latest_first: bool) -> Scale {
        let (first, last) = (at(2022, 1, 1, 0), at(2026, 12, 29, 12));
        let (top, bottom) = if latest_first {
            (last, first)
        } else {
            (first, last)
        };
        Scale {
            top,
            bottom,
            now: at(2025, 8, 15, 16),
            height: 800.0,
        }
    }

    #[test]
    fn time_goes_down_the_ruler_from_one_end_to_the_other() {
        for latest_first in [false, true] {
            let scale = scale(latest_first);
            assert!(scale.place(scale.top).abs() < 1e-6);
            assert!((scale.place(scale.bottom) - 800.0).abs() < 1e-6);
            assert!((scale.place(scale.now) - scale.mark()).abs() < 1e-6);
            let along = |part: f64| scale.top + (scale.bottom - scale.top) * part / 500.0;
            let places: Vec<f64> = (0..=500)
                .map(|n| scale.place(along(f64::from(n))))
                .collect();
            assert!(places.is_sorted());
        }
    }

    #[test]
    fn time_is_even_but_around_the_mark() {
        for latest_first in [false, true] {
            let scale = scale(latest_first);
            for month in 0..60 {
                let time = at(2022 + month / 12, month as u32 % 12 + 1, 1, 0);
                let even = scale.even(time);
                if (even - scale.mark()).abs() >= STRETCHED {
                    assert_eq!(scale.place(time), even);
                }
            }
        }
    }

    #[test]
    fn the_bar_of_a_day_is_as_long_as_it_has_photos() {
        let day = |day: u32| NaiveDate::from_ymd_opt(2026, 5, day).unwrap();
        let time = |of: u32, hour: u32| day(of).and_hms_opt(hour, 10, 0).unwrap();
        let mut times = vec![time(1, 8), time(20, 8), time(20, 9), time(20, 23)];
        times.push(time(31, 8));
        let found = slots(&times);
        let photos: Vec<u32> = found.iter().map(|slot| slot.photos).collect();
        assert_eq!(photos, [1, 3, 1]);
        assert!(found.iter().all(|slot| slot.long == DAY));

        for latest_first in [false, true] {
            let (first, last) = (seconds(time(1, 8)), seconds(time(31, 8)));
            let ends = if latest_first {
                (last, first)
            } else {
                (first, last)
            };
            let scale = Scale {
                top: ends.0,
                bottom: ends.1,
                now: first,
                height: 800.0,
            };
            let bars = bars(&scale, &found);
            assert_eq!(bars.len(), 3);
            let longest = bars.iter().max_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
            assert_eq!(longest.2, BARS.1);
            // Where the 20th is, and nothing where there is no photo.
            let noon = scale.place(seconds(day(20).and_hms_opt(12, 0, 0).unwrap()));
            assert!(longest.0 < noon && noon < longest.0 + longest.1);
            let empty = scale.place(seconds(day(10).and_hms_opt(12, 0, 0).unwrap()));
            assert!(
                !bars
                    .iter()
                    .any(|(top, tall, _)| (*top..top + tall).contains(&empty))
            );
        }

        // Within a day, by the hour.
        let photos: Vec<u32> = slots(&times[1..4]).iter().map(|slot| slot.photos).collect();
        assert_eq!(photos, [1, 1, 1]);
        assert_eq!(slots(&[]), []);
    }

    #[test]
    fn days_too_close_to_be_told_apart_share_a_bar_of_the_fullest() {
        let scale = Scale {
            now: at(2022, 1, 1, 0),
            ..scale(false)
        };
        let slot = |day: u32, photos: u32| Slot {
            start: at(2025, 3, day, 0),
            long: DAY,
            photos,
        };
        let bars = bars(&scale, &[slot(2, 5), slot(3, 9), slot(30, 9)]);
        assert_eq!(bars.len(), 2);
        assert_eq!((bars[0].1, bars[0].2), (BAR_ROW, BARS.1));
    }

    #[test]
    fn the_first_photo_and_the_last_are_always_told() {
        for now in [at(2022, 1, 1, 0), at(2024, 2, 3, 4), at(2026, 12, 29, 12)] {
            let scale = Scale {
                now,
                ..scale(false)
            };
            let ticks = ticks(&scale, &ENDS.map(String::from), |_, _| String::new());
            let ends: Vec<&str> = ticks
                .iter()
                .filter(|tick| tick.unit == Unit::End)
                .map(|tick| tick.label.as_str())
                .collect();
            // Where the mark is at an end, it tells that date itself.
            let told: Vec<&str> = [(scale.top, "first"), (scale.bottom, "last")]
                .into_iter()
                .filter(|(end, _)| *end != now)
                .map(|(_, said)| said)
                .collect();
            assert_eq!(ends, told);
        }
    }

    #[test]
    fn a_day_at_the_mark_is_higher_than_a_far_month() {
        let scale = scale(true);
        let high = |from: f64, to: f64| (scale.place(from) - scale.place(to)).abs();
        let day = high(at(2025, 8, 15, 0), at(2025, 8, 16, 0));
        assert!(
            day > 3.0 * high(at(2023, 5, 1, 0), at(2023, 6, 1, 0)),
            "{day}"
        );
    }

    #[test]
    fn what_is_pointed_at_is_found_again() {
        for latest_first in [false, true] {
            let scale = scale(latest_first);
            for time in [at(2022, 3, 4, 5), at(2025, 8, 15, 11), at(2026, 6, 1, 0)] {
                assert!((scale.time_at(scale.place(time)) - time).abs() < 60.0);
            }
            assert!((scale.time_of_mark(scale.mark()) - scale.now).abs() < 1.0);
        }
    }

    #[test]
    fn days_and_hours_are_only_written_near_the_mark() {
        for latest_first in [false, true] {
            let scale = scale(latest_first);
            let ticks = ticks(&scale, &ENDS.map(String::from), |_, month| {
                format!("month {month}")
            });
            let of = |unit| ticks.iter().filter(move |tick| tick.unit == unit);
            // The date of the first photo stands for its year.
            assert_eq!(of(Unit::Year).count(), 4);
            assert!(of(Unit::Month).count() > 6);
            assert!(of(Unit::Day).count() >= 3 && of(Unit::Hour).count() >= 2);
            let furthest = |unit| {
                let away = of(unit).map(|tick| (tick.y - scale.mark()).abs());
                away.fold(0.0, f64::max)
            };
            assert!(furthest(Unit::Hour) < 800.0 / 4.0 && furthest(Unit::Day) < 800.0 / 2.0);
            // Nothing is written over something else, nor over the mark,
            // even at an end.
            let end = Scale {
                now: scale.top,
                ..scale
            };
            for tick in super::ticks(&end, &ENDS.map(String::from), |_, _| String::new()) {
                assert!(tick.y >= 2.0 * MARK_ROOM);
            }
            for pair in ticks.windows(2) {
                assert!(pair[1].y - pair[0].y >= (pair[0].size + pair[1].size) / 2.0);
            }
        }
    }

    #[test]
    fn photos_of_one_day_have_a_ruler_too() {
        let scale = Scale {
            top: at(2026, 8, 12, 9),
            bottom: at(2026, 8, 12, 18),
            now: at(2026, 8, 12, 9),
            height: 600.0,
        };
        let ticks = ticks(&scale, &ENDS.map(String::from), |_, _| String::new());
        assert!(ticks.iter().any(|tick| tick.label == "17:00"));
        assert!(ticks.iter().all(|tick| (0.0..=600.0).contains(&tick.y)));
    }
}
