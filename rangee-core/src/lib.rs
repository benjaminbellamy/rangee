//! Core of rangée: scanning cards, verified copy, album and library databases,
//! verification. No user interface code lives here.

mod ahead;
pub mod album_memory;
pub mod albums;
pub mod alike;
pub mod asked;
pub mod assistant;
pub mod backup;
pub mod billing;
mod brought_home;
pub mod card_cleanup;
pub mod choose;
pub mod commons;
pub mod commons_fields;
pub mod copy;
pub mod describe;
pub mod detailed_map;
pub mod device;
pub mod disk;
mod download;
pub mod drives;
pub mod elsewhere;
pub mod error;
pub mod faces;
pub mod film;
pub mod filter;
pub mod folder_db;
pub mod glance;
pub mod gone;
pub mod groups;
pub mod hash;
pub mod health;
pub mod heif;
mod hidden;
pub mod identity;
pub mod image_copy;
pub mod immich;
pub mod import;
pub mod in_use;
pub mod kept_albums;
pub mod keyword_list;
pub mod keyword_tree;
pub mod leave;
pub mod lens_check;
pub mod lens_ratio;
pub mod library_db;
pub mod link;
pub mod link_change;
mod link_map;
mod link_page;
pub mod lock;
pub mod marks;
pub mod memories;
pub mod metadata;
pub mod mosaic;
pub mod moving;
pub mod music;
pub mod names;
pub mod news;
pub mod ollama;
pub mod other_library;
pub mod people;
pub mod photo_challenge;
pub mod pixelfed;
pub mod places;
pub mod platform;
pub mod publish;
pub mod quality;
pub mod queue;
pub mod reports;
pub mod rights;
pub mod s3;
pub mod scan;
pub mod script;
pub mod script_help;
pub mod sealed;
pub mod search;
pub mod sign_in;
pub mod speed;
pub mod store;
pub mod sync;
pub mod synced;
pub mod taken;
pub mod tally;
pub mod thumbs;
pub mod towns;
pub mod traced;
pub mod verify;
pub mod web_space;
pub mod written;
pub mod xmp;

pub use error::{Error, Result};

/// Timestamps written by rangée are UTC in this format, so they sort as text.
pub(crate) const TIMESTAMP_FORMAT: &str = "%Y-%m-%dT%H:%M:%SZ";

pub fn now_utc() -> String {
    chrono::Utc::now().format(TIMESTAMP_FORMAT).to_string()
}
