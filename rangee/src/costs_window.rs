//! The window of what the online storages really cost, month by month, as
//! the companies that hold them count it. Which accounts tell it is set
//! under Accounts.

use std::cell::{Cell, RefCell};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use adw::prelude::*;
use async_channel::Sender;
use chrono::{Datelike, Local, Months, NaiveDate};
use gettextrs::gettext as tr;
use gtk::glib;
use rangee_core::billing::Cost;
use serde_json::{Value, json};

use crate::accounts::{Account, Kind};
use crate::button_face::dress_in_full;
use crate::cost::{number, ovh_region};
use crate::message::{Message, post};
use crate::online_backup::{note, say};
use crate::settings::Settings;
use crate::window::{block_spinner, close_on_escape, left_label, month_name, setting_note};

/// A container rangée uses, and the region of OVH it is in.
type Container = (String, String);

/// The containers of OVH among the accounts.
fn containers(settings: &Settings) -> Vec<Container> {
    let accounts = settings.accounts_of(Kind::S3).into_iter();
    accounts
        .filter_map(|account| {
            let region = ovh_region(&account.address)?.to_string();
            Some((account.bucket, region))
        })
        .collect()
}

/// The costs of these containers only: the account may hold others. The
/// region only tells apart containers of the same name: OVH may write it in
/// another way than in the endpoint.
fn of_ours(costs: &[Cost], ours: &[Container]) -> Vec<Cost> {
    let is_ours = |cost: &Cost| {
        let mut named = ours.iter().filter(|(name, _)| *name == cost.container);
        let mut namesakes = costs.iter().filter(|one| one.container == cost.container);
        let alone = namesakes.all(|one| one.region == cost.region);
        named.any(|(_, region)| alone || region.eq_ignore_ascii_case(&cost.region))
    };
    costs.iter().filter(|cost| is_ours(cost)).cloned().collect()
}

fn amount(value: f64, currency: &str) -> String {
    let currency = match currency {
        "EUR" => "€",
        other => other,
    };
    format!("{} {currency}", number(value, 2))
}

pub fn in_letters(month: NaiveDate) -> String {
    format!(
        "{} {}",
        month_name(month.year(), month.month()),
        month.year()
    )
}

/// What was last told, kept on the computer: it is asked once a day.
#[derive(Debug, Default, PartialEq)]
struct Kept {
    /// The day it was told, unless it is to be asked again.
    day: Option<NaiveDate>,
    costs: Vec<Cost>,
}

impl Kept {
    fn path() -> PathBuf {
        glib::user_data_dir().join("rangee").join("costs.json")
    }

    /// Nothing is kept at first.
    fn read(path: &Path) -> io::Result<Kept> {
        let content = match fs::read(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Kept::default()),
            content => content?,
        };
        Kept::parsed(&content).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{} is damaged", path.display()),
            )
        })
    }

    fn parsed(content: &[u8]) -> Option<Kept> {
        let kept: Value = serde_json::from_slice(content).ok()?;
        let text = |value: &Value| value.as_str().map(str::to_string);
        let costs = kept["costs"].as_array()?.iter().map(|cost| {
            Some(Cost {
                month: cost["month"].as_str()?.parse().ok()?,
                container: text(&cost["container"])?,
                region: text(&cost["region"])?,
                amount: cost["amount"].as_f64()?,
                currency: text(&cost["currency"])?,
                ended: cost["ended"].as_bool()?,
            })
        });
        Some(Kept {
            day: Some(kept["day"].as_str()?.parse().ok()?),
            costs: costs.collect::<Option<_>>()?,
        })
    }

    fn write(&self, path: &Path) -> io::Result<()> {
        let costs = self.costs.iter().map(|cost| {
            json!({
                "month": cost.month.to_string(),
                "container": cost.container,
                "region": cost.region,
                "amount": cost.amount,
                "currency": cost.currency,
                "ended": cost.ended,
            })
        });
        let day = self.day.map(|day| day.to_string());
        let kept = json!({"day": day, "costs": costs.collect::<Vec<_>>()});
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        glib::file_set_contents(path, kept.to_string().as_bytes()).map_err(io::Error::other)
    }
}

/// What all the storages cost in a month, if anything was counted for it.
fn total(costs: &[Cost], month: NaiveDate) -> Option<String> {
    let mut sums: Vec<(&str, f64)> = Vec::new();
    for cost in costs.iter().filter(|cost| cost.month == month) {
        match sums.iter_mut().find(|(known, _)| *known == cost.currency) {
            Some((_, sum)) => *sum += cost.amount,
            None => sums.push((&cost.currency, cost.amount)),
        }
    }
    let told: Vec<String> = sums.iter().map(|(of, sum)| amount(*sum, of)).collect();
    Some(told.join(" + ")).filter(|told| !told.is_empty())
}

/// What all the storages cost in a month, and its name.
pub struct Month {
    pub name: String,
    pub total: Option<String>,
}

/// This month so far, and the one before.
fn two_months(costs: &[Cost], today: NaiveDate) -> Option<[Month; 2]> {
    let current = today.with_day(1)?;
    let months = [current, current.checked_sub_months(Months::new(1))?].map(|month| Month {
        name: month_name(month.year(), month.month()),
        total: total(costs, month),
    });
    let is_told = months.iter().any(|month| month.total.is_some());
    is_told.then_some(months)
}

/// The accounts that tell what the storages cost, and these storages.
fn concerned(settings: &Settings) -> Vec<Account> {
    let mut accounts = settings.accounts_of(Kind::Ovh);
    accounts.extend(settings.accounts_of(Kind::S3));
    accounts
}

pub struct CostsWindow {
    window: gtk::Window,
    /// Whether the keyring holds the key of an account that tells the costs.
    has_key: Cell<bool>,
    waiting: gtk::Box,
    trouble: gtk::Label,
    months: gtk::Box,
    read: gtk::Button,
    /// The day they were last asked, whether they answered or not.
    tried: Cell<Option<NaiveDate>>,
    known: RefCell<Vec<Account>>,
    kept: RefCell<Kept>,
}

impl CostsWindow {
    pub fn new(
        parent: &impl IsA<gtk::Window>,
        sender: &Sender<Message>,
        settings: &Settings,
    ) -> CostsWindow {
        let waiting = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        waiting.append(&block_spinner(24));
        waiting.append(&left_label(&tr("Asking OVH…"), None));
        waiting.set_visible(false);
        let trouble = note();
        trouble.add_css_class("error");
        trouble.set_selectable(true);
        let months = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let read = gtk::Button::new();
        dress_in_full(&read, "view-refresh-symbolic", &tr("Read the costs"));
        read.set_tooltip_text(Some(&tr("Ask OVH again what your storages cost")));
        read.set_halign(gtk::Align::Start);
        let to = sender.clone();
        read.connect_clicked(move |_| post(&to, Message::ReadCosts));
        let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
        for side in [
            gtk::Widget::set_margin_top,
            gtk::Widget::set_margin_bottom,
            gtk::Widget::set_margin_start,
            gtk::Widget::set_margin_end,
        ] {
            side(content.upcast_ref(), 24);
        }
        content.append(&left_label(
            &tr("What OVH really counts for each of your storages, month by month."),
            None,
        ));
        content.append(&read);
        content.append(&waiting);
        content.append(&trouble);
        content.append(&months);
        let scroll = gtk::ScrolledWindow::new();
        scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroll.set_child(Some(&content));
        let window = gtk::Window::new();
        window.set_title(Some(&tr("What your storages cost")));
        window.set_transient_for(Some(parent));
        window.set_modal(true);
        window.set_hide_on_close(true);
        window.set_default_size(560, 620);
        window.set_child(Some(&scroll));
        close_on_escape(&window);
        let page = CostsWindow {
            window,
            has_key: Cell::default(),
            waiting,
            trouble,
            months,
            read,
            tried: Cell::default(),
            known: RefCell::new(concerned(settings)),
            kept: RefCell::default(),
        };
        match Kept::read(&Kept::path()) {
            Ok(kept) => {
                page.kept.replace(kept);
            }
            Err(error) => say(&page.trouble, &error.to_string()),
        }
        page.show_accounts(settings);
        page.show();
        page
    }

    /// Tells which accounts are asked from now on.
    pub fn show_accounts(&self, settings: &Settings) {
        let accounts = settings.accounts_of(Kind::Ovh);
        // Not before the keyring holds the key.
        self.has_key
            .set(accounts.iter().any(|account| account.secret_saved));
        let concerned = concerned(settings);
        if *self.known.borrow() == concerned {
            return;
        }
        self.known.replace(concerned);
        self.tried.set(None);
        {
            let mut kept = self.kept.borrow_mut();
            kept.day = None;
            kept.costs = of_ours(&kept.costs, &containers(settings));
        }
        self.show();
    }

    pub fn open(&self) {
        self.window.present();
    }

    /// Whether the companies are to be asked again: once a day.
    pub fn is_due(&self) -> bool {
        let today = Some(Local::now().date_naive());
        self.has_key.get() && self.kept.borrow().day != today && self.tried.get() != today
    }

    /// What all the storages cost this month and the one before; `None`
    /// when no account tells it, or nothing was counted.
    pub fn two_months(&self) -> Option<[Month; 2]> {
        let kept = self.kept.borrow();
        two_months(&kept.costs, Local::now().date_naive()).filter(|_| self.has_key.get())
    }

    /// False when the answer is waited for already.
    pub fn wait(&self) -> bool {
        if self.waiting.get_visible() {
            return false;
        }
        self.tried.set(Some(Local::now().date_naive()));
        say(&self.trouble, "");
        self.waiting.set_visible(true);
        self.read.set_sensitive(false);
        true
    }

    pub fn tell(&self, told: Result<Vec<Cost>, String>, settings: &Settings) {
        self.waiting.set_visible(false);
        self.read.set_sensitive(true);
        match told {
            Ok(costs) => {
                let kept = Kept {
                    day: Some(Local::now().date_naive()),
                    costs: of_ours(&costs, &containers(settings)),
                };
                if let Err(error) = kept.write(&Kept::path()) {
                    say(&self.trouble, &error.to_string());
                }
                self.kept.replace(kept);
                self.show();
            }
            Err(why) => say(&self.trouble, &why),
        }
    }

    fn empty(&self) {
        while let Some(child) = self.months.first_child() {
            self.months.remove(&child);
        }
    }

    /// One block per month, the latest first, with a line per container.
    fn show(&self) {
        self.empty();
        let kept = self.kept.borrow();
        let costs = &kept.costs;
        if costs.is_empty() {
            if kept.day.is_none() {
                return;
            }
            self.months.append(&left_label(
                &tr("OVH answered, but it counts nothing for the containers rangée uses."),
                None,
            ));
            return;
        }
        for month in costs.chunk_by(|one, next| one.month == next.month).rev() {
            let first = &month[0];
            let mut name = in_letters(first.month);
            if !first.ended {
                name = format!("{name} {}", tr("(so far)"));
            }
            self.months.append(&left_label(&name, Some("heading")));
            let list = gtk::ListBox::new();
            list.set_selection_mode(gtk::SelectionMode::None);
            list.add_css_class("boxed-list");
            for cost in month {
                let container = format!("{} ({})", cost.container, cost.region);
                list.append(&line(&container, &amount(cost.amount, &cost.currency)));
            }
            if month.len() > 1 && month.iter().all(|cost| cost.currency == first.currency) {
                let sum = month.iter().map(|cost| cost.amount).sum();
                list.append(&line(&tr("Total"), &amount(sum, &first.currency)));
            }
            self.months.append(&list);
        }
        self.months.append(&setting_note(&tr(
            "These are the amounts as OVH counts them. They may differ from your invoice, for example by the tax.",
        )));
    }
}

fn line(name: &str, amount: &str) -> gtk::ListBoxRow {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    line.set_margin_top(8);
    line.set_margin_bottom(8);
    line.set_margin_start(12);
    line.set_margin_end(12);
    let name = left_label(name, None);
    name.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    name.set_hexpand(true);
    line.append(&name);
    let amount = left_label(amount, None);
    amount.set_wrap(false);
    line.append(&amount);
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    row.set_child(Some(&line));
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cost(container: &str, region: &str) -> Cost {
        Cost {
            month: NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
            container: container.to_string(),
            region: region.to_string(),
            amount: 1.5,
            currency: "EUR".to_string(),
            ended: true,
        }
    }

    #[test]
    fn the_home_page_tells_all_storages_together_for_two_months() {
        let day = |text: &str| text.parse::<NaiveDate>().unwrap();
        let this_month = Cost {
            month: day("2026-12-01"),
            amount: 1.0,
            ended: false,
            ..cost("photos", "RBX")
        };
        let costs = [cost("photos", "RBX"), cost("copy", "DE"), this_month];
        let [now, before] = two_months(&costs, day("2026-12-30")).unwrap();
        assert_eq!(now.total, Some(amount(1.0, "EUR")));
        assert_eq!(before.total, Some(amount(3.0, "EUR")));
        // Nothing is counted yet on the first day of a year.
        let [now, before] = two_months(&costs, day("2027-01-01")).unwrap();
        assert_eq!(now.total, None);
        assert_eq!(before.total, Some(amount(1.0, "EUR")));
        assert!(two_months(&costs, day("2027-03-01")).is_none());
    }

    #[test]
    fn what_was_told_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rangee").join("costs.json");
        assert_eq!(Kept::read(&path).unwrap(), Kept::default());
        let kept = Kept {
            day: NaiveDate::from_ymd_opt(2026, 12, 30),
            costs: vec![cost("photos", "RBX")],
        };
        kept.write(&path).unwrap();
        assert_eq!(Kept::read(&path).unwrap(), kept);
        fs::write(&path, "{").unwrap();
        assert!(Kept::read(&path).is_err());
    }

    #[test]
    fn only_the_containers_rangee_uses_are_counted() {
        let ours = [("photos".to_string(), "rbx".to_string())];
        let costs = [
            cost("photos", "RBX"),
            cost("photos", "DE"),
            cost("website", "RBX"),
        ];
        assert_eq!(of_ours(&costs, &ours), [cost("photos", "RBX")]);
        let written_otherwise = [cost("photos", "RBX-A")];
        assert_eq!(of_ours(&written_otherwise, &ours), written_otherwise);
    }
}
