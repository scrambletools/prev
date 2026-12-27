//! What the erasers take off freehand ink as the pointer sweeps over it:
//! the circle eraser cuts out the part of each stroke it passes over, the
//! stroke eraser takes the strokes it touches whole.
//!
//! The way strokes are cut is adapted from Cove
//! (<https://github.com/AOE-234/cove>, AGPL-3.0-or-later), a fork of prev
//! by AOE-234.

use prev_pdf::annotation::{Annotation, Kind};
use prev_pdf::geometry::{Point, Rect};

use super::markup::{self, Eraser};

/// The circle eraser's sizes: its diameter in page points.
pub const SIZES: [f32; 4] = [6.0, 12.0, 24.0, 48.0];
pub const DEFAULT_SIZE: f32 = 12.0;
/// What is left of a stroke between two cuts goes when it is shorter than
/// this, in points: it would show as a speck.
const SHORTEST: f32 = 0.5;

/// What is left of an annotation after a sweep that touched it.
#[derive(Debug, Clone, PartialEq)]
pub enum Erased {
    /// Some of its ink, under the same id and in the same style.
    Part(Box<Annotation>),
    All,
}

/// Erases `annotation` along the pointer's way from `a` to `b`, with
/// `reach` points of reach around it. `None` leaves it as it is: it is not
/// ink, or the sweep missed it.
pub fn erase(
    annotation: &Annotation,
    eraser: Eraser,
    a: Point,
    b: Point,
    reach: f32,
) -> Option<Erased> {
    let Kind::Ink(strokes) = &annotation.kind else {
        return None;
    };
    // Ink is as wide as its line, so the eraser meets it that much sooner.
    let half_width = annotation.style.line_width.max(0.0) / 2.0;
    let reach = reach + half_width;
    let mut touched = false;
    let mut kept: Vec<Vec<Point>> = Vec::with_capacity(strokes.len());
    for stroke in strokes {
        match cut(stroke, a, b, reach) {
            None => kept.push(stroke.clone()),
            Some(pieces) => {
                touched = true;
                if eraser == Eraser::Circle {
                    kept.extend(pieces);
                }
            }
        }
    }
    if !touched {
        return None;
    }
    let Some(bounds) = kept
        .iter()
        .filter(|stroke| !stroke.is_empty())
        .map(|stroke| markup::bounds(stroke))
        .reduce(|a, b| a.union(&b))
    else {
        return Some(Erased::All);
    };
    let mut left = annotation.clone();
    left.kind = Kind::Ink(kept);
    left.rect = Rect::new(
        bounds.x0 - half_width,
        bounds.y0 - half_width,
        bounds.x1 + half_width,
        bounds.y1 + half_width,
    );
    Some(Erased::Part(Box::new(left)))
}

/// The pieces of a stroke outside the sweep from `a` to `b`, or `None`
/// when the sweep misses it.
fn cut(stroke: &[Point], a: Point, b: Point, reach: f32) -> Option<Vec<Vec<Point>>> {
    // A dot has no length to cut.
    if let Some(first) = stroke.first()
        && stroke.iter().all(|point| point == first)
    {
        return crossing(*first, *first, a, b, reach).map(|_| Vec::new());
    }
    let mut touched = false;
    let mut pieces = Vec::new();
    let mut piece: Vec<Point> = Vec::new();
    for pair in stroke.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        if piece.is_empty() {
            piece.push(from);
        }
        let Some((enter, leave)) = crossing(from, to, a, b, reach) else {
            piece.push(to);
            continue;
        };
        touched = true;
        if enter > 0.0 {
            piece.push(between(from, to, enter));
        }
        finish(&mut piece, &mut pieces);
        if leave < 1.0 {
            piece.extend([between(from, to, leave), to]);
        }
    }
    finish(&mut piece, &mut pieces);
    touched.then_some(pieces)
}

/// Ends a piece at a cut, keeping it when there is enough of it to see.
fn finish(piece: &mut Vec<Point>, pieces: &mut Vec<Vec<Point>>) {
    let piece = std::mem::take(piece);
    let length: f32 = piece
        .windows(2)
        .map(|pair| (pair[1].x - pair[0].x).hypot(pair[1].y - pair[0].y))
        .sum();
    if length >= SHORTEST {
        pieces.push(piece);
    }
}

fn between(from: Point, to: Point, t: f64) -> Point {
    let mix = |from: f32, to: f32| (f64::from(from) + f64::from(to - from) * t) as f32;
    Point::new(mix(from.x, to.x), mix(from.y, to.y))
}

/// The part of the line `from`..`to` within `reach` of the line `a`..`b`,
/// as fractions of its length. What a circle sweeps over is a band with a
/// circle at each end, which is convex, so the line is in it at most once.
fn crossing(from: Point, to: Point, a: Point, b: Point, reach: f32) -> Option<(f64, f64)> {
    let reach = f64::from(reach);
    let vector = |from: Point, to: Point| {
        (
            f64::from(to.x) - f64::from(from.x),
            f64::from(to.y) - f64::from(from.y),
        )
    };
    let dot = |a: (f64, f64), b: (f64, f64)| a.0 * b.0 + a.1 * b.1;
    let cross = |a: (f64, f64), b: (f64, f64)| a.0 * b.1 - a.1 * b.0;
    let line = vector(from, to);
    let sweep = vector(a, b);
    let (line_squared, sweep_squared) = (dot(line, line), dot(sweep, sweep));

    let mut found: Option<(f64, f64)> = None;
    let mut include = |low: f64, high: f64| {
        let (low, high) = (low.max(0.0), high.min(1.0));
        // A line that only touches the edge is not cut, but a dot, which
        // has no length, is in when it is in at all.
        if low < high {
            found = Some(match found {
                Some((enter, leave)) => (enter.min(low), leave.max(high)),
                None => (low, high),
            });
        }
    };
    for end in [a, b] {
        let to_end = vector(from, end);
        if line_squared == 0.0 {
            if dot(to_end, to_end) <= reach * reach {
                include(0.0, 1.0);
            }
            continue;
        }
        let middle = dot(to_end, line);
        let inside = reach * reach * line_squared - cross(to_end, line).powi(2);
        if inside > 0.0 {
            let half = inside.sqrt();
            include(
                (middle - half) / line_squared,
                (middle + half) / line_squared,
            );
        }
    }
    if sweep_squared > 0.0 {
        // Where a value running from `start` by `change` is within bounds.
        let within = |start: f64, change: f64, low: f64, high: f64| {
            if change == 0.0 {
                return (low <= start && start <= high).then_some((0.0, 1.0));
            }
            let (first, last) = ((low - start) / change, (high - start) / change);
            Some((first.min(last), first.max(last)))
        };
        let start = vector(a, from);
        let width = reach * sweep_squared.sqrt();
        let along = within(dot(start, sweep), dot(line, sweep), 0.0, sweep_squared);
        let across = within(cross(sweep, start), cross(sweep, line), -width, width);
        if let (Some(along), Some(across)) = (along, across) {
            include(along.0.max(across.0), along.1.min(across.1));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const CIRCLE: Eraser = Eraser::Circle;

    fn ink(strokes: Vec<Vec<Point>>) -> Annotation {
        let points: Vec<Point> = strokes.iter().flatten().copied().collect();
        let mut ink = Annotation::new("ink", Kind::Ink(strokes), markup::bounds(&points));
        ink.style.line_width = 2.0;
        ink.style.dashed = true;
        ink
    }

    fn line(y: f32) -> Vec<Point> {
        vec![Point::new(0.0, y), Point::new(100.0, y)]
    }

    fn strokes(erased: Option<Erased>) -> Vec<Vec<Point>> {
        match erased {
            Some(Erased::Part(left)) => match left.kind {
                Kind::Ink(strokes) => strokes,
                kind => panic!("not ink: {kind:?}"),
            },
            other => panic!("not cut in part: {other:?}"),
        }
    }

    #[test]
    fn the_circle_splits_a_stroke_it_crosses() {
        let before = ink(vec![line(50.0)]);
        // One quick swipe, with no pointer position on the stroke itself.
        let (a, b) = (Point::new(50.0, 0.0), Point::new(50.0, 100.0));
        let Some(Erased::Part(after)) = erase(&before, CIRCLE, a, b, 9.0) else {
            panic!("not cut");
        };
        assert_eq!((&after.id, after.style), (&before.id, before.style));
        // The cut leaves room for the ends' own round width, 1 point here.
        assert_eq!(after.rect, Rect::new(-1.0, 49.0, 101.0, 51.0));
        let pieces = strokes(Some(Erased::Part(after)));
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces[0][0], Point::new(0.0, 50.0));
        assert!((pieces[0][1].x - 40.0).abs() < 0.001, "{pieces:?}");
        assert!((pieces[1][0].x - 60.0).abs() < 0.001, "{pieces:?}");
        assert_eq!(pieces[1][1], Point::new(100.0, 50.0));
    }

    #[test]
    fn the_circle_trims_an_end_and_keeps_what_it_misses() {
        let before = ink(vec![line(50.0), line(80.0)]);
        let end = Point::new(100.0, 50.0);
        let pieces = strokes(erase(&before, CIRCLE, end, end, 9.0));
        assert_eq!(pieces.len(), 2);
        assert!((pieces[0][1].x - 90.0).abs() < 0.001, "{pieces:?}");
        assert_eq!(pieces[1], line(80.0));
        let away = Point::new(50.0, 65.0);
        assert_eq!(erase(&before, CIRCLE, away, away, 9.0), None);
    }

    #[test]
    fn a_swept_over_annotation_is_gone() {
        let before = ink(vec![line(50.0), vec![Point::new(20.0, 52.0); 2]]);
        let (a, b) = (Point::new(-5.0, 50.0), Point::new(105.0, 50.0));
        assert_eq!(erase(&before, CIRCLE, a, b, 9.0), Some(Erased::All));
        // So is one of which only a speck would be left.
        let (a, b) = (Point::new(0.0, 50.0), Point::new(89.8, 50.0));
        assert_eq!(
            erase(&ink(vec![line(50.0)]), CIRCLE, a, b, 9.0),
            Some(Erased::All)
        );
    }

    #[test]
    fn the_stroke_eraser_takes_whole_strokes() {
        let before = ink(vec![line(50.0), line(80.0)]);
        let (a, b) = (Point::new(50.0, 40.0), Point::new(50.0, 60.0));
        let left = strokes(erase(&before, Eraser::Stroke, a, b, 4.0));
        assert_eq!(left, [line(80.0)]);
        let (a, b) = (Point::new(50.0, 40.0), Point::new(50.0, 90.0));
        assert_eq!(erase(&before, Eraser::Stroke, a, b, 4.0), Some(Erased::All));
    }

    #[test]
    fn dots_go_when_touched() {
        for dot in [
            vec![Point::new(10.0, 10.0)],
            vec![Point::new(10.0, 10.0); 2],
        ] {
            let before = ink(vec![dot]);
            let near = Point::new(14.0, 10.0);
            assert_eq!(erase(&before, CIRCLE, near, near, 4.0), Some(Erased::All));
            let away = Point::new(20.0, 10.0);
            assert_eq!(erase(&before, CIRCLE, away, away, 4.0), None);
            // In the middle of a swipe, too.
            let (a, b) = (Point::new(-50.0, 12.0), Point::new(50.0, 12.0));
            assert_eq!(erase(&before, CIRCLE, a, b, 4.0), Some(Erased::All));
        }
    }

    #[test]
    fn only_ink_is_erased() {
        let square = Annotation::new("sq", Kind::Square, Rect::new(0.0, 0.0, 50.0, 50.0));
        let (a, b) = (Point::new(-10.0, 25.0), Point::new(60.0, 25.0));
        for eraser in [CIRCLE, Eraser::Stroke] {
            assert_eq!(erase(&square, eraser, a, b, 9.0), None);
        }
    }

    /// The cut's ends agree with measuring the distance along the line.
    #[test]
    fn crossings_match_the_distance() {
        let mut seed = 0x2545_f491_u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % 2000) as f32 / 10.0 - 100.0
        };
        let distance = |point: Point, a: Point, b: Point| {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let length = dx * dx + dy * dy;
            let t = if length == 0.0 {
                0.0
            } else {
                (((point.x - a.x) * dx + (point.y - a.y) * dy) / length).clamp(0.0, 1.0)
            };
            (point.x - a.x - t * dx).hypot(point.y - a.y - t * dy)
        };
        for index in 0..2000 {
            let (from, to) = (Point::new(next(), next()), Point::new(next(), next()));
            let a = Point::new(next(), next());
            let b = if index % 5 == 0 {
                a
            } else {
                Point::new(next(), next())
            };
            let reach = 5.0 + next().abs() / 4.0;
            let found = crossing(from, to, a, b, reach);
            for step in 0..=100 {
                let t = f64::from(step) / 100.0;
                let away = distance(between(from, to, t), a, b);
                if (away - reach).abs() < 0.01 {
                    continue;
                }
                let inside = found.is_some_and(|(enter, leave)| enter <= t && t <= leave);
                assert_eq!(inside, away < reach, "{from:?}..{to:?} at {t}: {found:?}");
            }
        }
    }
}
