//! Sorts the files of a source into what they show: one group per shooting
//! day and place.

use std::collections::BTreeMap;

use chrono::{NaiveDate, TimeDelta};

use crate::names::split_extension;
use crate::scan::SourceFile;

/// Photos taken on the same day no further apart than this are one group.
pub const SAME_PLACE_KM: f64 = 1.0;

const EARTH_RADIUS_KM: f64 = 6371.0;

/// The files of one day taken at one place.
#[derive(Debug, Clone)]
pub struct ShootingGroup {
    pub day: NaiveDate,
    /// Where: the position of the group's first photo, as latitude and
    /// longitude in degrees. `None` when no file of the day says where.
    pub position: Option<(f64, f64)>,
    /// In the order they were taken.
    pub files: Vec<SourceFile>,
}

/// One group per day and place, by day, then by the time each place was
/// first shot at.
///
/// A file that does not say where it was taken, such as a video, goes with
/// the photo of that day taken closest to it in time.
pub fn group_by_day_and_place(files: &[SourceFile]) -> Vec<ShootingGroup> {
    let mut by_day: BTreeMap<NaiveDate, Vec<&SourceFile>> = BTreeMap::new();
    for file in files {
        by_day.entry(file.taken_at.date()).or_default().push(file);
    }
    let mut groups = Vec::new();
    for (day, mut files) in by_day {
        files.sort_by(|a, b| (a.taken_at, &a.name).cmp(&(b.taken_at, &b.name)));
        let mut places: Vec<((f64, f64), Vec<&SourceFile>)> = Vec::new();
        for file in &files {
            let Some(position) = file.position else {
                continue;
            };
            match places
                .iter_mut()
                .find(|(centre, _)| distance_km(*centre, position) <= SAME_PLACE_KM)
            {
                Some((_, members)) => members.push(file),
                None => places.push((position, vec![file])),
            }
        }
        if places.is_empty() {
            groups.push(ShootingGroup {
                day,
                position: None,
                files: files.into_iter().cloned().collect(),
            });
            continue;
        }
        // Looked up before any is added, so that a file without a position
        // follows a photo and not another file like itself.
        let followed: Vec<usize> = files
            .iter()
            .filter(|file| file.position.is_none())
            .map(|file| {
                let apart = |other: &&SourceFile| (other.taken_at - file.taken_at).abs();
                let nearest =
                    |(_, members): &((f64, f64), Vec<&SourceFile>)| members.iter().map(apart).min();
                (0..places.len())
                    .min_by_key(|&index| nearest(&places[index]))
                    .expect("there is at least one place")
            })
            .collect();
        for (file, place) in files
            .iter()
            .filter(|file| file.position.is_none())
            .zip(followed)
        {
            places[place].1.push(file);
        }
        for (position, mut members) in places {
            members.sort_by(|a, b| (a.taken_at, &a.name).cmp(&(b.taken_at, &b.name)));
            groups.push(ShootingGroup {
                day,
                position: Some(position),
                files: members.into_iter().cloned().collect(),
            });
        }
    }
    groups
}

/// Gives each photo that does not say where it was taken the position of
/// the photo taken closest to it in time, if that one was taken no more than
/// `longest` before or after, and marks that position as borrowed. Returns
/// how many files were given one.
///
/// Only files that carry their own shooting time take part: the time a file
/// was last modified says too little. The files of one photo (a raw file and
/// its JPEG) share the position either says, which is not borrowing.
pub fn borrow_positions(files: &mut [SourceFile], longest: TimeDelta) -> usize {
    let photo = |file: &SourceFile| {
        (
            file.path.parent().map(|dir| dir.to_path_buf()),
            split_extension(&file.name).0.to_lowercase(),
        )
    };
    // Read before any is given, so that no file borrows a borrowed position.
    let located: Vec<_> = files
        .iter()
        .filter(|file| file.position.is_some())
        .map(|file| (photo(file), file.dated, file.taken_at, file.position))
        .collect();
    let mut borrowed = 0;
    for file in files.iter_mut().filter(|file| file.position.is_none()) {
        let same_photo = photo(file);
        if let Some((_, _, _, position)) = located.iter().find(|(other, ..)| *other == same_photo) {
            file.position = *position;
            continue;
        }
        if !file.dated {
            continue;
        }
        let apart = |taken_at: &chrono::NaiveDateTime| (*taken_at - file.taken_at).abs();
        if let Some((_, _, _, position)) = located
            .iter()
            .filter(|(_, dated, taken_at, _)| *dated && apart(taken_at) <= longest)
            .min_by_key(|(_, _, taken_at, _)| apart(taken_at))
        {
            file.position = *position;
            file.position_borrowed = true;
            borrowed += 1;
        }
    }
    borrowed
}

/// Distance between two positions on the globe, each given as latitude and
/// longitude in degrees.
pub fn distance_km(from: (f64, f64), to: (f64, f64)) -> f64 {
    let (latitude_1, latitude_2) = (from.0.to_radians(), to.0.to_radians());
    let half_latitude = (latitude_2 - latitude_1) / 2.0;
    let half_longitude = (to.1 - from.1).to_radians() / 2.0;
    let a = half_latitude.sin().powi(2)
        + latitude_1.cos() * latitude_2.cos() * half_longitude.sin().powi(2);
    2.0 * EARTH_RADIUS_KM * a.sqrt().asin()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::SystemTime;

    use chrono::NaiveDateTime;

    use super::*;
    use crate::scan::Kind;

    const GRENOBLE: (f64, f64) = (45.1494, 5.7187);
    /// A few hundred metres from `GRENOBLE`.
    const GRENOBLE_NEARBY: (f64, f64) = (45.1520, 5.7200);
    const PARIS: (f64, f64) = (48.8680, 2.3478);

    fn file(name: &str, taken_at: &str, position: Option<(f64, f64)>) -> SourceFile {
        SourceFile {
            path: PathBuf::from(name),
            name: name.to_string(),
            size: 1,
            modified: SystemTime::UNIX_EPOCH,
            kind: Kind::of(name),
            taken_at: NaiveDateTime::parse_from_str(taken_at, "%Y-%m-%d %H:%M").unwrap(),
            dated: true,
            position,
            position_borrowed: false,
        }
    }

    fn whereabouts(files: &[SourceFile]) -> Vec<(Option<(f64, f64)>, bool)> {
        files
            .iter()
            .map(|file| (file.position, file.position_borrowed))
            .collect()
    }

    #[test]
    fn a_photo_without_a_position_borrows_the_one_of_the_nearest_in_time() {
        let mut files = vec![
            file("DSCF0001.JPG", "2026-08-12 10:00", Some(GRENOBLE)),
            // Twenty minutes after Grenoble, forty before Paris.
            file("DSCF0002.JPG", "2026-08-12 10:20", None),
            file("DSCF0003.JPG", "2026-08-12 11:00", Some(PARIS)),
            // Exactly an hour after Paris: still close enough.
            file("DSCF0004.JPG", "2026-08-12 12:00", None),
            // A minute more: too far from any.
            file("DSCF0005.JPG", "2026-08-12 12:01", None),
        ];

        assert_eq!(borrow_positions(&mut files, TimeDelta::minutes(60)), 2);

        assert_eq!(
            whereabouts(&files),
            [
                (Some(GRENOBLE), false),
                (Some(GRENOBLE), true),
                (Some(PARIS), false),
                (Some(PARIS), true),
                (None, false),
            ]
        );
    }

    #[test]
    fn a_borrowed_position_is_not_borrowed_again() {
        let mut files = vec![
            file("DSCF0001.JPG", "2026-08-12 10:00", Some(GRENOBLE)),
            file("DSCF0002.JPG", "2026-08-12 10:50", None),
            // Fifty minutes from a photo that borrowed, a hundred from one
            // that knows.
            file("DSCF0003.JPG", "2026-08-12 11:40", None),
        ];

        assert_eq!(borrow_positions(&mut files, TimeDelta::minutes(60)), 1);

        assert_eq!(files[1].position, Some(GRENOBLE));
        assert_eq!(files[2].position, None);
    }

    #[test]
    fn the_files_of_one_photo_share_its_position_without_borrowing() {
        let mut files = vec![
            file("DSCF0001.JPG", "2026-08-12 10:00", Some(GRENOBLE)),
            file("DSCF0001.RAF", "2026-08-12 10:00", None),
            file("DSCF0002.JPG", "2026-08-12 10:00", Some(PARIS)),
        ];

        assert_eq!(borrow_positions(&mut files, TimeDelta::minutes(60)), 0);

        assert_eq!(whereabouts(&files)[1], (Some(GRENOBLE), false));
    }

    #[test]
    fn a_file_without_its_own_shooting_time_neither_borrows_nor_lends() {
        let mut undated = file("DSCF0002.MP4", "2026-08-12 10:01", None);
        undated.dated = false;
        let mut lender = file("DSCF0003.JPG", "2026-08-12 15:00", Some(PARIS));
        lender.dated = false;
        let mut files = vec![
            file("DSCF0001.JPG", "2026-08-12 10:00", Some(GRENOBLE)),
            undated,
            lender,
            file("DSCF0004.JPG", "2026-08-12 15:01", None),
        ];

        assert_eq!(borrow_positions(&mut files, TimeDelta::minutes(60)), 0);

        assert_eq!(files[1].position, None);
        assert_eq!(files[3].position, None);
    }

    fn names(group: &ShootingGroup) -> Vec<&str> {
        group.files.iter().map(|file| file.name.as_str()).collect()
    }

    #[test]
    fn distances_are_those_of_the_globe() {
        let paris_to_grenoble = distance_km(PARIS, GRENOBLE);
        assert!(
            (480.0..490.0).contains(&paris_to_grenoble),
            "{paris_to_grenoble}"
        );
        assert!(distance_km(GRENOBLE, GRENOBLE_NEARBY) < SAME_PLACE_KM);
        assert_eq!(distance_km(PARIS, PARIS), 0.0);
    }

    #[test]
    fn a_day_in_two_places_gives_two_groups_and_a_place_on_two_days_too() {
        let files = [
            file("3.JPG", "2026-06-22 18:00", Some(PARIS)),
            file("1.JPG", "2026-06-22 09:00", Some(GRENOBLE)),
            file("2.JPG", "2026-06-22 09:30", Some(GRENOBLE_NEARBY)),
            file("4.JPG", "2026-06-23 10:00", Some(PARIS)),
        ];

        let groups = group_by_day_and_place(&files);

        let found: Vec<_> = groups
            .iter()
            .map(|group| (group.day.to_string(), group.position, names(group)))
            .collect();
        assert_eq!(
            found,
            [
                (
                    "2026-06-22".to_string(),
                    Some(GRENOBLE),
                    vec!["1.JPG", "2.JPG"]
                ),
                ("2026-06-22".to_string(), Some(PARIS), vec!["3.JPG"]),
                ("2026-06-23".to_string(), Some(PARIS), vec!["4.JPG"]),
            ]
        );
    }

    #[test]
    fn a_file_without_a_position_follows_the_photo_closest_in_time() {
        let files = [
            file("1.JPG", "2026-06-22 09:00", Some(GRENOBLE)),
            file("2.MOV", "2026-06-22 09:10", None),
            file("3.MOV", "2026-06-22 17:00", None),
            file("4.JPG", "2026-06-22 18:00", Some(PARIS)),
        ];

        let groups = group_by_day_and_place(&files);

        assert_eq!(groups.len(), 2);
        assert_eq!(names(&groups[0]), ["1.JPG", "2.MOV"]);
        assert_eq!(names(&groups[1]), ["3.MOV", "4.JPG"]);
    }

    #[test]
    fn a_day_that_says_nothing_of_where_is_one_group() {
        let files = [
            file("1.JPG", "2026-06-22 09:00", None),
            file("2.JPG", "2026-06-22 18:00", None),
        ];

        let groups = group_by_day_and_place(&files);

        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].position, None);
        assert_eq!(names(&groups[0]), ["1.JPG", "2.JPG"]);
    }
}
