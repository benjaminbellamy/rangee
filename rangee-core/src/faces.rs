//! What rangée measures of the main face of a photo: how sharp its eyes
//! are, how open, and how wide its smile; and what tells each clear face
//! of a photo from those of other people. Faces and 478 points of each
//! are found by two models of Google's MediaPipe, and told apart by
//! OpenCV's SFace, all compiled into the program and run on this computer
//! (see `models/README.md`).

use tract_onnx::prelude::InferenceModelExt;
use tract_tflite::prelude::*;

use crate::heif::Pixels;
use crate::lens_check::{self, Look};

static DETECTOR: &[u8] = include_bytes!("../models/face_detector.tflite");
static LANDMARKS: &[u8] = include_bytes!("../models/face_landmarks_detector.tflite");
static RECOGNISER: &[u8] = include_bytes!("../models/face_recognition_sface_2021dec.onnx");

/// The side of the picture each model looks at, in pixels.
const DETECTOR_SIDE: usize = 128;
const LANDMARKS_SIDE: usize = 256;
/// The detector answers for squares laid over its picture: 2 for each cell
/// of a grid of 16 by 16, then 6 for each cell of a grid of 8 by 8.
const DETECTOR_GRIDS: [(usize, usize); 2] = [(16, 2), (8, 6)];
/// For each square: the centre, width and height of a face, then six
/// points of it, the two eyes first.
const DETECTOR_VALUES: usize = 16;
/// The parts of a picture the detector is shown after the whole of it:
/// squares as long as its shorter side divided by each of these.
const PARTS: [f32; 2] = [1.0, 2.0];
/// How many of the faces found are looked at, from the largest.
const MOST_FACES: usize = 16;
/// The side of the picture of a face the third model looks at, and where
/// in it it expects the eyes, the tip of the nose and the corners of the
/// mouth, in pixels.
const RECOGNISER_SIDE: usize = 112;
const RECOGNISER_PLACES: [(f32, f32); 5] = [
    (38.2946, 51.6963),
    (73.5318, 51.5014),
    (56.0252, 71.7366),
    (41.5493, 92.3655),
    (70.7299, 92.2041),
];
/// The tip of the nose among the points of a face.
const NOSE: usize = 1;
/// How many numbers tell a face from those of other people.
pub const SIGNATURE_LENGTH: usize = 128;
/// A face is clear enough to tell whose it is when it is at least this
/// wide, as a part of the longer side of the picture, and its eyes hold
/// at least this much detail: smaller or more blurred, faces of different
/// people are taken for one another, and things are taken for faces.
const SMALLEST_CLEAR_FACE: f64 = 0.078;
const LEAST_CLEAR_SHARPNESS: f64 = 10.0;
/// The side of the small picture kept of a clear face, in pixels, and
/// how much of the photo it shows, in widths of the face.
const SMALL_PICTURE_SIDE: usize = 160;
const SMALL_PICTURE_ROOM: f32 = 1.8;
/// How sure the models must be that a face is there.
const SURE: f32 = 0.5;
/// Two faces that share more of their area than this are one face found
/// twice.
const SAME_FACE: f32 = 0.3;
/// The landmark model wants the face with room around it.
const ROOM_AROUND_FACE: f32 = 1.5;
/// The points around each eye: its two corners, and two pairs of points
/// facing each other on its lids.
const EYES: [[usize; 6]; 2] = [
    [33, 160, 158, 133, 153, 144],
    [362, 385, 387, 263, 373, 380],
];
/// How far around the middle of an eye it is looked at, in widths of it.
const AROUND_EYE: f64 = 0.75;
/// The side of the square shown around a mouth, in widths of it.
const AROUND_MOUTH: f64 = 1.3;
/// The corners of the mouth, and the two sides of the face.
const MOUTH: (usize, usize) = (61, 291);
const FACE_SIDES: (usize, usize) = (234, 454);

/// The outer corners of the eyes, the place between them, and the chin.
const EYE_ENDS: (usize, usize) = (33, 263);
const BETWEEN_EYES: usize = 168;
const CHIN: usize = 152;
/// What [`shape_of`] says of most faces, measured on 103 of them. How many
/// faces of a photo are looked at for it, and how far apart their eyes must
/// be, in pixels.
const USUAL_SHAPE: f64 = 1.32;
const MOST_SHAPES: usize = 4;
const LEAST_EYES: f64 = 12.0;

/// The eyes of a face other than the main one are judged when it is a clear
/// one, or at least this wide, as a part of the longer side of the picture,
/// with eyes that hold this much detail. Of any, this much of the far side
/// must show next to the near one. On other faces, open eyes look closed.
const LEAST_JUDGED_WIDTH: f64 = 0.028;
const LEAST_JUDGED_SHARPNESS: f64 = 60.0;
const LEAST_JUDGED_TURN: f64 = 0.3;

/// How much is kept around the eyes and the mouth where a photo is cut, next
/// to the width of the face.
const ROOM_KEPT: f64 = 0.3;

/// What is measured of the main face of a photo, and of the eyes of the
/// others.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceMeasures {
    /// How much detail the eyes hold; the higher the sharper.
    pub eyes_sharpness: f64,
    /// How open the eyes are of the person whose eyes are the most closed:
    /// the height of an eye over its width, for the more open of the two,
    /// since the far eye of a face half turned looks closed. Below about
    /// 0.15, they are closed or look down.
    pub eyes_open: f64,
    /// The width of the mouth over the width of the face.
    pub smile: f64,
}

/// Which part of a face was measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Eye,
    Mouth,
}

/// The square around an eye or a mouth that counts in what is measured of a
/// photo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FacePart {
    pub part: Part,
    /// Its centre, from 0 to 1 across and down the upright picture.
    pub x: f64,
    pub y: f64,
    /// Its side, as a part of the longer side of the picture.
    pub side: f64,
}

/// The square around what lies between two points, `room` times as long as
/// they are apart.
fn part_between(
    picture: &Pixels,
    part: Part,
    (a, b): ((f32, f32), (f32, f32)),
    room: f64,
) -> FacePart {
    let (width, height) = (f64::from(picture.width), f64::from(picture.height));
    FacePart {
        part,
        x: f64::from(a.0 + b.0) / 2.0 / width,
        y: f64::from(a.1 + b.1) / 2.0 / height,
        side: distance(a, b) * room / width.max(height),
    }
}

/// Such squares as text, one on each line, to be kept.
pub(crate) fn parts_to_text(parts: &[FacePart]) -> String {
    let lines = parts.iter().map(|one| {
        let part = match one.part {
            Part::Eye => "eye",
            Part::Mouth => "mouth",
        };
        format!("{part} {:.5} {:.5} {:.5}", one.x, one.y, one.side)
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// The squares [`parts_to_text`] wrote; `None` when it did not write this.
pub(crate) fn parts_from_text(text: &str) -> Option<Vec<FacePart>> {
    text.lines()
        .map(|line| {
            let mut words = line.split(' ');
            let part = match words.next()? {
                "eye" => Part::Eye,
                "mouth" => Part::Mouth,
                _ => return None,
            };
            let mut number = || words.next()?.parse().ok();
            Some(FacePart {
                part,
                x: number()?,
                y: number()?,
                side: number()?,
            })
        })
        .collect()
}

/// What tells a face from those of other people, of length 1.
pub type Signature = [f32; SIGNATURE_LENGTH];

/// A face clear enough to tell whose it is.
#[derive(Debug, Clone, PartialEq)]
pub struct ClearFace {
    /// Where the tip of its nose is, from 0 to 1 across and down the
    /// upright picture.
    pub x: f64,
    pub y: f64,
    /// How wide it is, as a part of the longer side of the picture.
    pub width: f64,
    pub signature: Signature,
    /// A small picture of the face, as a JPEG, to show it.
    pub picture: Vec<u8>,
}

/// A small square picture of a face, with room around it, as a JPEG.
fn small_picture(picture: &Pixels, nose: (f32, f32), face_width: f32) -> TractResult<Vec<u8>> {
    let square = Square {
        centre: nose,
        side: face_width * SMALL_PICTURE_ROOM,
        angle: 0.0,
    };
    let side = SMALL_PICTURE_SIDE;
    let mut rgb = Vec::with_capacity(side * side * 3);
    for y in 0..side {
        for x in 0..side {
            let (px, py) = square.to_picture(
                (x as f32 + 0.5) / side as f32,
                (y as f32 + 0.5) / side as f32,
            );
            rgb.extend(colour_at(picture, px, py).map(|colour| colour.round() as u8));
        }
    }
    crate::thumbs::encoded_small(&Pixels {
        width: side as u32,
        height: side as u32,
        rgb,
    })
    .map_err(|reason| tract_tflite::internal::anyhow!(reason))
}

/// How alike two faces are: 1 for the same picture of a face, around 0
/// for two people.
pub fn likeness(a: &Signature, b: &Signature) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// What was seen of the faces of a picture.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Looked {
    /// What was measured of the main face, the largest one; `None` when
    /// no face is found.
    pub main: Option<FaceMeasures>,
    /// The eyes that count in it, of the main face and of others, and the
    /// mouth of the main one.
    pub parts: Vec<FacePart>,
    /// The faces clear enough to tell whose they are, the largest first.
    pub clear: Vec<ClearFace>,
}

/// A square of a picture, maybe turned: its centre, its side and its angle.
#[derive(Debug, Clone, Copy)]
struct Square {
    centre: (f32, f32),
    side: f32,
    angle: f32,
}

impl Square {
    /// The place in the picture of a point of the square, told from 0 to 1
    /// across and down.
    fn to_picture(self, across: f32, down: f32) -> (f32, f32) {
        let (dx, dy) = ((across - 0.5) * self.side, (down - 0.5) * self.side);
        let (sin, cos) = self.angle.sin_cos();
        (
            self.centre.0 + dx * cos - dy * sin,
            self.centre.1 + dx * sin + dy * cos,
        )
    }
}

impl Square {
    /// Whether a face lies within this upright square, but for where the
    /// square ends with the picture: nothing more of the face is there.
    fn holds(self, face: &Found, picture: &Pixels) -> bool {
        let within = |centre: f32, size: f32, middle: f32, length: f32| {
            let (from, to) = (middle - self.side / 2.0, middle + self.side / 2.0);
            (centre - size / 2.0 >= from || from <= 0.0)
                && (centre + size / 2.0 <= to || to >= length)
        };
        within(
            face.centre.0,
            face.size.0,
            self.centre.0,
            picture.width as f32,
        ) && within(
            face.centre.1,
            face.size.1,
            self.centre.1,
            picture.height as f32,
        )
    }
}

/// A face the detector found, in pixels of the picture.
#[derive(Debug, Clone, Copy)]
struct Found {
    sure: f32,
    centre: (f32, f32),
    size: (f32, f32),
    eyes: [(f32, f32); 2],
}

impl Found {
    fn area(&self) -> f32 {
        self.size.0 * self.size.1
    }

    /// The part of the smaller of two faces the other covers.
    fn shared_with(&self, other: &Found) -> f32 {
        let along = |centre: f32, size: f32, other_centre: f32, other_size: f32| {
            ((centre + size / 2.0).min(other_centre + other_size / 2.0)
                - (centre - size / 2.0).max(other_centre - other_size / 2.0))
            .max(0.0)
        };
        let shared = along(self.centre.0, self.size.0, other.centre.0, other.size.0)
            * along(self.centre.1, self.size.1, other.centre.1, other.size.1);
        shared / self.area().min(other.area()).max(f32::MIN_POSITIVE)
    }
}

/// The colour of a picture at a place between its pixels; black outside.
fn colour_at(picture: &Pixels, x: f32, y: f32) -> [f32; 3] {
    let (width, height) = (picture.width as usize, picture.height as usize);
    if x < 0.0 || y < 0.0 || x > (width - 1) as f32 || y > (height - 1) as f32 {
        return [0.0; 3];
    }
    let (left, top) = (x.floor() as usize, y.floor() as usize);
    let (right, bottom) = ((left + 1).min(width - 1), (top + 1).min(height - 1));
    let (across, down) = (x - left as f32, y - top as f32);
    let pixel =
        |x: usize, y: usize, colour: usize| f32::from(picture.rgb[(y * width + x) * 3 + colour]);
    [0, 1, 2].map(|colour| {
        pixel(left, top, colour) * (1.0 - across) * (1.0 - down)
            + pixel(right, top, colour) * across * (1.0 - down)
            + pixel(left, bottom, colour) * (1.0 - across) * down
            + pixel(right, bottom, colour) * across * down
    })
}

/// A square of a picture as a model wants it: `side` pixels across and
/// down, each colour multiplied by `scale` then moved by `offset`.
fn cut(
    picture: &Pixels,
    square: Square,
    side: usize,
    scale: f32,
    offset: f32,
) -> TractResult<Tensor> {
    let mut values = Vec::with_capacity(side * side * 3);
    for y in 0..side {
        for x in 0..side {
            let (px, py) = square.to_picture(
                (x as f32 + 0.5) / side as f32,
                (y as f32 + 0.5) / side as f32,
            );
            for colour in colour_at(picture, px, py) {
                values.push(colour * scale + offset);
            }
        }
    }
    Tensor::from_shape(&[1, side, side, 3], &values)
}

fn sureness(answer: f32) -> f32 {
    1.0 / (1.0 + (-answer).exp())
}

fn distance(a: (f32, f32), b: (f32, f32)) -> f64 {
    f64::from((a.0 - b.0).hypot(a.1 - b.1))
}

/// How far the nose is from the far side of a face, over how far it is from
/// the near one: 1 for a face seen from the front, 0 from the side.
fn shown_of_far_side(points: &[(f32, f32)]) -> f64 {
    let (one, other) = (
        distance(points[FACE_SIDES.0], points[NOSE]),
        distance(points[FACE_SIDES.1], points[NOSE]),
    );
    one.min(other) / one.max(other)
}

/// How open an eye is, from the six points around it.
fn eye_opening(points: &[(f32, f32)], eye: [usize; 6]) -> f64 {
    let at = |index: usize| points[eye[index]];
    (distance(at(1), at(5)) + distance(at(2), at(4))) / (2.0 * distance(at(0), at(3)))
}

/// How much detail the picture holds around an eye: how much the grey of
/// its pixels differs from that of their neighbours, as for the whole
/// picture, over a box one and a half times as wide as the eye.
fn eye_sharpness(picture: &Pixels, points: &[(f32, f32)], eye: [usize; 6]) -> Option<f64> {
    let (outer, inner) = (points[eye[0]], points[eye[3]]);
    let centre = ((outer.0 + inner.0) / 2.0, (outer.1 + inner.1) / 2.0);
    let half = (distance(outer, inner) * AROUND_EYE) as f32;
    let (width, height) = (picture.width as i64, picture.height as i64);
    // A pixel short of the edges: each one is compared with its neighbours.
    let left = ((centre.0 - half) as i64).max(1);
    let right = ((centre.0 + half) as i64).min(width - 2);
    let top = ((centre.1 - half / 2.0) as i64).max(1);
    let bottom = ((centre.1 + half / 2.0) as i64).min(height - 2);
    if right <= left || bottom <= top {
        return None;
    }
    let grey = |x: i64, y: i64| {
        let at = ((y * width + x) * 3) as usize;
        let rgb = &picture.rgb[at..at + 3];
        (299 * i64::from(rgb[0]) + 587 * i64::from(rgb[1]) + 114 * i64::from(rgb[2]) + 500) / 1000
    };
    let (mut count, mut sum, mut squares) = (0.0, 0.0, 0.0);
    for y in top..=bottom {
        for x in left..=right {
            let detail = (grey(x - 1, y) + grey(x + 1, y) + grey(x, y - 1) + grey(x, y + 1)
                - 4 * grey(x, y)) as f64;
            count += 1.0;
            sum += detail;
            squares += detail * detail;
        }
    }
    let mean = sum / count;
    Some((squares / count - mean * mean).max(0.0))
}

/// How long a face is from between its eyes to its chin, over how wide its
/// eyes are, then how wide the face is, were the longer side of the picture
/// stretched by `ratio`. Measured in depth too, a face turned away keeps its
/// shape; the depth is stretched half as much as the picture, for want of
/// knowing which side it goes with.
fn shape_of(points: &[[f32; 3]], square: &Square, picture: &Pixels, ratio: f64) -> (f64, f64) {
    let (sin, cos) = f64::from(square.angle).sin_cos();
    let (across, down) = match picture.width >= picture.height {
        true => (ratio, 1.0),
        false => (1.0, ratio),
    };
    let place = |point: usize| {
        let [x, y, z] = points[point].map(f64::from);
        [
            (x * cos - y * sin) * across,
            (x * sin + y * cos) * down,
            z * ratio.sqrt(),
        ]
    };
    let apart = |a: usize, b: usize| {
        let squares = place(a)
            .into_iter()
            .zip(place(b))
            .map(|(a, b)| (a - b) * (a - b));
        squares.sum::<f64>().sqrt()
    };
    (
        apart(BETWEEN_EYES, CHIN) / apart(EYE_ENDS.0, EYE_ENDS.1).max(f64::MIN_POSITIVE),
        apart(FACE_SIDES.0, FACE_SIDES.1),
    )
}

/// The three models, ready to run.
pub struct FaceFinder {
    detector: std::sync::Arc<TypedRunnableModel>,
    landmarks: std::sync::Arc<TypedRunnableModel>,
    recogniser: std::sync::Arc<TypedRunnableModel>,
}

impl FaceFinder {
    /// Reads the models: once for many photos, as it takes a moment.
    pub fn new() -> Result<FaceFinder, String> {
        let load = |mut model: &[u8]| -> TractResult<std::sync::Arc<TypedRunnableModel>> {
            tract_tflite::tflite()
                .model_for_read(&mut model)?
                .into_optimized()?
                .into_runnable()
        };
        let both = || -> TractResult<FaceFinder> {
            Ok(FaceFinder {
                detector: load(DETECTOR)?,
                landmarks: load(LANDMARKS)?,
                recogniser: tract_onnx::onnx()
                    .model_for_read(&mut &RECOGNISER[..])?
                    .into_optimized()?
                    .into_runnable()?,
            })
        };
        both().map_err(|error| format!("{error:#}"))
    }

    /// Looks at the faces of an upright picture.
    pub fn look(&self, picture: &Pixels) -> Result<Looked, String> {
        if picture.width < 2 || picture.height < 2 {
            return Ok(Looked::default());
        }
        self.look_at_faces(picture)
            .map_err(|error| format!("{error:#}"))
    }

    fn look_at_faces(&self, picture: &Pixels) -> TractResult<Looked> {
        let mut found = self.detect(picture)?;
        found.sort_by(|a, b| b.area().total_cmp(&a.area()));
        let longer_side = f64::from(picture.width.max(picture.height));
        let mut looked = Looked::default();
        for face in found.iter().take(MOST_FACES) {
            // The detector takes other things for faces at times: the
            // second model tells.
            let Some(points) = self.points_of(picture, face)? else {
                continue;
            };
            let measured_eyes: Vec<(f64, FacePart)> = EYES
                .iter()
                .filter_map(|eye| {
                    let ends = (points[eye[0]], points[eye[3]]);
                    let place = part_between(picture, Part::Eye, ends, 2.0 * AROUND_EYE);
                    Some((eye_sharpness(picture, &points, *eye)?, place))
                })
                .collect();
            let sharpness: Vec<f64> = measured_eyes.iter().map(|(sharp, _)| *sharp).collect();
            let eyes = measured_eyes.iter().map(|(_, place)| *place);
            // Eyes out of the picture cannot be measured, nor the face
            // then.
            if sharpness.is_empty() {
                continue;
            }
            let eyes_sharpness = sharpness.iter().sum::<f64>() / sharpness.len() as f64;
            let face_width = distance(points[FACE_SIDES.0], points[FACE_SIDES.1]);
            let clear = face_width / longer_side >= SMALLEST_CLEAR_FACE
                && eyes_sharpness >= LEAST_CLEAR_SHARPNESS;
            let eyes_open = eye_opening(&points, EYES[0]).max(eye_opening(&points, EYES[1]));
            // The main face is the largest of those the models are sure of.
            match &mut looked.main {
                None => {
                    looked.main = Some(FaceMeasures {
                        eyes_sharpness,
                        eyes_open,
                        smile: (distance(points[MOUTH.0], points[MOUTH.1]) / face_width)
                            .clamp(0.0, 1.0),
                    });
                    looked.parts.extend(eyes);
                    let ends = (points[MOUTH.0], points[MOUTH.1]);
                    let mouth = part_between(picture, Part::Mouth, ends, AROUND_MOUTH);
                    looked.parts.push(mouth);
                }
                Some(main) => {
                    let sharp = face_width / longer_side >= LEAST_JUDGED_WIDTH
                        && eyes_sharpness >= LEAST_JUDGED_SHARPNESS;
                    let judged =
                        (clear || sharp) && shown_of_far_side(&points) >= LEAST_JUDGED_TURN;
                    if judged {
                        main.eyes_open = main.eyes_open.min(eyes_open);
                        looked.parts.extend(eyes);
                    }
                }
            }
            if clear {
                let nose = points[NOSE];
                looked.clear.push(ClearFace {
                    x: f64::from(nose.0) / f64::from(picture.width),
                    y: f64::from(nose.1) / f64::from(picture.height),
                    width: face_width / longer_side,
                    signature: self.signature(picture, &points)?,
                    picture: small_picture(picture, nose, face_width as f32)?,
                });
            }
        }
        // By the width measured on the face itself: what the detector
        // said of its size was only a first guess.
        looked.clear.sort_by(|a, b| b.width.total_cmp(&a.width));
        Ok(looked)
    }

    /// The smallest part of an upright picture that holds the eyes and the
    /// mouth of everyone, small faces included: its sides, left, top, right
    /// and bottom, from 0 to 1. `None` without a face.
    pub fn all_eyes_and_mouths(&self, picture: &Pixels) -> Result<Option<[f64; 4]>, String> {
        if picture.width < 2 || picture.height < 2 {
            return Ok(None);
        }
        self.part_with_all(picture)
            .map_err(|error| format!("{error:#}"))
    }

    fn part_with_all(&self, picture: &Pixels) -> TractResult<Option<[f64; 4]>> {
        let size = [f64::from(picture.width), f64::from(picture.height)];
        let mut part: Option<[f64; 4]> = None;
        for face in self.detect(picture)? {
            let Some(points) = self.points_of(picture, &face)? else {
                continue;
            };
            let room = distance(points[FACE_SIDES.0], points[FACE_SIDES.1]) * ROOM_KEPT;
            let ends = [
                EYES[0][0], EYES[0][3], EYES[1][0], EYES[1][3], MOUTH.0, MOUTH.1,
            ];
            for (x, y) in ends.map(|end| points[end]) {
                let around = |place: f32, size: f64| {
                    let place = f64::from(place);
                    [place - room, place + room].map(|side| (side / size).clamp(0.0, 1.0))
                };
                let ([left, right], [top, bottom]) = (around(x, size[0]), around(y, size[1]));
                part = Some(match part {
                    None => [left, top, right, bottom],
                    Some(held) => [
                        held[0].min(left),
                        held[1].min(top),
                        held[2].max(right),
                        held[3].max(bottom),
                    ],
                });
            }
        }
        Ok(part)
    }

    /// The 478 points of a face the detector found, in the pixels of the
    /// picture; `None` when the second model sees no face there.
    fn points_of(&self, picture: &Pixels, face: &Found) -> TractResult<Option<Vec<(f32, f32)>>> {
        Ok(self.placed_points(picture, face)?.map(|(square, points)| {
            points
                .iter()
                .map(|point| {
                    square.to_picture(
                        point[0] / LANDMARKS_SIDE as f32,
                        point[1] / LANDMARKS_SIDE as f32,
                    )
                })
                .collect()
        }))
    }

    /// The same points as the model gives them, across, down and towards the
    /// camera, in the square of the picture it was shown.
    fn placed_points(
        &self,
        picture: &Pixels,
        face: &Found,
    ) -> TractResult<Option<(Square, Vec<[f32; 3]>)>> {
        let square = Square {
            centre: face.centre,
            side: face.size.0.max(face.size.1) * ROOM_AROUND_FACE,
            // Turned so that the eyes are level.
            angle: (face.eyes[1].1 - face.eyes[0].1).atan2(face.eyes[1].0 - face.eyes[0].0),
        };
        let answers = self.landmarks.run(tvec!(
            cut(picture, square, LANDMARKS_SIDE, 1.0 / 255.0, 0.0)?.into()
        ))?;
        let there = answers[1].to_plain_array_view::<f32>()?;
        if there
            .iter()
            .next()
            .is_none_or(|answer| sureness(*answer) < SURE)
        {
            return Ok(None);
        }
        let values = answers[0].to_plain_array_view::<f32>()?;
        let values: Vec<f32> = values.iter().copied().collect();
        let points = values.as_chunks::<3>().0.to_vec();
        let needed = EYES.iter().flatten().copied().max().unwrap_or(0);
        if points.len() <= needed.max(FACE_SIDES.1) {
            tract_tflite::internal::bail!(
                "{} points of a face where 478 are expected",
                points.len()
            );
        }
        Ok(Some((square, points)))
    }

    /// What the faces of an upright picture tell of the lens that took it, the
    /// picture being as the lens made it; `film` is how wide the sensor is, in
    /// millimetres.
    pub fn look_at_lens(&self, picture: &Pixels, film: f64) -> Result<Look, String> {
        if picture.width < 2 || picture.height < 2 {
            return Ok(Look::default());
        }
        self.shapes(picture, film)
            .map_err(|error| format!("{error:#}"))
    }

    fn shapes(&self, picture: &Pixels, film: f64) -> TractResult<Look> {
        let mut found = self.detect(picture)?;
        found.sort_by(|a, b| b.area().total_cmp(&a.area()));
        let longer_side = f64::from(picture.width.max(picture.height));
        let mut told = Vec::new();
        let mut widest: Option<f64> = None;
        for face in found.iter().take(MOST_SHAPES) {
            let Some((square, points)) = self.placed_points(picture, face)? else {
                continue;
            };
            let scale = f64::from(square.side) / LANDMARKS_SIDE as f64;
            let width = shape_of(&points, &square, picture, 1.0).1 * scale;
            widest = Some(widest.map_or(width, |widest| widest.max(width)));
            let eyes = distance(
                (points[EYE_ENDS.0][0], points[EYE_ENDS.0][1]),
                (points[EYE_ENDS.1][0], points[EYE_ENDS.1][1]),
            );
            if eyes * scale < LEAST_EYES {
                continue;
            }
            let odd = |ratio| {
                let (shape, _) = shape_of(&points, &square, picture, ratio);
                (shape / USUAL_SHAPE).ln().abs()
            };
            told.push(odd(1.0) - odd(lens_check::SQUEEZE));
        }
        Ok(Look {
            squeezed: (!told.is_empty()).then(|| told.iter().sum::<f64>() / told.len() as f64),
            face_on_film: widest.map(|width| width / longer_side * film),
        })
    }

    /// What tells a face from those of other people: the third model is
    /// shown the face cut out so that its eyes, its nose and the corners
    /// of its mouth fall where it expects them.
    fn signature(&self, picture: &Pixels, points: &[(f32, f32)]) -> TractResult<Signature> {
        let middle = |a: usize, b: usize| {
            (
                (points[a].0 + points[b].0) / 2.0,
                (points[a].1 + points[b].1) / 2.0,
            )
        };
        let from = [
            middle(EYES[0][0], EYES[0][3]),
            middle(EYES[1][0], EYES[1][3]),
            points[NOSE],
            points[MOUTH.0],
            points[MOUTH.1],
        ];
        let mean = |places: &[(f32, f32); 5]| {
            let sum = places
                .iter()
                .fold((0.0, 0.0), |sum, place| (sum.0 + place.0, sum.1 + place.1));
            (sum.0 / 5.0, sum.1 / 5.0)
        };
        // The turn, the scale and the move that bring the five places of
        // the face closest to those expected.
        let (from_mean, to_mean) = (mean(&from), mean(&RECOGNISER_PLACES));
        let (mut along, mut across, mut spread) = (0.0, 0.0, 0.0);
        for (from, to) in from.iter().zip(&RECOGNISER_PLACES) {
            let (x, y) = (from.0 - from_mean.0, from.1 - from_mean.1);
            let (u, v) = (to.0 - to_mean.0, to.1 - to_mean.1);
            along += x * u + y * v;
            across += x * v - y * u;
            spread += x * x + y * y;
        }
        let (along, across) = (along / spread, across / spread);
        let scale = along * along + across * across;
        if !scale.is_normal() {
            tract_tflite::internal::bail!("the points of a face are all at one place");
        }
        // One colour after the other, each from 0 to 255.
        let side = RECOGNISER_SIDE;
        let mut values = vec![0f32; 3 * side * side];
        for v in 0..side {
            for u in 0..side {
                let (du, dv) = (u as f32 + 0.5 - to_mean.0, v as f32 + 0.5 - to_mean.1);
                let colours = colour_at(
                    picture,
                    (along * du + across * dv) / scale + from_mean.0,
                    (-across * du + along * dv) / scale + from_mean.1,
                );
                for (colour, value) in colours.iter().enumerate() {
                    values[colour * side * side + v * side + u] = *value;
                }
            }
        }
        let answers = self.recogniser.run(tvec!(
            Tensor::from_shape(&[1, 3, side, side], &values)?.into()
        ))?;
        let answer = answers[0].to_plain_array_view::<f32>()?;
        let mut signature: Signature = [0.0; SIGNATURE_LENGTH];
        if answer.len() != SIGNATURE_LENGTH {
            tract_tflite::internal::bail!(
                "a signature of {} numbers where {SIGNATURE_LENGTH} are expected",
                answer.len()
            );
        }
        // Brought to length 1: two signatures are then compared by
        // multiplying their numbers one by one.
        let length = answer.iter().map(|value| value * value).sum::<f32>().sqrt();
        for (kept, value) in signature.iter_mut().zip(answer.iter()) {
            *kept = value / length.max(f32::MIN_POSITIVE);
        }
        Ok(signature)
    }

    /// The faces of a picture, each once. The detector only finds faces
    /// that fill a fair part of what it looks at: it is shown the whole
    /// picture, then parts of it, smaller and smaller.
    fn detect(&self, picture: &Pixels) -> TractResult<Vec<Found>> {
        let (width, height) = (picture.width as f32, picture.height as f32);
        // The whole picture in a square, with black on two sides.
        let mut squares = vec![Square {
            centre: (width / 2.0, height / 2.0),
            side: width.max(height),
            angle: 0.0,
        }];
        for part in PARTS {
            let side = width.min(height) / part;
            // Half over the one before, so that no face is cut in every
            // square it is in.
            let places = |length: f32| {
                let count = ((length - side) / (side / 2.0)).ceil().max(0.0) as usize;
                (0..=count).map(move |place| {
                    side / 2.0 + (length - side) * place as f32 / count.max(1) as f32
                })
            };
            for y in places(height) {
                for x in places(width) {
                    squares.push(Square {
                        centre: (x, y),
                        side,
                        angle: 0.0,
                    });
                }
            }
        }
        let mut found = Vec::new();
        for square in squares {
            found.extend(self.detect_in(picture, square)?);
        }
        // The surest first; one that covers a surer one is the same face.
        found.sort_by(|a, b| b.sure.total_cmp(&a.sure));
        let mut faces: Vec<Found> = Vec::new();
        for face in found {
            if faces
                .iter()
                .all(|kept| kept.shared_with(&face) <= SAME_FACE)
            {
                faces.push(face);
            }
        }
        Ok(faces)
    }

    /// What the detector finds in a square of a picture.
    fn detect_in(&self, picture: &Pixels, whole: Square) -> TractResult<Vec<Found>> {
        let side = whole.side;
        let answers = self.detector.run(tvec!(
            cut(picture, whole, DETECTOR_SIDE, 1.0 / 127.5, -1.0)?.into()
        ))?;
        let boxes = answers[0].to_plain_array_view::<f32>()?;
        let boxes: Vec<f32> = boxes.iter().copied().collect();
        let sure = answers[1].to_plain_array_view::<f32>()?;
        let sure: Vec<f32> = sure.iter().map(|answer| sureness(*answer)).collect();

        let mut found = Vec::new();
        let mut index = 0;
        for (grid, per_cell) in DETECTOR_GRIDS {
            for row in 0..grid {
                for column in 0..grid {
                    for _ in 0..per_cell {
                        let values =
                            boxes.get(index * DETECTOR_VALUES..(index + 1) * DETECTOR_VALUES);
                        if let (Some(values), Some(sure)) = (values, sure.get(index))
                            && *sure >= SURE
                        {
                            let cell = (
                                (column as f32 + 0.5) / grid as f32,
                                (row as f32 + 0.5) / grid as f32,
                            );
                            let point = |x: f32, y: f32| {
                                whole.to_picture(
                                    x / DETECTOR_SIDE as f32 + cell.0,
                                    y / DETECTOR_SIDE as f32 + cell.1,
                                )
                            };
                            let face = Found {
                                sure: *sure,
                                centre: point(values[0], values[1]),
                                size: (
                                    values[2] / DETECTOR_SIDE as f32 * side,
                                    values[3] / DETECTOR_SIDE as f32 * side,
                                ),
                                eyes: [point(values[4], values[5]), point(values[6], values[7])],
                            };
                            // A face that goes past the square is seen in
                            // part only: another square holds it whole.
                            if whole.holds(&face, picture) {
                                found.push(face);
                            }
                        }
                        index += 1;
                    }
                }
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One of the portraits kept for these tests, 1920 pixels wide.
    fn portrait(name: &str) -> Pixels {
        let path = format!("{}/tests/faces/{name}", env!("CARGO_MANIFEST_DIR"));
        let mut decoder = jpeg_decoder::Decoder::new(std::io::BufReader::new(
            std::fs::File::open(&path).unwrap(),
        ));
        let rgb = decoder.decode().unwrap();
        let info = decoder.info().unwrap();
        Pixels {
            width: info.width.into(),
            height: info.height.into(),
            rgb,
        }
    }

    #[test]
    #[cfg_attr(not(portraits), ignore = "needs the portraits")]
    fn the_face_of_a_portrait_is_measured() {
        let finder = FaceFinder::new().unwrap();
        let face = |name: &str| finder.look(&portrait(name)).unwrap().main.expect(name);
        // Two faces: the larger one moved, and is blurred; her eyes look
        // down.
        let moved = face("DSCF3792.jpg");
        // Looking at the camera, sharp.
        let facing = face("DSCF3822.jpg");
        // Two women, sharp, with wider mouths; one laughs, her eyes half shut.
        let wide = face("DSCF3851.jpg");

        assert!(facing.eyes_open > 0.3, "{facing:?}");
        assert!(
            wide.eyes_open > 0.15 && wide.eyes_open < facing.eyes_open,
            "{wide:?} {facing:?}"
        );
        assert!(moved.eyes_open < 0.2, "{moved:?}");
        assert!(
            facing.eyes_sharpness > 20.0 * moved.eyes_sharpness,
            "{facing:?} {moved:?}"
        );
        assert!(
            wide.eyes_sharpness > 20.0 * moved.eyes_sharpness,
            "{wide:?} {moved:?}"
        );
        assert!(wide.smile > facing.smile, "{wide:?} {facing:?}");
    }

    #[test]
    #[cfg_attr(not(portraits), ignore = "needs the portraits")]
    fn the_eyes_and_the_mouth_measured_are_told_where_they_are() {
        let finder = FaceFinder::new().unwrap();
        let looked = finder.look(&portrait("DSCF3822.jpg")).unwrap();
        let of = |part: Part| -> Vec<FacePart> {
            let all = looked.parts.iter().copied();
            all.filter(|one| one.part == part).collect()
        };
        let (eyes, mouths) = (of(Part::Eye), of(Part::Mouth));
        // The nose stands between the eyes, and above the mouth.
        let nose = &looked.clear[0];
        assert_eq!((eyes.len(), mouths.len()), (2, 1));
        assert!(eyes[0].x < nose.x && nose.x < eyes[1].x);
        assert!(eyes[0].y < nose.y && eyes[1].y < nose.y && nose.y < mouths[0].y);
        for part in &looked.parts {
            assert!(part.side > 0.1 * nose.width && part.side < nose.width);
        }

        let kept = parts_from_text(&parts_to_text(&looked.parts)).unwrap();
        assert_eq!(kept.len(), 3);
        for (kept, part) in kept.iter().zip(&looked.parts) {
            assert_eq!(kept.part, part.part);
            assert!((kept.x - part.x).abs() < 1e-4 && (kept.side - part.side).abs() < 1e-4);
        }
        assert_eq!(parts_from_text(""), Some(Vec::new()));
        assert_eq!(parts_from_text("nose 1 2 3"), None);
    }

    #[test]
    #[cfg_attr(not(portraits), ignore = "needs the portraits")]
    fn the_part_kept_holds_the_eyes_and_the_mouth_of_all() {
        let finder = FaceFinder::new().unwrap();
        // Two women, side by side.
        let picture = portrait("DSCF3851.jpg");
        let [left, top, right, bottom] = finder.all_eyes_and_mouths(&picture).unwrap().unwrap();
        let looked = finder.look(&picture).unwrap();
        assert_eq!(looked.clear.len(), 2);
        for face in &looked.clear {
            assert!(left < face.x && face.x < right && top < face.y && face.y < bottom);
        }
        for one in &looked.parts {
            assert!(left < one.x && one.x < right && top < one.y && one.y < bottom);
        }
        assert!(right - left < 0.95 && bottom - top < 0.6);

        let grey = Pixels {
            width: 640,
            height: 480,
            rgb: vec![128; 640 * 480 * 3],
        };
        assert_eq!(finder.all_eyes_and_mouths(&grey).unwrap(), None);
    }

    #[test]
    #[cfg_attr(not(portraits), ignore = "needs the portraits")]
    fn clear_faces_tell_the_same_person_from_another() {
        let finder = FaceFinder::new().unwrap();
        let clear = |name: &str| finder.look(&portrait(name)).unwrap().clear;
        // One woman, facing the camera.
        let alone = clear("DSCF3822.jpg");
        // The same woman, on the left, with another one.
        let two = clear("DSCF3851.jpg");
        assert_eq!((alone.len(), two.len()), (1, 2));
        let (left, right) = match two[0].x < two[1].x {
            true => (&two[0], &two[1]),
            false => (&two[1], &two[0]),
        };
        let same = likeness(&alone[0].signature, &left.signature);
        let other = likeness(&alone[0].signature, &right.signature);
        assert!(same > 0.5, "{same}");
        assert!(other < 0.2, "{other}");
        assert!(likeness(&left.signature, &right.signature) < 0.2);
        // A signature is of length 1: a face is wholly like itself.
        let itself = likeness(&left.signature, &left.signature);
        assert!((itself - 1.0).abs() < 1e-4, "{itself}");
        // Where the face is and how wide, as parts of the picture.
        assert!((alone[0].x - 0.34).abs() < 0.03 && (alone[0].y - 0.46).abs() < 0.03);
        assert!((alone[0].width - 0.236).abs() < 0.02, "{}", alone[0].width);
    }

    #[test]
    #[cfg_attr(not(portraits), ignore = "needs the portraits")]
    fn a_blurred_face_is_measured_but_not_clear() {
        let finder = FaceFinder::new().unwrap();
        // Two faces: the larger one moved; the other is sharp.
        let looked = finder.look(&portrait("DSCF3792.jpg")).unwrap();
        assert!(looked.main.is_some());
        assert_eq!(looked.clear.len(), 1);
        assert!(looked.clear[0].x < 0.3, "{}", looked.clear[0].x);
    }

    #[test]
    fn a_picture_without_a_face_has_none() {
        let finder = FaceFinder::new().unwrap();
        let grey = Pixels {
            width: 640,
            height: 480,
            rgb: vec![128; 640 * 480 * 3],
        };
        assert_eq!(finder.look(&grey).unwrap(), Looked::default());
        let tiny = Pixels {
            width: 1,
            height: 1,
            rgb: vec![0; 3],
        };
        assert_eq!(finder.look(&tiny).unwrap(), Looked::default());
    }
}
