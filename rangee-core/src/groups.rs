//! Sorts the files of a source into what they show: one group per event,
//! which is what was shot at one place without a long pause.

use std::collections::{BTreeMap, HashMap};

use chrono::{NaiveDate, TimeDelta};

use crate::names::split_extension;
use crate::scan::SourceFile;

/// Photos taken no further apart than this are at the same place.
pub const SAME_PLACE_KM: f64 = 1.0;

/// At one place, an event goes on as long as no more than this passes
/// without a photo there.
pub const LONGEST_PAUSE: TimeDelta = TimeDelta::hours(24);

/// The same for files that do not say where they were taken, and how far in
/// time such a file may be from the photo whose event it joins. Shorter,
/// since nothing tells that the place is still the same.
pub const LONGEST_PAUSE_NOWHERE: TimeDelta = TimeDelta::hours(6);

const EARTH_RADIUS_KM: f64 = 6371.0;

/// The files of one event: taken one after the other at one place.
#[derive(Debug, Clone)]
pub struct ShootingGroup {
    /// The day of its first file. An event may end on a later day.
    pub day: NaiveDate,
    /// Where: the position of the group's first photo, as latitude and
    /// longitude in degrees. `None` when its files do not say where.
    pub position: Option<(f64, f64)>,
    /// In the order they were taken.
    pub files: Vec<SourceFile>,
}

/// One group per event, in the order the events began.
///
/// An event is what was shot at one place without a pause longer than
/// [`LONGEST_PAUSE`]: midnight does not end it. A file that does not say
/// where it was taken, such as a video, goes with the photo taken closest to
/// it in time. Those further than [`LONGEST_PAUSE_NOWHERE`] from any photo
/// that says where make events of their own, ended by a pause of that length.
pub fn group_by_event(files: &[SourceFile]) -> Vec<ShootingGroup> {
    let mut files: Vec<&SourceFile> = files.iter().collect();
    files.sort_by(|a, b| (a.taken_at, &a.name).cmp(&(b.taken_at, &b.name)));
    let mut places: Vec<((f64, f64), Vec<&SourceFile>)> = Vec::new();
    for file in &files {
        let Some(position) = file.position else {
            continue;
        };
        // The latest first: of two events at one place, the one going on.
        let going_on = places.iter_mut().rev().find(|(centre, members)| {
            distance_km(*centre, position) <= SAME_PLACE_KM
                && members
                    .last()
                    .is_some_and(|last| file.taken_at - last.taken_at <= LONGEST_PAUSE)
        });
        match going_on {
            Some((_, members)) => members.push(file),
            None => places.push((position, vec![file])),
        }
    }
    // Looked up before any is added, so that a file without a position
    // follows a photo and not another file like itself.
    let followed: Vec<Option<usize>> = files
        .iter()
        .filter(|file| file.position.is_none())
        .map(|file| {
            let apart = |other: &&SourceFile| (other.taken_at - file.taken_at).abs();
            places
                .iter()
                .enumerate()
                .filter_map(|(index, (_, members))| Some((members.iter().map(apart).min()?, index)))
                .min()
                .filter(|(apart, _)| *apart <= LONGEST_PAUSE_NOWHERE)
                .map(|(_, index)| index)
        })
        .collect();
    let mut nowhere: Vec<Vec<&SourceFile>> = Vec::new();
    for (file, place) in files
        .iter()
        .filter(|file| file.position.is_none())
        .zip(followed)
    {
        match place {
            Some(place) => places[place].1.push(file),
            None => match nowhere.last_mut().filter(|members| {
                members
                    .last()
                    .is_some_and(|last| file.taken_at - last.taken_at <= LONGEST_PAUSE_NOWHERE)
            }) {
                Some(members) => members.push(file),
                None => nowhere.push(vec![file]),
            },
        }
    }
    let located = places
        .into_iter()
        .map(|(position, members)| (Some(position), members));
    let mut groups: Vec<ShootingGroup> = located
        .chain(nowhere.into_iter().map(|members| (None, members)))
        .map(|(position, mut members)| {
            members.sort_by(|a, b| (a.taken_at, &a.name).cmp(&(b.taken_at, &b.name)));
            ShootingGroup {
                day: members[0].taken_at.date(),
                position,
                files: members.into_iter().cloned().collect(),
            }
        })
        .collect();
    groups.sort_by(|a, b| {
        (a.files[0].taken_at, &a.files[0].name).cmp(&(b.files[0].taken_at, &b.files[0].name))
    });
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
    // Both hold the first of the files that would do, and are looked up
    // rather than gone through: a card holds thousands of files.
    let mut of_photo = HashMap::new();
    let mut by_time = BTreeMap::new();
    for (index, file) in files.iter().enumerate() {
        let Some(position) = file.position else {
            continue;
        };
        of_photo.entry(photo(file)).or_insert(position);
        if file.dated {
            by_time.entry(file.taken_at).or_insert((index, position));
        }
    }
    let mut borrowed = 0;
    for file in files.iter_mut().filter(|file| file.position.is_none()) {
        if let Some(position) = of_photo.get(&photo(file)) {
            file.position = Some(*position);
            continue;
        }
        if !file.dated {
            continue;
        }
        let before = by_time.range(..=file.taken_at).next_back();
        let after = by_time.range(file.taken_at..).next();
        let nearest = before
            .into_iter()
            .chain(after)
            .map(|(taken_at, (index, position))| {
                ((*taken_at - file.taken_at).abs(), *index, *position)
            })
            .filter(|(apart, ..)| *apart <= longest)
            .min_by_key(|(apart, index, _)| (*apart, *index));
        if let Some((_, _, position)) = nearest {
            file.position = Some(position);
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
            sha256: None,
        }
    }

    fn whereabouts(files: &[SourceFile]) -> Vec<(Option<(f64, f64)>, bool)> {
        files
            .iter()
            .map(|file| (file.position, file.position_borrowed))
            .collect()
    }

    /// Goes through every file for each, which is plain and far too slow.
    fn borrowed_the_plain_way(files: &[SourceFile], longest: TimeDelta) -> Vec<SourceFile> {
        let located: Vec<&SourceFile> = files.iter().filter(|f| f.position.is_some()).collect();
        let mut wanted = files.to_vec();
        for file in wanted.iter_mut().filter(|file| file.position.is_none()) {
            let stem = |file: &SourceFile| split_extension(&file.name).0.to_lowercase();
            if let Some(same) = located.iter().find(|other| stem(other) == stem(file)) {
                file.position = same.position;
                continue;
            }
            let apart = |other: &&&SourceFile| (other.taken_at - file.taken_at).abs();
            let nearest = located
                .iter()
                .filter(|other| file.dated && other.dated && apart(other) <= longest)
                .min_by_key(apart);
            file.position_borrowed = nearest.is_some();
            file.position = nearest.and_then(|other| other.position);
        }
        wanted
    }

    #[test]
    fn looking_positions_up_gives_what_comparing_every_file_gives() {
        // Numbers without order, the same at each run.
        let mut number = 7u64;
        let mut draw = |below: u64| {
            number = number
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (number >> 33) % below
        };
        for _ in 0..40 {
            let mut files: Vec<SourceFile> = (0..60)
                .map(|n| {
                    // Few minutes, so that many are as near as one another.
                    let when = format!("2026-08-12 {:02}:{:02}", 8 + draw(4), draw(6) * 10);
                    let extension = ["JPG", "RAF"][draw(2) as usize];
                    let position = (draw(3) == 0).then_some((n as f64, 1.0));
                    let mut file =
                        file(&format!("DSCF{:04}.{extension}", draw(50)), &when, position);
                    file.dated = draw(8) != 0;
                    file.path = PathBuf::from("DCIM").join(&file.name);
                    file
                })
                .collect();
            let longest = TimeDelta::minutes(20);
            let wanted = borrowed_the_plain_way(&files, longest);
            let count = wanted.iter().filter(|file| file.position_borrowed).count();
            assert_eq!(borrow_positions(&mut files, longest), count);
            assert_eq!(whereabouts(&files), whereabouts(&wanted));
        }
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
    fn a_day_in_two_places_gives_two_groups() {
        let files = [
            file("3.JPG", "2026-06-22 18:00", Some(PARIS)),
            file("1.JPG", "2026-06-22 09:00", Some(GRENOBLE)),
            file("2.JPG", "2026-06-22 09:30", Some(GRENOBLE_NEARBY)),
        ];

        let groups = group_by_event(&files);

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
            ]
        );
    }

    #[test]
    fn midnight_does_not_cut_an_event_in_two() {
        let files = [
            file("1.JPG", "2026-12-19 21:40", Some(PARIS)),
            file("2.JPG", "2026-12-19 23:58", Some(PARIS)),
            file("3.MP4", "2026-12-20 00:01", None),
            file("4.JPG", "2026-12-20 00:19", Some(PARIS)),
        ];

        let groups = group_by_event(&files);

        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].day.to_string(), "2026-12-19");
        assert_eq!(names(&groups[0]), ["1.JPG", "2.JPG", "3.MP4", "4.JPG"]);
    }

    #[test]
    fn a_place_come_back_to_is_one_event_until_a_day_passes_without_a_photo() {
        let files = [
            file("1.JPG", "2026-06-22 09:00", Some(PARIS)),
            file("2.JPG", "2026-06-22 12:00", Some(GRENOBLE)),
            file("3.JPG", "2026-06-23 09:00", Some(PARIS)),
            file("4.JPG", "2026-06-24 09:01", Some(PARIS)),
        ];

        let groups = group_by_event(&files);

        let found: Vec<_> = groups.iter().map(names).collect();
        assert_eq!(
            found,
            [vec!["1.JPG", "3.JPG"], vec!["2.JPG"], vec!["4.JPG"]]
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

        let groups = group_by_event(&files);

        assert_eq!(groups.len(), 2);
        assert_eq!(names(&groups[0]), ["1.JPG", "2.MOV"]);
        assert_eq!(names(&groups[1]), ["3.MOV", "4.JPG"]);
    }

    #[test]
    fn files_that_say_nothing_of_where_are_cut_by_six_hours_without_one() {
        let files = [
            file("0.JPG", "2026-06-22 14:59", None),
            file("1.JPG", "2026-06-22 21:00", None),
            file("2.JPG", "2026-06-23 02:30", None),
            file("3.JPG", "2026-06-23 08:31", None),
            file("4.JPG", "2026-06-23 12:00", Some(PARIS)),
        ];

        let groups = group_by_event(&files);

        let found: Vec<_> = groups
            .iter()
            .map(|group| (group.day.to_string(), group.position, names(group)))
            .collect();
        assert_eq!(
            found,
            [
                ("2026-06-22".to_string(), None, vec!["0.JPG"]),
                ("2026-06-22".to_string(), None, vec!["1.JPG", "2.JPG"]),
                (
                    "2026-06-23".to_string(),
                    Some(PARIS),
                    vec!["3.JPG", "4.JPG"]
                ),
            ]
        );
    }
}
