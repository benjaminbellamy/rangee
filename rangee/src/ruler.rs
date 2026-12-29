//! The ruler at the left of the timeline: the time from its first photo to
//! its last, from top to bottom, years and months alike in height whether
//! they hold photos or not. A mark tells where the page is, and time is
//! stretched around it, so that days and hours can be read there.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Timelike};
use gettextrs::gettext as tr;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, pango};

const WIDTH: i32 = 160;
const HOUR: f64 = 3600.0;
const DAY: f64 = 24.0 * HOUR;
/// How the height on each side of the mark is shared: evenly over the time
/// it covers, then more and more of it to what is within this many seconds.
const EVENLY: f64 = 0.45;
const LENSES: [(f64, f64); 2] = [(0.33, 8.0 * DAY), (0.22, 8.0 * HOUR)];
/// How far from the mark what is written is larger.
const LARGER_WITHIN: f64 = 140.0;
/// The room of the date and the time at the mark, above and below it.
const MARK_ROOM: f64 = 20.0;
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

/// How much of the way from the mark to an end is done after `gone` seconds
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
    /// The mark goes evenly from one end to the other.
    fn mark(&self) -> f64 {
        self.height * (self.now - self.top) / (self.bottom - self.top)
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
        let mark = self.mark();
        let above = (time < self.now) == (self.top < self.bottom);
        let gone = (time - self.now).abs();
        match above {
            true => mark - mark * way(gone, (self.now - self.top).abs()),
            false => mark + (self.height - mark) * way(gone, (self.bottom - self.now).abs()),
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
    Year,
    Month,
    Day,
    Hour,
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

/// The lines of the ruler from top to bottom, without those that would be
/// written over others: a year goes before a month, a month before a day.
/// Each is where its year, month, day or hour begins on the way down.
fn ticks(scale: &Scale, month_name: impl Fn(i32, u32) -> String) -> Vec<Tick> {
    let down_in_time = scale.top < scale.bottom;
    let (first, last) = match down_in_time {
        true => (scale.top, scale.bottom),
        false => (scale.bottom, scale.top),
    };
    let midnight = |day: NaiveDate| seconds(day.and_time(NaiveTime::MIN));
    // The start of a period, or its end when time goes up.
    let edge = |start: f64, end: f64| if down_in_time { start } else { end };
    let mut wanted: Vec<(f64, Unit, String)> = Vec::new();

    let (from, to) = (date_of(first), date_of(last));
    let month_at = |count: i32| {
        NaiveDate::from_ymd_opt(count.div_euclid(12), count.rem_euclid(12) as u32 + 1, 1)
            .map(midnight)
    };
    let counted = |at: NaiveDateTime| at.year() * 12 + at.month0() as i32;
    for year in from.year()..=to.year() {
        if let (Some(start), Some(end)) = (month_at(year * 12), month_at(year * 12 + 12)) {
            wanted.push((edge(start, end), Unit::Year, format!("{year:04}")));
        }
    }
    for count in counted(from)..=counted(to) {
        if let (Some(start), Some(end)) = (month_at(count), month_at(count + 1)) {
            let name = month_name(count.div_euclid(12), count.rem_euclid(12) as u32 + 1);
            wanted.push((edge(start, end), Unit::Month, name));
        }
    }
    // Further from the mark there is no room for days, nor for hours.
    let today = date_of(scale.now).date();
    for away in -40..=40 {
        let day = today + TimeDelta::days(away);
        let start = midnight(day);
        if start + DAY > first && start < last {
            wanted.push((edge(start, start + DAY), Unit::Day, day.day().to_string()));
        }
    }
    let this_hour = midnight(today) + f64::from(date_of(scale.now).hour()) * HOUR;
    for away in -36..=36 {
        let start = this_hour + f64::from(away) * HOUR;
        let hour = date_of(start).hour();
        if start >= first && start <= last && hour != 0 {
            wanted.push((start, Unit::Hour, format!("{hour}:00")));
        }
    }

    wanted.sort_by_key(|(_, unit, _)| *unit);
    let mark = scale.mark();
    let mut kept: Vec<Tick> = Vec::new();
    for (time, unit, label) in wanted {
        let y = scale.place(time.clamp(first, last));
        let near = (1.0 - (y - mark).abs() / LARGER_WITHIN).max(0.0);
        let size = if unit == Unit::Year { 13.0 } else { 10.5 } + 4.0 * near;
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
                let ticks = ticks(&scale, month_name);
                draw(&ruler, snapshot, &scale, &ticks, &self.said.borrow());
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

    /// Shows the time from the first photo of the page to its last; `None`
    /// takes the ruler away.
    pub fn span(&self, ends: Option<(NaiveDateTime, NaiveDateTime)>) {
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
    for tick in ticks {
        let long = match tick.unit {
            Unit::Year => 26.0,
            Unit::Month => 18.0,
            Unit::Day => 14.0,
            Unit::Hour => 9.0,
        } + 8.0 * tick.near;
        let left = (width - long) as f32;
        let line = graphene::Rect::new(left, tick.y.floor() as f32, long as f32, 1.0);
        snapshot.append_color(&paler(0.25 + 0.5 * tick.near), &line);
        let (bold, color) = (tick.unit == Unit::Year, paler(0.6 + 0.4 * tick.near));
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
    fn months_are_alike_whether_they_hold_photos_or_not() {
        // The ruler knows of no photo but the first and the last. Far from
        // the mark, a year is as high as another.
        let scale = scale(false);
        let high = |year| scale.place(at(year + 1, 1, 1, 0)) - scale.place(at(year, 1, 1, 0));
        assert!(
            (high(2022) - high(2023)).abs() < 4.0,
            "{} {}",
            high(2022),
            high(2023)
        );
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
            let ticks = ticks(&scale, |_, month| format!("month {month}"));
            let of = |unit| ticks.iter().filter(move |tick| tick.unit == unit);
            assert_eq!(of(Unit::Year).count(), 5);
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
            for tick in super::ticks(&end, |_, _| String::new()) {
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
        let ticks = ticks(&scale, |_, _| String::new());
        assert!(ticks.iter().any(|tick| tick.label == "17:00"));
        assert!(ticks.iter().all(|tick| (0.0..=600.0).contains(&tick.y)));
    }
}
