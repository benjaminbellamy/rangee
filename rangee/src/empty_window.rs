//! The small window that asks before the trashes of a drive are emptied for
//! the next trip.

use adw::prelude::*;
use gettextrs::{gettext as tr, ngettext};
use rangee_core::other_library::{Emptying, Stays};

/// Says so many photos, `{}` standing for how many.
type Words = fn(u32) -> String;

fn counted(count: usize, words: Words) -> String {
    words(count as u32).replace("{}", &count.to_string())
}

/// Why photos stay in their trash, one line for each reason. Those thrown
/// away are told apart: they can be asked for.
pub fn staying(found: &Emptying) -> Vec<String> {
    let reasons: [(Stays, Words); 3] = [
        (Stays::MissingHere, |n| {
            ngettext(
                "{} photo stays: the import library no longer holds it whole.",
                "{} photos stay: the import library no longer holds them whole.",
                n,
            )
        }),
        (Stays::MoreThere, |n| {
            ngettext(
                "{} photo stays: it was changed there, and the import library does not have the change.",
                "{} photos stay: they were changed there, and the import library does not have the changes.",
                n,
            )
        }),
        (Stays::DamagedHere, |n| {
            ngettext(
                "{} photo stays: its copy in the import library is damaged or cannot be read.",
                "{} photos stay: their copies in the import library are damaged or cannot be read.",
                n,
            )
        }),
    ];
    reasons
        .into_iter()
        .filter_map(|(why, words)| {
            let count = found
                .staying
                .iter()
                .filter(|photo| photo.why == why)
                .count();
            (count > 0).then(|| counted(count, words))
        })
        .collect()
}

/// How many photos were thrown away, and what their files weigh.
pub fn thrown_away(found: &Emptying) -> (usize, u64) {
    let thrown = found
        .staying
        .iter()
        .filter(|photo| photo.why == Stays::ThrownAway);
    (
        thrown.clone().count(),
        thrown.map(|photo| photo.bytes).sum(),
    )
}

/// What the window says before anything is ticked: what would be deleted,
/// what stays, and how many photos, `kept`, are not in a trash.
fn told(found: &Emptying, from: &str, to: &str, kept: usize) -> String {
    let mut lines = vec![
        counted(found.photos, |n| {
            ngettext(
                "{} photo in the trash of “{from}” is also on “{to}”. It will be deleted from “{from}” for good, once its copy on “{to}” is read and found the same.",
                "{} photos in the trash of “{from}” are also on “{to}”. They will be deleted from “{from}” for good, once their copies on “{to}” are read and found the same.",
                n,
            )
        })
        .replace("{from}", from)
        .replace("{to}", to),
    ];
    lines.extend(staying(found));
    if kept > 0 {
        lines.push(counted(kept, |n| {
            ngettext(
                "{} photo is not in the trash, and stays.",
                "{} photos are not in the trash, and stay.",
                n,
            )
        }));
    }
    lines.join("\n\n")
}

/// Asks whether to empty the trashes of the drive named `from`, whose photos
/// are on the one named `to`. Hands over whether the photos thrown away go
/// too.
pub fn ask(
    parent: &impl IsA<gtk::Widget>,
    from: &str,
    to: &str,
    found: &Emptying,
    kept: usize,
    chosen: impl Fn(bool) + 'static,
) {
    let dialog = adw::AlertDialog::new(
        Some(&tr("Empty “{}” for the next trip?").replace("{}", from)),
        Some(&told(found, from, to, kept)),
    );
    let (thrown, thrown_bytes) = thrown_away(found);
    let check = gtk::CheckButton::new();
    let words = gtk::Label::new(Some(&counted(thrown, |n| {
        ngettext(
            "Also delete {} photo you threw away, which is not among those of the import library",
            "Also delete {} photos you threw away, which are not among those of the import library",
            n,
        )
    })));
    words.set_wrap(true);
    words.set_xalign(0.0);
    check.set_child(Some(&words));
    check.set_tooltip_text(Some(&tr(
        "Tick it if you are sure you do not want them: it makes room for the next trip. Deleted, they cannot be put back.",
    )));
    check.set_visible(thrown > 0);
    let sum = gtk::Label::new(None);
    sum.set_xalign(0.0);
    let fields = gtk::Box::new(gtk::Orientation::Vertical, 12);
    fields.append(&check);
    fields.append(&sum);
    dialog.set_extra_child(Some(&fields));
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("empty", &tr("Delete for good"));
    dialog.set_response_appearance("empty", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    let (photos, bytes) = (found.photos, found.bytes);
    let asking = dialog.downgrade();
    let tell = move |ticked: bool| {
        let bytes = bytes + if ticked { thrown_bytes } else { 0 };
        sum.set_text(&format!(
            "{} {}",
            tr("Room this frees:"),
            gtk::glib::format_size(bytes)
        ));
        if let Some(dialog) = asking.upgrade() {
            dialog.set_response_enabled("empty", photos > 0 || ticked);
        }
    };
    tell(false);
    check.connect_toggled(move |check| tell(check.is_active()));
    dialog.connect_response(Some("empty"), move |_, _| chosen(check.is_active()));
    dialog.present(Some(parent));
}

#[cfg(test)]
mod tests {
    use rangee_core::other_library::Staying;

    use super::*;

    #[test]
    fn what_stays_is_told_by_reason_and_what_was_thrown_away_apart() {
        let photo = |stem: &str, why| Staying {
            folder: "2026/2026-08 Trip".to_string(),
            stem: stem.to_string(),
            bytes: 10,
            why,
        };
        let found = Emptying {
            photos: 3,
            staying: vec![
                photo("A", Stays::ThrownAway),
                photo("B", Stays::MissingHere),
                photo("C", Stays::ThrownAway),
                photo("D", Stays::MissingHere),
                photo("E", Stays::MoreThere),
            ],
            ..Emptying::default()
        };
        assert_eq!(thrown_away(&found), (2, 20));
        assert_eq!(
            staying(&found),
            [
                "2 photos stay: the import library no longer holds them whole.",
                "1 photo stays: it was changed there, and the import library does not have the change.",
            ]
        );
        let text = told(&found, "Trip", "Photos2026", 1);
        assert!(text.starts_with("3 photos in the trash of “Trip” are also on “Photos2026”."));
        assert!(text.ends_with("1 photo is not in the trash, and stays."));
    }
}
