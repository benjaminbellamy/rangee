//! The items of the home page fall into place when rangée opens, one after
//! the other, while the photos of the animated logo do: at their pace, or
//! faster when there are more items than photos. When the drives take several
//! lines, those of a line fall together.

use std::path::{Path, PathBuf};

/// When the first photo of the logo starts to fall, after how long the next
/// one does, and how long each takes, in milliseconds.
const FIRST: i64 = 300;
const NEXT: i64 = 400;
const FALL: i64 = 550;

/// When the last photo of the logo starts to fall: the last item does too, at
/// the latest.
const LAST: i64 = 1900;

/// An item that comes later than this after the page was first shown is
/// something new, such as a drive just plugged: it does not fall.
const LATEST: i64 = 3000;

/// The memories of the day, which are worked out once the page is shown: they
/// fall however long that takes.
pub const MEMORIES: &str = "memories";

/// How far above its place an item starts, in pixels: out of the page.
const HEIGHT: f64 = 1000.0;

/// When each item starts to fall, from when the page was first shown. The
/// page is made anew each time a drive has been read: an item that was
/// falling goes on from where it was.
#[derive(Debug, Default)]
pub struct Opening {
    starts: Vec<(PathBuf, i64)>,
}

impl Opening {
    /// How long each of `items`, in the order of the page and each with the
    /// line it falls with, waits before it
    /// starts to fall, `now` milliseconds after the page was first shown: less
    /// than nothing when it is falling already, and `None` when it is in its
    /// place. Those still waiting share the time that is left, so that one
    /// more item makes them fall faster, not longer.
    pub fn waits(&mut self, items: &[(PathBuf, usize)], now: i64) -> Vec<Option<i64>> {
        self.starts.retain(|(_, start)| *start <= now);
        let waiting: Vec<&(PathBuf, usize)> = items
            .iter()
            .filter(|(item, _)| now <= LATEST || item.as_path() == Path::new(MEMORIES))
            .filter(|(item, _)| self.start(item).is_none())
            .collect();
        let lines: Vec<_> = waiting
            .chunk_by(|(_, one), (_, next)| one == next)
            .collect();
        let count = lines.len() as i64;
        let pace = |from: i64, gaps: i64| ((LAST - from).max(0) / gaps.max(1)).min(NEXT);
        let (first, next) = match self.starts.last() {
            Some((_, before)) => {
                let next = pace(*before, count);
                (before + next, next)
            }
            None => (FIRST, pace(FIRST, count - 1)),
        };
        for (rank, line) in (0..).zip(lines) {
            let start = (first + rank * next).max(now);
            let together = line.iter().map(|(item, _)| (item.clone(), start));
            self.starts.extend(together);
        }
        items
            .iter()
            .map(|(item, _)| {
                let start = self.start(item)?;
                (start + FALL > now).then_some(start - now)
            })
            .collect()
    }

    fn start(&self, item: &Path) -> Option<i64> {
        let known = self.starts.iter().find(|(known, _)| known == item);
        known.map(|(_, start)| *start)
    }

    /// Whether an item is still to land.
    pub fn is_going_on(&self, now: i64) -> bool {
        self.starts
            .last()
            .is_some_and(|(_, start)| start + FALL > now)
    }
}

/// The line each of `count` cards falls with, the first of them being `first`:
/// its own when they all fit in the first row of `per_row`, else its row.
pub fn lines(first: usize, count: usize, per_row: usize) -> Vec<usize> {
    let together = if count > per_row { per_row } else { 1 };
    (0..count).map(|card| first + card / together).collect()
}

/// How much of its way an item has gone after a share of its time, as the
/// photos of the logo go: the curve `0.35 0 0.65 1` of their animation.
fn gone(time: f64) -> f64 {
    let curve = |a: f64, b: f64, at: f64| {
        3.0 * a * at * (1.0 - at).powi(2) + 3.0 * b * at.powi(2) * (1.0 - at) + at.powi(3)
    };
    // Where on the curve that time is: halving the range each time.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..20 {
        let middle = (low + high) / 2.0;
        if curve(0.35, 0.65, middle) < time {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve(0.0, 1.0, low)
}

/// The style of an item that starts to fall in `wait` milliseconds, or that
/// started `-wait` ago. GTK takes no animation already begun: what is left of
/// the way is written out, in steps too short to be seen.
pub fn rule(class: &str, wait: i64) -> String {
    const STEPS: u32 = 12;
    let begun = (-wait).max(0) as f64 / FALL as f64;
    let mut frames = String::new();
    for step in 0..=STEPS {
        let share = f64::from(step) / f64::from(STEPS);
        let above = HEIGHT * (1.0 - gone(begun + (1.0 - begun) * share));
        // Not seen above the page while it waits.
        let opacity = u8::from(step > 0 || begun > 0.0);
        frames.push_str(&format!(
            "  {:.2}% {{ transform: translateY(-{above:.1}px); opacity: {opacity}; }}\n",
            share * 100.0
        ));
    }
    format!(
        "@keyframes {class} {{\n{frames}}}\n.{class} {{ animation: {class} {}ms linear {}ms 1 both; }}\n",
        FALL + wait.min(0),
        wait.max(0)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each on a line of its own.
    fn items(names: &[&str]) -> Vec<(PathBuf, usize)> {
        names.iter().map(PathBuf::from).zip(0..).collect()
    }

    #[test]
    fn items_fall_one_after_the_other_and_go_on_when_the_page_is_made_anew() {
        let mut opening = Opening::default();
        let two = items(&["/disk", "/nas"]);
        assert_eq!(opening.waits(&two, 0), [Some(300), Some(700)]);

        // The first is on its way, the second waits, and one more was found.
        let three = items(&["/disk", "/nas", "/late"]);
        assert_eq!(
            opening.waits(&three, 500),
            [Some(-200), Some(200), Some(600)]
        );

        assert_eq!(opening.waits(&three, 850)[0], None);
        assert!(opening.is_going_on(1649));
        assert!(!opening.is_going_on(1650));
    }

    #[test]
    fn many_items_fall_faster_to_land_with_the_logo() {
        let nine: Vec<(PathBuf, usize)> = (0..9)
            .map(|n| (PathBuf::from(format!("/{n}")), n))
            .collect();
        let mut opening = Opening::default();
        let waits: Vec<i64> = opening.waits(&nine, 0).into_iter().flatten().collect();
        assert_eq!(waits, [300, 500, 700, 900, 1100, 1300, 1500, 1700, 1900]);

        // Made anew, the page changes nothing to those that wait.
        let again = opening.waits(&nine, 600);
        assert_eq!(again[..3], [Some(-300), Some(-100), Some(100)]);
        assert_eq!(again[8], Some(1300));
    }

    #[test]
    fn the_drives_of_a_line_fall_together_when_there_are_several_lines() {
        assert_eq!(lines(1, 3, 4), [1, 2, 3]);
        assert_eq!(lines(1, 4, 4), [1, 2, 3, 4]);
        assert_eq!(lines(1, 5, 4), [1, 1, 1, 1, 2]);

        let page: Vec<(PathBuf, usize)> = [0]
            .into_iter()
            .chain(lines(1, 5, 4))
            .enumerate()
            .map(|(n, line)| (PathBuf::from(format!("/{n}")), line))
            .collect();
        let mut opening = Opening::default();
        assert_eq!(
            opening.waits(&page, 0),
            [300, 700, 700, 700, 700, 1100].map(Some)
        );
        // The page made anew while the first line falls.
        assert_eq!(
            opening.waits(&page, 800),
            [-500, -100, -100, -100, -100, 300].map(Some)
        );
    }

    #[test]
    fn an_item_found_meanwhile_takes_its_place_in_the_order_of_the_page() {
        let mut opening = Opening::default();
        opening.waits(&items(&["/a", "/c", "/d", "/e", "/f"]), 0);
        assert_eq!(
            opening.waits(&items(&["/a", "/b", "/c", "/d", "/e", "/f"]), 400),
            [-100, 220, 540, 860, 1180, 1500].map(Some)
        );
    }

    #[test]
    fn an_item_already_falling_goes_on_from_where_it_was() {
        assert!(gone(0.0) < 0.001);
        assert!((gone(0.5) - 0.5).abs() < 0.001);
        assert!(gone(1.0) > 0.999);

        let waiting = rule("one", 300);
        assert!(waiting.contains("0.00% { transform: translateY(-1000.0px); opacity: 0; }"));
        assert!(waiting.contains("animation: one 550ms linear 300ms"));
        let halfway = rule("one", -275);
        assert!(halfway.contains("0.00% { transform: translateY(-500.0px); opacity: 1; }"));
        assert!(halfway.contains("animation: one 275ms linear 0ms"));
    }

    #[test]
    fn an_item_found_when_the_others_have_landed_falls_at_once() {
        let mut opening = Opening::default();
        opening.waits(&items(&["/disk"]), 0);
        assert_eq!(
            opening.waits(&items(&["/disk", "/nas"]), 2000),
            [None, Some(0)]
        );
    }

    #[test]
    fn memories_fall_once_however_long_they_take_to_come() {
        let mut opening = Opening::default();
        opening.waits(&items(&["/disk"]), 0);
        let both = items(&["/disk", MEMORIES]);
        assert_eq!(opening.waits(&both, 9000), [None, Some(0)]);
        assert_eq!(opening.waits(&both, 9200), [None, Some(-200)]);
        assert_eq!(opening.waits(&both, 9550), [None, None]);
    }

    #[test]
    fn a_drive_plugged_later_does_not_fall() {
        let mut opening = Opening::default();
        assert_eq!(opening.waits(&items(&["/disk"]), 3001), [None]);
        assert!(!opening.is_going_on(3001));
    }
}
