//! The tiny icon of each level of the quality of a photo. They are drawn
//! rather than read from files: most stand over photos, among the bars and
//! the web, which are drawn too.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use gtk::cairo::{Context, LineCap, LineJoin};
use gtk::prelude::*;
use rangee_core::quality::LEVELS;

/// The side of the square each icon is described in.
const GRID: f64 = 16.0;

fn line(context: &Context, points: &[(f64, f64)]) {
    context.new_sub_path();
    for &(x, y) in points {
        context.line_to(x, y);
    }
}

fn circle(context: &Context, (x, y): (f64, f64), radius: f64) {
    context.new_sub_path();
    context.arc(x, y, radius, 0.0, TAU);
}

/// The outline of an eye of this half width, around the middle.
fn eye(context: &Context, half: f64) {
    let high = half * 1.05;
    context.move_to(8.0 - half, 8.0);
    context.curve_to(
        8.0 - half / 2.0,
        8.0 - high,
        8.0 + half / 2.0,
        8.0 - high,
        8.0 + half,
        8.0,
    );
    context.curve_to(
        8.0 + half / 2.0,
        8.0 + high,
        8.0 - half / 2.0,
        8.0 + high,
        8.0 - half,
        8.0,
    );
    context.close_path();
}

/// The four corners of the frame of a viewfinder.
fn corners(context: &Context) {
    for (x, inwards) in [(1.5, 1.0), (14.5, -1.0)] {
        for (y, down) in [(1.5, 1.0), (14.5, -1.0)] {
            line(
                context,
                &[(x + 3.0 * inwards, y), (x, y), (x, y + 3.0 * down)],
            );
        }
    }
}

/// Draws the icon of a level, by its place in `rangee_core::quality::levels`,
/// in a square this large, with the colour the context has.
pub fn draw(context: &Context, index: usize, (left, top): (f64, f64), size: f64) {
    // Drawing into a widget only fails once the widget is gone.
    let _ = context.save();
    context.translate(left, top);
    context.scale(size / GRID, size / GRID);
    context.set_line_width(1.6);
    context.set_line_cap(LineCap::Round);
    context.set_line_join(LineJoin::Round);
    context.new_path();
    let fill = || {
        let _ = context.fill();
    };
    let stroke = || {
        let _ = context.stroke();
    };
    match index {
        // Sharpness: a point, one side of it filled.
        0 => {
            line(context, &[(8.0, 1.5), (14.5, 14.0), (1.5, 14.0)]);
            context.close_path();
            stroke();
            line(context, &[(8.0, 1.5), (14.5, 14.0), (8.0, 14.0)]);
            fill();
        }
        // The sharpest area: what a viewfinder aims at.
        1 => {
            corners(context);
            stroke();
            circle(context, (8.0, 8.0), 2.8);
            fill();
        }
        // The sharpness of the eyes: an eye the viewfinder aims at.
        2 => {
            corners(context);
            eye(context, 4.8);
            stroke();
            circle(context, (8.0, 8.0), 1.4);
            fill();
        }
        // A smile.
        3 => {
            circle(context, (8.0, 8.0), 6.7);
            stroke();
            context.new_sub_path();
            context.arc(8.0, 8.4, 3.4, 0.15 * PI, 0.85 * PI);
            stroke();
            circle(context, (5.6, 6.0), 1.1);
            circle(context, (10.4, 6.0), 1.1);
            fill();
        }
        // Eyes open.
        4 => {
            eye(context, 7.0);
            stroke();
            circle(context, (8.0, 8.0), 2.3);
            fill();
        }
        // Highlights kept: the sun.
        5 => {
            circle(context, (8.0, 8.0), 3.2);
            fill();
            for ray in 0..8 {
                let (down, across) = (TAU * f64::from(ray) / 8.0).sin_cos();
                line(
                    context,
                    &[
                        (8.0 + 5.4 * across, 8.0 + 5.4 * down),
                        (8.0 + 7.0 * across, 8.0 + 7.0 * down),
                    ],
                );
            }
            stroke();
        }
        // Shadows kept: the moon.
        6 => {
            context.arc(8.0, 8.0, 6.6, -FRAC_PI_2, PI);
            context.curve_to(5.0, 11.0, 10.5, 6.0, 8.0, 1.4);
            context.close_path();
            fill();
        }
        // Exposure: more, or less.
        7 => {
            line(context, &[(4.5, 1.5), (4.5, 7.5)]);
            line(context, &[(1.5, 4.5), (7.5, 4.5)]);
            line(context, &[(13.5, 2.5), (2.5, 13.5)]);
            line(context, &[(8.7, 12.0), (14.3, 12.0)]);
            stroke();
        }
        // Contrast: a disc, half of it filled.
        8 => {
            circle(context, (8.0, 8.0), 6.6);
            stroke();
            context.arc(8.0, 8.0, 6.6, -FRAC_PI_2, FRAC_PI_2);
            fill();
        }
        // Grain.
        9 => {
            for (x, y) in [
                (3.0, 3.0),
                (8.5, 2.2),
                (13.3, 4.4),
                (5.6, 7.0),
                (10.6, 8.2),
                (2.4, 11.2),
                (7.4, 12.6),
                (13.0, 13.0),
            ] {
                circle(context, (x, y), 1.4);
            }
            fill();
        }
        // Straight: the bubble of a spirit level.
        10 => {
            line(
                context,
                &[(1.2, 4.5), (14.8, 4.5), (14.8, 11.5), (1.2, 11.5)],
            );
            context.close_path();
            stroke();
            circle(context, (8.0, 8.0), 2.0);
            fill();
        }
        _ => unreachable!("there are {LEVELS} levels"),
    }
    let _ = context.restore();
}

/// The icon of a level, in the colour of the text around it.
pub fn picture(index: usize) -> gtk::DrawingArea {
    let drawn = gtk::DrawingArea::new();
    drawn.set_content_width(12);
    drawn.set_content_height(12);
    drawn.set_valign(gtk::Align::Center);
    drawn.set_draw_func(move |drawn, context, width, _| {
        context.set_source_color(&drawn.color());
        draw(context, index, (0.0, 0.0), f64::from(width));
    });
    drawn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_has_an_icon_of_its_own() {
        let drawn: Vec<Vec<u8>> = (0..LEVELS)
            .map(|index| {
                let mut surface =
                    gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 12, 12).unwrap();
                let context = Context::new(&surface).unwrap();
                draw(&context, index, (0.0, 0.0), 12.0);
                drop(context);
                surface.data().unwrap().to_vec()
            })
            .collect();
        for (index, icon) in drawn.iter().enumerate() {
            assert!(icon.iter().any(|byte| *byte > 0), "{index} is empty");
            assert!(!drawn[..index].contains(icon), "{index} is not its own");
        }
    }
}
