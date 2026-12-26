//! Which photos look alike: those taken one after the other, whose small
//! pictures match once one is slid over the other. The camera moves a
//! little between two photos of a series, which changes the whole of a
//! fingerprint (see [`crate::quality::distance`]) and little of this.

use fast_image_resize as fr;

use crate::heif::Pixels;

/// How long after another a photo is still of the same series, in seconds.
pub const SAME_SERIES: i64 = 60;

/// How much two photos that look alike differ at most, in percent, unless
/// the user says otherwise. Found on an album whose series were told apart
/// by eye: of 54 photos of the same series as the one before, 52 were
/// found, and no other.
pub const USUAL_DIFFERENCE: u32 = 34;
/// The loosest limit that still means something: beyond, photos of other
/// scenes go together.
pub const LOOSEST_DIFFERENCE: u32 = 60;

/// The size of what is compared, whatever the shape of the photo, and how
/// far one is slid over the other.
const WIDTH: usize = 36;
const HEIGHT: usize = 24;
const ACROSS: isize = 9;
const DOWN: isize = 6;
/// What the light and the two colours of a photo weigh. Colours tell a
/// scene from another better than light, which changes with each pose.
const WEIGHTS: [f32; 3] = [1.0, 4.0, 4.0];

/// A photo reduced to what is compared: its light, then its two colours.
pub struct Sketch([[f32; WIDTH * HEIGHT]; 3]);

impl Sketch {
    pub fn of(picture: Pixels) -> std::result::Result<Sketch, String> {
        let source = fr::images::Image::from_vec_u8(
            picture.width,
            picture.height,
            picture.rgb,
            fr::PixelType::U8x3,
        )
        .map_err(|error| error.to_string())?;
        let mut small = fr::images::Image::new(WIDTH as u32, HEIGHT as u32, fr::PixelType::U8x3);
        let mean =
            fr::ResizeOptions::new().resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::Box));
        fr::Resizer::new()
            .resize(&source, &mut small, &mean)
            .map_err(|error| error.to_string())?;
        let mut sketch = Sketch([[0.0; WIDTH * HEIGHT]; 3]);
        for (place, rgb) in small.buffer().as_chunks::<3>().0.iter().enumerate() {
            let [red, green, blue] = rgb.map(f32::from);
            sketch.0[0][place] = 0.299 * red + 0.587 * green + 0.114 * blue;
            sketch.0[1][place] = -0.1687 * red - 0.3313 * green + 0.5 * blue;
            sketch.0[2][place] = 0.5 * red - 0.4187 * green - 0.0813 * blue;
        }
        Ok(sketch)
    }
}

/// How well two photos match where they do best, one slid over the other:
/// 1 for the same picture, about 0 for pictures with nothing in common.
pub fn likeness(a: &Sketch, b: &Sketch) -> f64 {
    let mut best = 0.0f32;
    for down in -DOWN..=DOWN {
        for across in -ACROSS..=ACROSS {
            best = best.max(match_at(a, b, across, down));
        }
    }
    f64::from(best)
}

/// The correlation of what two photos share once the second is moved.
fn match_at(a: &Sketch, b: &Sketch, across: isize, down: isize) -> f32 {
    // What stays in both: from where in each, and how much.
    let shared = |moved: isize, size: usize| {
        let (from_a, from_b) = (moved.max(0) as usize, (-moved).max(0) as usize);
        (from_a, from_b, size - moved.unsigned_abs())
    };
    let (left_a, left_b, width) = shared(across, WIDTH);
    let (top_a, top_b, height) = shared(down, HEIGHT);
    let count = (width * height) as f32;
    let (mut together, mut alone_a, mut alone_b) = (0.0, 0.0, 0.0);
    for ((a, b), weight) in a.0.iter().zip(&b.0).zip(WEIGHTS) {
        let (mut sum_a, mut sum_b, mut product, mut square_a, mut square_b) =
            (0.0, 0.0, 0.0, 0.0, 0.0);
        for row in 0..height {
            let a = &a[(top_a + row) * WIDTH + left_a..][..width];
            let b = &b[(top_b + row) * WIDTH + left_b..][..width];
            for (a, b) in a.iter().zip(b) {
                sum_a += a;
                sum_b += b;
                product += a * b;
                square_a += a * a;
                square_b += b * b;
            }
        }
        together += weight * (product - sum_a * sum_b / count);
        alone_a += weight * (square_a - sum_a * sum_a / count);
        alone_b += weight * (square_b - sum_b * sum_b / count);
    }
    // A picture of one colour matches nothing: there is nothing to match.
    if alone_a < 1.0 || alone_b < 1.0 {
        return 0.0;
    }
    together / (alone_a * alone_b).sqrt()
}

/// Whether photos that match this well look alike, when they may differ by
/// `difference` percent.
pub fn look_alike(likeness: f64, difference: u32) -> bool {
    // As good as whole: what is kept of a number has its last digits cut.
    likeness + 1e-4 >= 1.0 - f64::from(difference) / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bright disc on a darker ground that changes from side to side, as
    /// the camera frames it from `left`.
    fn scene(left: i32, disc: [u8; 3]) -> Pixels {
        let (width, height) = (360i32, 240i32);
        let mut rgb = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let (x, y) = (x + left, y);
                let inside = (x - 200).pow(2) + (y - 120).pow(2) < 60 * 60;
                let ground = [40 + (x / 6) as u8, 60, 90 - (y / 6) as u8];
                rgb.extend(if inside { disc } else { ground });
            }
        }
        Pixels {
            width: width as u32,
            height: height as u32,
            rgb,
        }
    }

    fn sketch(left: i32, disc: [u8; 3]) -> Sketch {
        Sketch::of(scene(left, disc)).unwrap()
    }

    #[test]
    fn a_photo_framed_a_little_to_the_side_still_looks_alike() {
        let red = [220, 60, 50];
        let first = sketch(0, red);

        assert!(likeness(&first, &sketch(0, red)) > 0.999);
        // Moved by a sixth of its width.
        let moved = likeness(&first, &sketch(60, red));
        assert!(moved > 0.95, "{moved}");
    }

    #[test]
    fn another_scene_and_an_empty_one_do_not_look_alike() {
        let first = sketch(0, [220, 60, 50]);

        let other = likeness(&first, &sketch(0, [40, 200, 230]));
        assert!(!look_alike(other, USUAL_DIFFERENCE), "{other}");
        let grey = Sketch::of(Pixels {
            width: 30,
            height: 20,
            rgb: vec![128; 30 * 20 * 3],
        });
        assert_eq!(likeness(&first, &grey.unwrap()), 0.0);
    }

    #[test]
    fn photos_look_alike_up_to_the_difference_allowed() {
        assert!(look_alike(0.66, 34));
        assert!(!look_alike(0.65, 34));
        assert!(look_alike(1.0, 0));
        assert!(!look_alike(0.99, 0));
    }
}
