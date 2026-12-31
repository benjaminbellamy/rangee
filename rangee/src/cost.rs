//! What a backup online costs in a month, about.

use gettextrs::gettext as tr;
use gtk::glib::format_size;
use rangee_core::backup::StorageClass;

use crate::albums_page::AlbumRow;
use crate::settings::Storage;

/// A month, in hours, as OVH charges by the hour.
const HOURS: f64 = 730.0;
const GIB: f64 = (1u64 << 30) as f64;

/// The regions of OVH made of three data centres, which have prices of their
/// own.
const THREE_CENTRES: [&str; 2] = ["eu-west-par", "eu-south-mil"];

/// What OVH asks for a GiB kept for an hour, in euros, without tax: its
/// public catalogue read on 2026-12-27
/// (<https://eu.api.ovh.com/1.0/order/catalog/public/cloud?ovhSubsidiary=FR>).
fn at_ovh(class: StorageClass, three_centres: bool) -> f64 {
    match (class, three_centres) {
        (StorageClass::Standard, false) => 9.72e-6,
        (StorageClass::Standard, true) => 19.17e-6,
        (StorageClass::InfrequentAccess, false) => 5.48e-6,
        (StorageClass::InfrequentAccess, true) => 13.01e-6,
        (StorageClass::ActiveArchive, _) => 6.17e-6,
    }
}

/// The region of OVH behind an endpoint; `None` when it is not of OVH.
pub fn ovh_region(endpoint: &str) -> Option<&str> {
    endpoint
        .strip_prefix("https://s3.")?
        .strip_suffix(".io.cloud.ovh.net")
}

/// The price of a GiB for a month that needs not be typed, in euros.
pub fn known_price(storage: &Storage) -> Option<f64> {
    let region = ovh_region(&storage.account.address)?;
    let three_centres = THREE_CENTRES.contains(&region);
    Some(at_ovh(storage.class, three_centres) * HOURS)
}

/// The price typed, with a point or a comma; `None` when it is not one.
pub fn read_price(typed: &str) -> Option<f64> {
    let price: f64 = typed.trim().replace(',', ".").parse().ok()?;
    (price.is_finite() && price >= 0.0).then_some(price)
}

/// What this many bytes cost in a month on a storage, in euros.
pub fn a_month(storage: &Storage, bytes: u64) -> Option<f64> {
    let price = read_price(&storage.price).or_else(|| known_price(storage))?;
    Some(bytes as f64 / GIB * price)
}

/// How much of an album is paid for on a storage: all of it when it goes
/// there, or else what is still there.
pub fn paid_for(storage: &Storage, album: &AlbumRow) -> u64 {
    let (photos, there) = (album.sum.photos as u64, album.there(storage.id) as u64);
    if storage.receives && storage.sends.wants(album.sum.name.as_deref()) {
        album.sum.bytes
    } else {
        // Its photos are taken to weigh the same.
        (album.sum.bytes * there.min(photos))
            .checked_div(photos)
            .unwrap_or(0)
    }
}

/// A number written as GLib writes the sizes, with a comma where the
/// language has one.
pub fn number(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    if format_size(1_500_000).contains(',') {
        text.replace('.', ",")
    } else {
        text
    }
}

/// What is under the pointer wherever a cost is shown.
pub fn how() -> String {
    tr(
        "An estimate, without tax for the prices of OVH: the size of the photos and the price of 1 GiB for a month, once all are sent. Getting photos back and older versions are not counted",
    )
}

/// An amount of euros for a month.
pub fn told(euros: f64) -> String {
    if euros > 0.0 && euros < 0.01 {
        tr("less than {} € a month").replace("{}", &number(0.01, 2))
    } else {
        tr("about {} € a month").replace("{}", &number(euros, 2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::Account;
    use rangee_core::backup::Albums;
    use rangee_core::tally::AlbumSum;

    fn at(address: &str, class: StorageClass) -> Storage {
        Storage {
            id: 1,
            account: Account {
                address: address.to_string(),
                bucket: "photos".to_string(),
                ..Account::default()
            },
            receives: true,
            class,
            ..Storage::default()
        }
    }

    #[test]
    fn a_price_is_known_at_ovh_and_typed_elsewhere() {
        let ovh = at("https://s3.rbx.io.cloud.ovh.net", StorageClass::Standard);
        let gib = 1 << 30;
        assert_eq!(number(a_month(&ovh, 1000 * gib).unwrap(), 2), "7.10");
        let paris = at(
            "https://s3.eu-west-par.io.cloud.ovh.net",
            StorageClass::Standard,
        );
        assert_eq!(number(a_month(&paris, 1000 * gib).unwrap(), 2), "13.99");
        let seldom = at(
            "https://s3.rbx.io.cloud.ovh.net",
            StorageClass::InfrequentAccess,
        );
        assert_eq!(number(a_month(&seldom, 1000 * gib).unwrap(), 2), "4.00");
        let mut other = at("https://s3.example", StorageClass::Standard);
        assert_eq!(a_month(&other, gib), None);
        other.price = "0,02".to_string();
        assert_eq!(a_month(&other, 100 * gib), Some(2.0));
        // What is typed goes before what is known.
        let typed = Storage {
            price: "1".to_string(),
            ..ovh
        };
        assert_eq!(a_month(&typed, gib), Some(1.0));
        assert_eq!(read_price("cheap"), None);
        assert_eq!(read_price("-1"), None);
    }

    #[test]
    fn an_album_is_paid_for_as_it_goes_there_or_for_what_is_left_there() {
        let mut storage = at("https://s3.example", StorageClass::Standard);
        let album = AlbumRow {
            sum: AlbumSum {
                name: Some("Lunch".to_string()),
                photos: 4,
                bytes: 1000,
                ..AlbumSum::default()
            },
            there: vec![(1, 1)],
            drive: None,
            on_first: true,
            away: None,
        };
        assert_eq!(paid_for(&storage, &album), 250);
        storage.sends = Albums::only("Lunch");
        assert_eq!(paid_for(&storage, &album), 1000);
        // Another one fills it: only what arrived.
        storage.receives = false;
        assert_eq!(paid_for(&storage, &album), 250);
        assert_eq!(
            paid_for(
                &storage,
                &AlbumRow {
                    sum: AlbumSum::default(),
                    there: vec![],
                    drive: None,
                    on_first: true,
                    away: None,
                }
            ),
            0
        );
    }

    #[test]
    fn small_amounts_are_not_told_as_nothing() {
        assert_eq!(told(0.0), "about 0.00 € a month");
        assert_eq!(told(0.004), "less than 0.01 € a month");
        assert_eq!(told(1.234), "about 1.23 € a month");
    }
}
