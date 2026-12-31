//! Which photos name a lens that did not take them. A lens without contacts
//! tells the camera nothing: the camera writes the one last chosen in its
//! menu. Only those photos are judged, known by the aperture they lack, on
//! what their faces tell and together with the photos taken along with them.

use crate::xmp::SaidLens;

/// How much a squeezing lens is taken to squeeze when a face is looked at:
/// the usual ratios are close enough to it for their faces to stand apart.
pub const SQUEEZE: f64 = 1.6;
/// The mean of what the faces of a series tell of a squeeze (see
/// [`Look::squeezed`]) above which there is one, and below which there is
/// none. In between nothing is said. Measured on 136 photos, as taken and
/// squeezed by hand.
const SQUEEZED_ABOVE: f64 = 0.0;
const NATURAL_BELOW: f64 = -0.2;
/// The width of a face, and how far from one photos are hardly ever taken,
/// in metres: a lens that would have been nearer is not the one.
const FACE_WIDTH: f64 = 0.14;
const NEAREST: f64 = 0.45;
/// How far faces usually are, to choose among lenses that all could be.
const USUAL_DISTANCE: f64 = 2.0;
/// Photos that name the same lens belong together when they are no further
/// apart than this, in seconds; and whatever they name when nobody could
/// have changed the lens in between.
const SAME_SERIES: i64 = 180;
const TOO_SOON_TO_CHANGE: i64 = 15;

/// What the faces of a photo tell of the lens that took it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Look {
    /// Above zero, the faces look more natural once stretched by
    /// [`SQUEEZE`]; below, as they are. `None` without a face to tell.
    pub squeezed: Option<f64>,
    /// How wide the widest face is on the sensor, in millimetres.
    pub face_on_film: Option<f64>,
}

/// A lens without contacts photos of the drive name.
#[derive(Debug, Clone, PartialEq)]
pub struct KnownLens {
    pub lens: SaidLens,
    /// By how much it squeezes; 1 for one that does not.
    pub ratio: f64,
}

/// A photo as it is judged. They are given by camera, then by time.
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub album: String,
    pub stem: String,
    pub camera: String,
    /// In seconds.
    pub taken_at: i64,
    /// The lens its file names when the camera knew nothing of it; `None`
    /// for a lens that spoke for itself.
    pub unchecked_lens: Option<String>,
    /// The lens the user says it was; empty for none.
    pub said: Option<String>,
    pub look: Look,
}

/// What tells that a photo names the wrong lens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Its faces are squeezed, which its lens does not do.
    Squeezed,
    /// Its faces are not squeezed, which its lens does.
    NotSqueezed,
    /// With its lens, a face would have been too near.
    TooNear,
    /// Photos taken along with it were said to be of another lens.
    Neighbours,
}

/// A photo that probably names the wrong lens.
#[derive(Debug, Clone, PartialEq)]
pub struct Doubt<F = String> {
    pub album: F,
    pub stem: String,
    pub reason: Reason,
    /// The lens it probably was; `None` when none of those known could be.
    pub suggested: Option<SaidLens>,
}

/// What a series of photos tells of the one lens that took them.
struct Told {
    squeezed: Option<bool>,
    /// The widest face, in millimetres on the sensor.
    face: Option<f64>,
}

impl Told {
    fn by(series: &[Shot]) -> Told {
        let faces: Vec<f64> = series
            .iter()
            .filter_map(|shot| shot.look.squeezed)
            .collect();
        let mean = faces.iter().sum::<f64>() / faces.len() as f64;
        Told {
            // Without a face the mean is no number, and neither holds.
            squeezed: match mean {
                mean if mean > SQUEEZED_ABOVE => Some(true),
                mean if mean < NATURAL_BELOW => Some(false),
                _ => None,
            },
            face: series
                .iter()
                .filter_map(|shot| shot.look.face_on_film)
                .max_by(f64::total_cmp),
        }
    }

    /// How far the nearest face was with a lens, in metres.
    fn distance(&self, lens: &KnownLens) -> Option<f64> {
        Some(lens.lens.focal_length()? * FACE_WIDTH / self.face?)
    }

    /// Why it cannot have been this lens.
    fn against(&self, lens: &KnownLens) -> Option<Reason> {
        match (self.squeezed, lens.ratio > 1.0) {
            (Some(true), false) => Some(Reason::Squeezed),
            (Some(false), true) => Some(Reason::NotSqueezed),
            _ => self
                .distance(lens)
                .is_some_and(|distance| distance < NEAREST)
                .then_some(Reason::TooNear),
        }
    }

    /// The lens that suits best.
    fn likeliest<'a>(&self, known: &'a [KnownLens]) -> Option<&'a KnownLens> {
        let far_from_usual = |lens: &KnownLens| {
            self.distance(lens)
                .map_or(f64::MAX, |distance| (distance / USUAL_DISTANCE).ln().abs())
        };
        known
            .iter()
            .filter(|lens| self.against(lens).is_none())
            .min_by(|a, b| far_from_usual(a).total_cmp(&far_from_usual(b)))
    }
}

/// The photos that probably name the wrong lens, in the order given. What
/// the user said of a photo is never doubted.
pub fn doubts(shots: &[Shot], known: &[KnownLens]) -> Vec<Doubt> {
    let together = |before: &Shot, after: &Shot| {
        let apart = after.taken_at - before.taken_at;
        before.camera == after.camera
            && before.unchecked_lens.is_some()
            && after.unchecked_lens.is_some()
            && (apart <= TOO_SOON_TO_CHANGE
                || apart <= SAME_SERIES && before.unchecked_lens == after.unchecked_lens)
    };
    let mut found = Vec::new();
    for series in shots.chunk_by(together) {
        let told = Told::by(series);
        let said = |named: &str| known.iter().find(|lens| lens.lens.name == named);
        for shot in series {
            let (Some(named), None) = (&shot.unchecked_lens, &shot.said) else {
                continue;
            };
            // What was said of the photos that name the same lens. One without
            // any tells nothing of the others.
            let neighbour = series
                .iter()
                .filter(|other| other.unchecked_lens.as_ref() == Some(named))
                .filter_map(|other| other.said.as_deref())
                .find(|said| !said.is_empty());
            let (reason, lens) = match neighbour {
                Some(neighbour) if neighbour == named => continue,
                Some(neighbour) => (Reason::Neighbours, said(neighbour)),
                None => match said(named).and_then(|lens| told.against(lens)) {
                    Some(reason) => (reason, told.likeliest(known)),
                    None => continue,
                },
            };
            found.push(Doubt {
                album: shot.album.clone(),
                stem: shot.stem.clone(),
                reason,
                suggested: lens.map(|lens| lens.lens.clone()),
            });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const NIKON: &str = "Nikon 105-2.5";
    const SAMYANG: &str = "Samyang 12mm f/2";
    const SIRUI: &str = "Sirui 35mm anamorphic 1.6";

    fn known() -> Vec<KnownLens> {
        [
            (NIKON, 105.0, 1.0),
            (SAMYANG, 12.0, 1.0),
            (SIRUI, 35.0, 1.6),
        ]
        .map(|(name, focal, ratio)| KnownLens {
            lens: SaidLens::new(name, Some(focal)),
            ratio,
        })
        .to_vec()
    }

    fn shot(at: i64, lens: &str, squeezed: Option<f64>, face_on_film: Option<f64>) -> Shot {
        Shot {
            album: "album".to_string(),
            stem: format!("at {at}"),
            camera: "camera".to_string(),
            taken_at: at,
            unchecked_lens: (!lens.is_empty()).then(|| lens.to_string()),
            said: None,
            look: Look {
                squeezed,
                face_on_film,
            },
        }
    }

    /// When each photo doubted was taken, why, and the lens proposed.
    fn doubted(shots: &[Shot]) -> Vec<(String, Reason, Option<String>)> {
        doubts(shots, &known())
            .into_iter()
            .map(|doubt| {
                let lens = doubt.suggested.map(|lens| lens.name);
                (doubt.stem, doubt.reason, lens)
            })
            .collect()
    }

    fn one(at: i64, reason: Reason, lens: &str) -> (String, Reason, Option<String>) {
        (format!("at {at}"), reason, Some(lens.to_string()))
    }

    #[test]
    fn a_face_that_fills_the_picture_is_not_of_a_very_wide_lens() {
        let near = shot(0, SAMYANG, Some(-0.4), Some(6.0));
        assert_eq!(
            doubted(std::slice::from_ref(&near)),
            [one(0, Reason::TooNear, NIKON)]
        );
        // The same face is as it should be with the long lens, and a small
        // one with the wide lens.
        assert!(doubted(&[shot(0, NIKON, Some(-0.4), Some(6.0))]).is_empty());
        assert!(doubted(&[shot(0, SAMYANG, Some(-0.4), Some(1.5))]).is_empty());
    }

    #[test]
    fn squeezed_faces_are_of_the_lens_that_squeezes_and_no_other() {
        assert_eq!(
            doubted(&[shot(0, NIKON, Some(0.2), Some(2.0))]),
            [one(0, Reason::Squeezed, SIRUI)]
        );
        assert!(doubted(&[shot(0, SIRUI, Some(0.2), Some(1.0))]).is_empty());
        assert_eq!(
            doubted(&[shot(0, SIRUI, Some(-0.4), Some(6.0))]),
            [one(0, Reason::NotSqueezed, NIKON)]
        );
        // Neither one nor the other: nothing is said.
        assert!(doubted(&[shot(0, NIKON, Some(-0.1), Some(2.0))]).is_empty());
    }

    #[test]
    fn photos_taken_together_are_judged_together() {
        // The second shows no face; the third names another lens, too soon
        // after for it to have been changed.
        let series = [
            shot(0, NIKON, Some(0.2), None),
            shot(100, NIKON, None, None),
            shot(108, SAMYANG, Some(-0.05), None),
            // Long after, and nothing tells.
            shot(1000, NIKON, None, None),
        ];
        assert_eq!(
            doubted(&series),
            [0, 100, 108].map(|at| one(at, Reason::Squeezed, SIRUI))
        );
        // A lens that speaks for itself was put on in between.
        let changed = [
            shot(0, NIKON, Some(0.2), None),
            shot(60, "", None, None),
            shot(100, NIKON, None, None),
        ];
        assert_eq!(doubted(&changed), [one(0, Reason::Squeezed, SIRUI)]);
    }

    #[test]
    fn what_the_user_says_of_a_photo_stands_for_those_beside_it() {
        let mut series = [shot(0, SAMYANG, None, None), shot(20, SAMYANG, None, None)];
        series[0].said = Some(NIKON.to_string());
        assert_eq!(doubted(&series), [one(20, Reason::Neighbours, NIKON)]);

        // The camera was right, says the user: no doubt is left.
        let mut series = [
            shot(0, SAMYANG, Some(-0.4), Some(6.0)),
            shot(20, SAMYANG, Some(-0.4), Some(6.0)),
        ];
        series[0].said = Some(SAMYANG.to_string());
        assert!(doubted(&series).is_empty());
    }
}
