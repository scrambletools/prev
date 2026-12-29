//! Taking drawn strokes away with an eraser.

use crate::geometry::Point;

/// What an eraser takes away of the strokes it goes over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Erase {
    /// The part of a stroke that it covers.
    Part,
    /// The whole stroke.
    Whole,
}

/// A round eraser moved over a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Eraser {
    pub erase: Erase,
    pub moves: Vec<Move>,
}

/// A straight move of an eraser; one that starts and ends at the same
/// point is the eraser put down there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    pub from: Point,
    pub to: Point,
    pub radius: f32,
}

/// What is left shorter than this, in points, goes too: a dot at the edge
/// of the eraser that nobody would see as part of the drawing.
const CRUMB: f32 = 0.05;

impl Eraser {
    /// What is left of `strokes`, drawn `width` wide, or `None` if the
    /// eraser misses them all.
    pub(crate) fn apply(&self, strokes: &[Vec<Point>], width: f32) -> Option<Vec<Vec<Point>>> {
        // The ink reaches half its width beyond the line it is drawn along.
        let room = width.max(0.0) / 2.0;
        let mut touched = false;
        let mut left = Vec::with_capacity(strokes.len());
        for stroke in strokes {
            let mut pieces = vec![stroke.clone()];
            for step in &self.moves {
                let mut next = Vec::with_capacity(pieces.len());
                for piece in pieces {
                    match cut(&piece, step.from, step.to, step.radius + room) {
                        Some(cut) => {
                            touched = true;
                            next.extend(cut);
                        }
                        None => next.push(piece),
                    }
                }
                pieces = next;
            }
            let whole = pieces.len() == 1 && pieces[0] == *stroke;
            if whole || self.erase == Erase::Part {
                left.extend(pieces);
            }
        }
        touched.then_some(left)
    }
}

/// What is left of `stroke` when everything within `reach` of the line
/// between `from` and `to` goes; `None` if that is nothing.
fn cut(stroke: &[Point], from: Point, to: Point, reach: f32) -> Option<Vec<Vec<Point>>> {
    if let [dot] = stroke {
        covered(*dot, *dot, from, to, reach)?;
        return Some(Vec::new());
    }
    // Most strokes are nowhere near.
    let (left, right) = (from.x.min(to.x) - reach, from.x.max(to.x) + reach);
    let (top, bottom) = (from.y.min(to.y) - reach, from.y.max(to.y) + reach);
    let outside = |low: f32, high: f32, value: fn(&Point) -> f32| {
        stroke.iter().all(|point| value(point) < low)
            || stroke.iter().all(|point| value(point) > high)
    };
    if outside(left, right, |point| point.x) || outside(top, bottom, |point| point.y) {
        return None;
    }
    let mut touched = false;
    let mut pieces = Vec::new();
    let mut piece: Vec<Point> = stroke.first().copied().into_iter().collect();
    for (start, end) in stroke.iter().zip(stroke.iter().skip(1)) {
        let Some((enter, leave)) = covered(*start, *end, from, to, reach) else {
            piece.push(*end);
            continue;
        };
        touched = true;
        if enter > 0.0 {
            piece.push(between(*start, *end, enter));
            pieces.push(std::mem::take(&mut piece));
        }
        piece.clear();
        if leave < 1.0 {
            piece.extend([between(*start, *end, leave), *end]);
        }
    }
    pieces.push(piece);
    pieces.retain(|piece| length(piece) > CRUMB);
    touched.then_some(pieces)
}

fn between(start: Point, end: Point, at: f32) -> Point {
    Point::new(
        start.x + (end.x - start.x) * at,
        start.y + (end.y - start.y) * at,
    )
}

fn length(piece: &[Point]) -> f32 {
    piece
        .iter()
        .zip(piece.iter().skip(1))
        .map(|(a, b)| (b.x - a.x).hypot(b.y - a.y))
        .sum()
}

/// The part of the line `start` to `end`, from 0 to 1 along it, closer
/// than `reach` to the line `from` to `to`. What is that close is a round
/// ended bar, which a line enters and leaves just once.
fn covered(start: Point, end: Point, from: Point, to: Point, reach: f32) -> Option<(f32, f32)> {
    let along = (end.x - start.x, end.y - start.y);
    let axis = (to.x - from.x, to.y - from.y);
    let length = axis.0.hypot(axis.1);
    let mut parts = vec![in_circle(start, along, from, reach)];
    if length > 0.0 {
        parts.push(in_circle(start, along, to, reach));
        // The bar between its ends: a band along it and one across it.
        let axis = (axis.0 / length, axis.1 / length);
        let offset = (start.x - from.x, start.y - from.y);
        let dot = |a: (f32, f32), b: (f32, f32)| a.0 * b.0 + a.1 * b.1;
        let normal = (-axis.1, axis.0);
        let lengthwise = in_band(dot(offset, axis), dot(along, axis), 0.0, length);
        let across = in_band(dot(offset, normal), dot(along, normal), -reach, reach);
        parts.push(
            lengthwise
                .zip(across)
                .map(|(a, b)| (a.0.max(b.0), a.1.min(b.1)))
                .filter(|(enter, leave)| enter < leave),
        );
    }
    let (enter, leave) = parts
        .into_iter()
        .flatten()
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))?;
    // A dot is there for all of its line, or not at all.
    if along == (0.0, 0.0) {
        return Some((0.0, 1.0));
    }
    let (enter, leave) = (enter.max(0.0), leave.min(1.0));
    (enter < leave).then_some((enter, leave))
}

/// Where the line from `start` going `along` is inside a circle.
fn in_circle(start: Point, along: (f32, f32), center: Point, radius: f32) -> Option<(f32, f32)> {
    let offset = (start.x - center.x, start.y - center.y);
    let a = along.0 * along.0 + along.1 * along.1;
    let half_b = offset.0 * along.0 + offset.1 * along.1;
    let c = offset.0 * offset.0 + offset.1 * offset.1 - radius * radius;
    if a == 0.0 {
        return (c < 0.0).then_some((f32::NEG_INFINITY, f32::INFINITY));
    }
    let root = (half_b * half_b - a * c).max(0.0).sqrt();
    (root > 0.0).then_some(((-half_b - root) / a, (-half_b + root) / a))
}

/// Where a value that starts at `start` and goes up by `along` is between
/// `low` and `high`.
fn in_band(start: f32, along: f32, low: f32, high: f32) -> Option<(f32, f32)> {
    if along == 0.0 {
        return (start > low && start < high).then_some((f32::NEG_INFINITY, f32::INFINITY));
    }
    let (a, b) = ((low - start) / along, (high - start) / along);
    Some((a.min(b), a.max(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(points: &[(f32, f32)]) -> Vec<Point> {
        points.iter().map(|(x, y)| Point::new(*x, *y)).collect()
    }

    fn eraser(erase: Erase, radius: f32, moves: &[[(f32, f32); 2]]) -> Eraser {
        let point = |(x, y)| Point::new(x, y);
        Eraser {
            erase,
            moves: moves
                .iter()
                .map(|[from, to]| Move {
                    from: point(*from),
                    to: point(*to),
                    radius,
                })
                .collect(),
        }
    }

    fn assert_near(left: &[Vec<Point>], expected: &[&[(f32, f32)]]) {
        assert_eq!(left.len(), expected.len(), "{left:?}");
        for (piece, expected) in left.iter().zip(expected) {
            assert_eq!(piece.len(), expected.len(), "{piece:?}");
            for (point, (x, y)) in piece.iter().zip(*expected) {
                let off = (point.x - x).hypot(point.y - y);
                assert!(off < 0.01, "{piece:?} is not {expected:?}");
            }
        }
    }

    #[test]
    fn a_stroke_cut_in_the_middle_becomes_two() {
        let strokes = [line(&[(0.0, 0.0), (100.0, 0.0)])];
        let here = [[(50.0, 0.0), (50.0, 0.0)]];
        // The ink around the line counts, so none is left under the circle.
        let left = eraser(Erase::Part, 9.0, &here).apply(&strokes, 2.0);
        assert_near(
            &left.unwrap(),
            &[&[(0.0, 0.0), (40.0, 0.0)], &[(60.0, 0.0), (100.0, 0.0)]],
        );
        assert_eq!(
            eraser(Erase::Whole, 9.0, &here).apply(&strokes, 2.0),
            Some(Vec::new())
        );
    }

    #[test]
    fn a_fast_move_erases_all_the_way() {
        // One long move down a ladder, faster than its rungs are apart.
        let rungs: Vec<_> = (1..=5)
            .map(|rung| line(&[(0.0, rung as f32 * 20.0), (100.0, rung as f32 * 20.0)]))
            .collect();
        let down = eraser(Erase::Part, 5.0, &[[(50.0, 0.0), (50.0, 90.0)]]);
        let left = down.apply(&rungs, 0.0).unwrap();
        assert_eq!(left.len(), 9, "four cut in two, and one not reached");
        assert_near(&left[..1], &[&[(0.0, 20.0), (45.0, 20.0)]]);
        // Along a stroke, at a slant, with room at the ends.
        let along = eraser(Erase::Part, 5.0, &[[(30.0, 2.0), (60.0, 2.0)]]);
        let left = along.apply(&[line(&[(0.0, 0.0), (100.0, 0.0)])], 0.0);
        let left = left.unwrap();
        assert!((left[0][1].x - (30.0 - 21.0_f32.sqrt())).abs() < 0.01);
        assert!((left[1][0].x - (60.0 + 21.0_f32.sqrt())).abs() < 0.01);
    }

    #[test]
    fn strokes_out_of_reach_stay() {
        let strokes = [line(&[(0.0, 0.0), (100.0, 0.0)]), line(&[(50.0, 30.0)])];
        for erase in [Erase::Part, Erase::Whole] {
            let near = eraser(erase, 5.0, &[[(-20.0, 10.0), (120.0, 10.0)]]);
            assert_eq!(near.apply(&strokes, 2.0), None);
            let dot = eraser(erase, 5.0, &[[(50.0, 34.0), (50.0, 34.0)]]);
            assert_eq!(dot.apply(&strokes, 2.0), Some(vec![strokes[0].clone()]));
        }
        assert_eq!(
            eraser(Erase::Part, 5.0, &[]).apply(&strokes, 2.0),
            None,
            "no moves"
        );
    }

    #[test]
    fn bends_and_ends_are_cut_where_the_circle_is() {
        // Over a corner, both sides of it go; over an end, that end.
        let corner = line(&[(0.0, 0.0), (50.0, 0.0), (50.0, 50.0)]);
        let left = eraser(Erase::Part, 10.0, &[[(50.0, 0.0), (50.0, 0.0)]])
            .apply(std::slice::from_ref(&corner), 0.0);
        assert_near(
            &left.unwrap(),
            &[&[(0.0, 0.0), (40.0, 0.0)], &[(50.0, 10.0), (50.0, 50.0)]],
        );
        let left = eraser(Erase::Part, 10.0, &[[(0.0, 0.0), (0.0, 0.0)]]).apply(&[corner], 0.0);
        assert_near(&left.unwrap(), &[&[(10.0, 0.0), (50.0, 0.0), (50.0, 50.0)]]);
        // Points on top of each other, and nothing but crumbs left.
        let odd = line(&[(0.0, 0.0), (0.0, 0.0), (10.01, 0.0)]);
        let left = eraser(Erase::Part, 10.0, &[[(0.0, 0.0), (0.0, 0.0)]]).apply(&[odd], 0.0);
        assert_eq!(left, Some(Vec::new()));
    }
}
