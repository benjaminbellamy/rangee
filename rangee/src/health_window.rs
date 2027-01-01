//! The window of the health reports of a drive or of a memory card: those
//! kept so far, the latest first, and the buttons that make a new one.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::glib;
use gtk::prelude::*;
use rangee_core::reports::{self, FilesRead, Kind, Report};
use rangee_core::speed::{Firsts, Rate, Speed, is_much_slower};

use crate::health::WholeRead;
use crate::message::{Message, post};
use crate::window::close_on_escape;

/// A button that makes a new report: its label, what it tells when pointed
/// at, and the message it sends; without one it is grey, and what it tells
/// is why.
pub type Run = (String, String, Option<Box<dyn Fn() -> Message>>);

pub struct HealthWindow {
    /// The drive or the card the reports are of.
    pub of: PathBuf,
    window: gtk::Window,
    list: gtk::ListBox,
    text: gtk::TextView,
    /// Where the reports are kept; `None` for a card while no working drive
    /// is open to keep them.
    dir: Option<PathBuf>,
    reports: RefCell<Vec<Report>>,
    /// Shows a UTC timestamp as the local date and time.
    local_time: fn(&str) -> Option<String>,
}

fn kind_name(kind: Kind) -> String {
    match kind {
        Kind::Full => tr("Full report"),
        Kind::Files => tr("Files read"),
        Kind::Whole => tr("Whole card read"),
        Kind::Speed => tr("Speed test"),
    }
}

impl HealthWindow {
    pub fn open(
        parent: &impl IsA<gtk::Window>,
        sender: &Sender<Message>,
        of: &Path,
        dir: Option<PathBuf>,
        runs: Vec<Run>,
        local_time: fn(&str) -> Option<String>,
    ) -> Rc<HealthWindow> {
        let text = gtk::TextView::new();
        text.set_editable(false);
        text.set_monospace(true);
        text.set_wrap_mode(gtk::WrapMode::WordChar);
        for margin in [
            gtk::TextView::set_left_margin,
            gtk::TextView::set_right_margin,
            gtk::TextView::set_top_margin,
            gtk::TextView::set_bottom_margin,
        ] {
            margin(&text, 12);
        }
        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");
        let dates = gtk::ScrolledWindow::new();
        dates.set_child(Some(&list));
        dates.set_size_request(230, -1);
        let shown = gtk::ScrolledWindow::new();
        shown.set_child(Some(&text));
        shown.set_hexpand(true);
        let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        body.append(&dates);
        body.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        body.append(&shown);

        let header = gtk::HeaderBar::new();
        for (label, tooltip, message) in runs {
            let run = gtk::Button::with_label(&label);
            run.set_tooltip_text(Some(&tooltip));
            match message {
                Some(message) => {
                    let sender = sender.clone();
                    run.connect_clicked(move |_| post(&sender, message()));
                }
                None => run.set_sensitive(false),
            }
            header.pack_start(&run);
        }
        let copy = gtk::Button::with_label(&tr("Copy"));
        copy.set_tooltip_text(Some(&tr("Copy the report shown")));
        let copied = text.clone();
        copy.connect_clicked(move |copy| {
            let buffer = copied.buffer();
            let (start, end) = buffer.bounds();
            copy.clipboard().set_text(&buffer.text(&start, &end, false));
        });
        header.pack_end(&copy);

        let window = gtk::Window::builder()
            .transient_for(parent)
            .title(format!("{} — {}", tr("Health reports"), of.display()))
            .default_width(980)
            .default_height(720)
            .child(&body)
            .build();
        window.set_titlebar(Some(&header));
        close_on_escape(&window);

        let health = Rc::new(HealthWindow {
            of: of.to_path_buf(),
            window,
            list,
            text,
            dir,
            reports: RefCell::default(),
            local_time,
        });
        let chosen = Rc::downgrade(&health);
        health.list.connect_row_selected(move |_, row| {
            if let (Some(health), Some(row)) = (chosen.upgrade(), row) {
                health.show(row.index() as usize);
            }
        });
        health.refresh(None);
        health.window.present();
        health
    }

    pub fn close(&self) {
        self.window.close();
    }

    /// Reads the list of reports again, and shows `select`, a report just
    /// made, or else the latest.
    pub fn refresh(&self, select: Option<&Path>) {
        self.list.remove_all();
        let Some(dir) = &self.dir else {
            self.reports.borrow_mut().clear();
            self.say(&tr(
                "Reports of a memory card are kept in the import library: open a library to make one.",
            ));
            return;
        };
        let reports = match reports::list(dir) {
            Ok(reports) => reports,
            Err(error) => {
                self.reports.borrow_mut().clear();
                self.say(&error.to_string());
                return;
            }
        };
        for report in &reports {
            let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let when = (self.local_time)(&report.when).unwrap_or_else(|| report.when.clone());
            let when = gtk::Label::new(Some(&when));
            when.set_xalign(0.0);
            let kind = gtk::Label::new(Some(&kind_name(report.kind)));
            kind.set_xalign(0.0);
            kind.add_css_class("caption");
            kind.add_css_class("dim-label");
            row.append(&when);
            row.append(&kind);
            self.list.append(&row);
        }
        let index = select
            .and_then(|path| reports.iter().position(|report| report.path == path))
            .unwrap_or(0);
        let none = reports.is_empty();
        self.reports.replace(reports);
        if none {
            self.say(&tr(
                "No report yet. The buttons above make one; each is kept, so that they can be compared over time.",
            ));
        } else {
            // Selecting the row shows it.
            self.list
                .select_row(self.list.row_at_index(index as i32).as_ref());
        }
    }

    fn show(&self, index: usize) {
        let Some(path) = self
            .reports
            .borrow()
            .get(index)
            .map(|report| report.path.clone())
        else {
            return;
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => self.say(&text),
            Err(error) => self.say(&format!("{}: {error}", path.display())),
        }
    }

    /// Shows a text in place of a report.
    pub fn say(&self, text: &str) {
        self.text.buffer().set_text(text);
    }
}

/// How long something took, to the second.
pub fn lasted(seconds: f64) -> String {
    let seconds = seconds.round() as u64;
    if seconds < 60 {
        format!("{seconds} s")
    } else if seconds < 3600 {
        format!("{} min {:02} s", seconds / 60, seconds % 60)
    } else {
        format!(
            "{} h {:02} min {:02} s",
            seconds / 3600,
            seconds % 3600 / 60,
            seconds % 60
        )
    }
}

fn speed(bytes: u64, seconds: f64) -> String {
    if seconds > 0.0 {
        format!("{}/s", glib::format_size((bytes as f64 / seconds) as u64))
    } else {
        tr("too quick to tell")
    }
}

/// How many bytes of photos the time to copy is told for: a usual card.
const EXAMPLE: u64 = 64_000_000_000;

/// About how long that many bytes take, in minutes.
fn about(bytes: u64, per_second: f64) -> String {
    let minutes = (bytes as f64 / per_second / 60.0).round() as u64;
    match minutes {
        0 => tr("less than a minute"),
        minutes => to_the_minute(minutes),
    }
}

/// So many minutes, in hours and minutes.
pub fn to_the_minute(minutes: u64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) => format!("{hours} h {minutes:02} min"),
    }
}

/// What a speed test was of.
#[derive(Clone, Copy, PartialEq)]
pub enum Tested {
    Drive,
    NetworkFolder,
    Card,
}

/// The report of a speed test. `day` shows a UTC timestamp as a local date.
pub fn speed_report(
    measured: &Speed,
    firsts: &Firsts,
    of: Tested,
    day: fn(&str) -> Option<String>,
) -> String {
    let told = |what: String, rate: Rate| format!("{what}: {}", speed(rate.bytes, rate.seconds));
    let mut lines = vec![tr("Speed test")];
    lines.extend(
        measured
            .written
            .map(|written| told(tr("Writing speed"), written)),
    );
    lines.push(told(tr("Reading speed"), measured.read));
    lines.push(String::new());
    let (sentence, rate) = match (of, measured.written) {
        (Tested::Drive | Tested::NetworkFolder, Some(written)) => (
            tr("Writing {size} of photos on it takes about {time}."),
            written,
        ),
        _ => (
            tr(
                "Copying {size} from this card takes about {time}, if the disk of the import library is as fast.",
            ),
            measured.read,
        ),
    };
    lines.push(
        sentence
            .replace("{size}", &glib::format_size(EXAMPLE))
            .replace("{time}", &about(EXAMPLE, rate.per_second())),
    );
    match of {
        Tested::Drive => {}
        Tested::NetworkFolder => lines.push(tr(
            "This is the speed of the network and of the NAS together.",
        )),
        Tested::Card => lines.push(tr(
            "This is the speed of the card and of its reader together: compare tests made with the same reader.",
        )),
    }
    for (rate, first, slower) in [
        (
            measured.written,
            &firsts.written,
            tr("Writing is much slower than in the first test, on {when}: it was {speed}."),
        ),
        (
            Some(measured.read),
            &firsts.read,
            tr("Reading is much slower than in the first test, on {when}: it was {speed}."),
        ),
    ] {
        if let (Some(rate), Some(first)) = (rate, first)
            && is_much_slower(rate, first.speed)
        {
            let when = day(&first.when).unwrap_or_else(|| first.when.clone());
            lines.push(
                slower
                    .replace("{when}", &when)
                    .replace("{speed}", &speed(first.speed as u64, 1.0)),
            );
        }
    }
    lines.push(match measured.written {
        Some(_) => tr("The temporary file was deleted."),
        None => tr("Nothing was written on the card."),
    });
    lines.join("\n")
}

fn card_line(identity: Option<&(String, String)>) -> Option<String> {
    identity.map(|(model, made)| format!("{}: {model}, {} {made}", tr("Card"), tr("made")))
}

const STOPPED: &str = "Stopped before the end: this tells of the part that was read.";

/// The report of the reading of every file of a card.
pub fn files_report(read: &FilesRead, identity: Option<&(String, String)>) -> String {
    let mut lines = vec![tr("Check of the files of the card")];
    lines.extend(card_line(identity));
    lines.push(format!(
        "{}: {} ({}) {} {}",
        tr("Files read"),
        read.files,
        glib::format_size(read.bytes),
        tr("in"),
        lasted(read.seconds)
    ));
    lines.push(format!(
        "{}: {}",
        tr("Reading speed"),
        speed(read.bytes, read.seconds)
    ));
    if read.unreadable.is_empty() {
        lines.push(format!("{}: {}", tr("Unreadable"), tr("none")));
    } else {
        lines.push(format!("{}: {}", tr("Unreadable"), read.unreadable.len()));
        for (path, why) in &read.unreadable {
            lines.push(format!("  {}: {why}", path.display()));
        }
    }
    if read.stopped {
        lines.push(tr(STOPPED));
    }
    lines.join("\n")
}

/// The report of the reading of a whole card.
pub fn whole_report(read: &WholeRead, identity: Option<&(String, String)>) -> String {
    let mut lines = vec![tr("Check of the whole card")];
    lines.extend(card_line(identity));
    lines.push(format!(
        "{}: {} {} {} {} {}",
        tr("Read"),
        glib::format_size(read.bytes),
        tr("of"),
        glib::format_size(read.total),
        tr("in"),
        lasted(read.seconds)
    ));
    lines.push(format!(
        "{}: {}",
        tr("Reading speed"),
        speed(read.bytes, read.seconds)
    ));
    if read.stopped {
        lines.push(tr(STOPPED));
    } else if read.errors.is_empty() {
        lines.push(format!("{}: {}", tr("Unreadable parts"), tr("none")));
    } else {
        lines.push(format!("{}:", tr("Unreadable parts")));
        lines.extend(read.errors.lines().map(|line| format!("  {line}")));
    }
    lines.join("\n")
}

/// What the Tasks panel says once a card was checked, and whether that is
/// bad news.
pub fn check_summary(unreadable: usize, stopped: bool) -> (String, bool) {
    if stopped {
        (tr("Check of the card stopped"), false)
    } else if unreadable == 0 {
        (tr("Card checked: everything could be read"), false)
    } else {
        (
            format!(
                "{}: {unreadable} {}",
                tr("Card checked"),
                ngettext(
                    "part could not be read",
                    "parts could not be read",
                    unreadable as u32
                )
            ),
            true,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rangee_core::speed::First;

    #[test]
    fn the_report_of_the_files_tells_count_speed_and_what_failed() {
        let read = FilesRead {
            files: 2,
            bytes: 200_000_000,
            seconds: 2.0,
            unreadable: vec![(
                PathBuf::from("/card/DCIM/DSCF0003.RAF"),
                "Input/output error".into(),
            )],
            stopped: false,
        };

        let report = files_report(&read, Some(&("SD256".to_string(), "07/2025".to_string())));

        assert_eq!(
            report.lines().collect::<Vec<_>>(),
            [
                "Check of the files of the card",
                "Card: SD256, made 07/2025",
                "Files read: 2 (200.0\u{a0}MB) in 2 s",
                "Reading speed: 100.0\u{a0}MB/s",
                "Unreadable: 1",
                "  /card/DCIM/DSCF0003.RAF: Input/output error",
            ]
        );
    }

    #[test]
    fn the_report_of_a_whole_card_tells_what_the_reader_complained_of() {
        let clean = WholeRead {
            bytes: 256_000_000_000,
            total: 256_000_000_000,
            seconds: 2_705.0,
            errors: String::new(),
            stopped: false,
        };
        assert_eq!(
            whole_report(&clean, None).lines().collect::<Vec<_>>(),
            [
                "Check of the whole card",
                "Read: 256.0\u{a0}GB of 256.0\u{a0}GB in 45 min 05 s",
                "Reading speed: 94.6\u{a0}MB/s",
                "Unreadable parts: none",
            ]
        );
        let damaged = WholeRead {
            errors: "dd: error reading '/dev/mmcblk0': Input/output error".to_string(),
            ..clean
        };
        assert!(whole_report(&damaged, None).ends_with(
            "Unreadable parts:\n  dd: error reading '/dev/mmcblk0': Input/output error"
        ));
    }

    #[test]
    fn the_report_of_a_speed_test_tells_what_it_means_and_what_got_worse() {
        let rate = |bytes, seconds| Rate { bytes, seconds };
        let speed = Speed {
            written: Some(rate(1_000_000_000, 10.0)),
            read: rate(1_000_000_000, 8.0),
        };
        let day = |when: &str| Some(when[..10].to_string());
        let none = Firsts::default();
        assert_eq!(
            speed_report(&speed, &none, Tested::Drive, day)
                .lines()
                .collect::<Vec<_>>(),
            [
                "Speed test",
                "Writing speed: 100.0\u{a0}MB/s",
                "Reading speed: 125.0\u{a0}MB/s",
                "",
                "Writing 64.0\u{a0}GB of photos on it takes about 11 min.",
                "The temporary file was deleted.",
            ]
        );
        let first = |speed| {
            Some(First {
                when: "2026-12-29T10:00:00Z".to_string(),
                speed,
            })
        };
        let firsts = Firsts {
            written: first(110e6),
            read: first(300e6),
        };
        let report = speed_report(&speed, &firsts, Tested::NetworkFolder, day);
        assert!(report.contains("the network and of the NAS"));
        assert!(!report.contains("Writing is much slower"));
        assert!(report.contains(
            "Reading is much slower than in the first test, on 2026-12-29: it was 300.0\u{a0}MB/s."
        ));
        let only_read = Speed {
            written: None,
            ..speed
        };
        assert_eq!(
            speed_report(&only_read, &none, Tested::Card, day)
                .lines()
                .collect::<Vec<_>>(),
            [
                "Speed test",
                "Reading speed: 125.0\u{a0}MB/s",
                "",
                "Copying 64.0\u{a0}GB from this card takes about 9 min, if the disk of the import library is as fast.",
                "This is the speed of the card and of its reader together: compare tests made with the same reader.",
                "Nothing was written on the card.",
            ]
        );
        assert_eq!(about(EXAMPLE, 5e6), "3 h 33 min");
        assert_eq!(about(EXAMPLE, 7e9), "less than a minute");
    }

    #[test]
    fn durations_are_told_to_the_second() {
        assert_eq!(lasted(42.4), "42 s");
        assert_eq!(lasted(843.0), "14 min 03 s");
        assert_eq!(lasted(3_725.0), "1 h 02 min 05 s");
    }

    #[test]
    fn a_card_with_unreadable_parts_is_bad_news() {
        assert_eq!(
            check_summary(0, false),
            ("Card checked: everything could be read".to_string(), false)
        );
        assert_eq!(
            check_summary(2, false),
            ("Card checked: 2 parts could not be read".to_string(), true)
        );
        assert!(!check_summary(0, true).1);
    }
}
