//! Where albums shared by a link go: what a place lacks, and what its
//! troubles mean.

use gettextrs::gettext as tr;
use rangee_core::Error;
use rangee_core::web_space::Refusal;

use crate::accounts::{Account, Kind};
use crate::online_backup;
use crate::settings::SharedPlace;

/// What a place lacks for albums to go there, or `None`.
pub fn lacks(place: &SharedPlace) -> Option<String> {
    let site = || tr("Its web address is lacking: type it in the account");
    (place.account.lacks()).or_else(|| (!place.is_named()).then(site))
}

/// What is to be known of a container that also holds the backup.
pub fn versions_kept() -> String {
    tr(
        "Your backup is in this container too, and needs “Versioning” on: what you stop sharing can no longer be seen, but the container keeps it, and you go on paying for it. A second container only for shared albums avoids that.",
    )
}

/// What is left on a server, said so.
pub fn space_said(left: u64) -> String {
    tr("{} left on the server").replace("{}", &gtk::glib::format_size(left))
}

pub fn space_tooltip() -> String {
    tr(
        "As the server says it. Some hosting companies tell what is left on a whole disk that you share with other customers",
    )
}

/// What a trouble with an account that holds files means, and what to do.
pub fn trouble(error: &Error, account: &Account) -> String {
    match error {
        Error::WebSpace(refusal) => match refusal {
            Refusal::NoSite(_) => {
                tr("The address of the website is not one: it begins with https://")
            }
            Refusal::NoServer(_) => tr("The name of the server is not one. Copy it again."),
            Refusal::NoFolder(_) => {
                tr("The folder is not one: type names with “/” between them, and no “..”.")
            }
            Refusal::NotAccepted => tr("You did not accept its server yet: edit its account, and press Save"),
            Refusal::OtherServer(_) => tr(
                "This server is not the one you accepted. Either your hosting company changed its key, or another server answers in its place. Ask the company before you accept it. Your password was not sent.",
            ),
            Refusal::WrongPassword => tr("The server refuses this user or this password."),
            Refusal::WrongKey => tr(
                "The server refuses this user or this key. The company that hosts it is to know the public half of the key: the file whose name ends with “.pub”.",
            ),
            Refusal::KeyLocked => tr(
                "A passphrase protects this key, and the one you gave does not open it.",
            ),
            Refusal::NoKey(file, why) => tr(
                "{} is not a private key that rangée can use. Choose the file whose name does not end with “.pub”.",
            )
            .replace("{}", file)
                + &format!(" ({why})"),
            Refusal::Full => tr("No room is left on the server."),
            Refusal::Closed => tr(
                "The files arrive, but nobody can open them. At OVH, let the user of these keys administer this container.",
            ),
            Refusal::NotShown(site) => tr(
                "The files arrive on the server, but {} does not show them. In the account, check the web address and the two folders: both must be the same place.",
            )
            .replace("{}", site),
            Refusal::Other(why) => format!("{} {why}", tr("The server says:")),
        },
        Error::Unreachable(why) if account.kind != Kind::S3 => format!(
            "{} ({why})",
            tr("The server or the website does not answer. Check their names, and your Internet connection.")
        ),
        _ => online_backup::trouble(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_says_what_its_account_lacks_then_its_website() {
        let mut place = SharedPlace {
            account: Account {
                kind: Kind::Ftps,
                address: "ftp.example.org".to_string(),
                user: "me".to_string(),
                ..Account::default()
            },
        };
        assert!(lacks(&place).unwrap().contains("password"));
        place.account.secret_saved = true;
        assert!(lacks(&place).unwrap().contains("web address"));
        place.account.site = "https://photos.example.org".to_string();
        assert_eq!(lacks(&place), None);
        // The links of a container are its own.
        place.account.kind = Kind::S3;
        place.account.bucket = "shared".to_string();
        place.account.site.clear();
        assert_eq!(lacks(&place), None);
    }
}
