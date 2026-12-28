//! Color spaces and the functions some of them are given by, as far as it
//! takes to tell what color something is.

use crate::object::Object;

/// How numbers stand for a color.
#[derive(Clone)]
pub(crate) enum Color {
    Gray,
    Rgb,
    Cmyk,
    Lab,
    /// Numbers of colors of another space, in a table.
    Indexed(Box<Color>, Vec<u8>),
    /// Amounts of inks, which a function turns into another space.
    Inks(Box<Color>, Function),
}

/// Spaces inside spaces deeper than this are malformed.
const DEPTH: usize = 8;

impl Color {
    /// The space a content stream calls `name`.
    pub fn named(name: &[u8], resources: &Object) -> Option<Self> {
        Self::device(name).or_else(|| {
            let space = resources.get("ColorSpace")?.get(name)?;
            Self::of(&space, 0)
        })
    }

    fn device(name: &[u8]) -> Option<Self> {
        Some(match name {
            b"DeviceGray" | b"G" | b"CalGray" => Self::Gray,
            b"DeviceRGB" | b"RGB" | b"CalRGB" => Self::Rgb,
            b"DeviceCMYK" | b"CMYK" => Self::Cmyk,
            _ => return None,
        })
    }

    fn of(space: &Object, depth: usize) -> Option<Self> {
        if depth > DEPTH {
            return None;
        }
        if let Some(name) = space.name() {
            return Self::device(&name);
        }
        let family = space.at(0)?.name()?;
        match &family[..] {
            b"ICCBased" => {
                let profile = space.at(1)?;
                match profile.get("N").and_then(|count| count.int()) {
                    Some(1) => Some(Self::Gray),
                    Some(3) => Some(Self::Rgb),
                    Some(4) => Some(Self::Cmyk),
                    _ => Self::of(&profile.get("Alternate")?, depth + 1),
                }
            }
            b"Lab" => Some(Self::Lab),
            b"Indexed" | b"I" => {
                let table = space.at(3)?;
                let table = match table.is_stream() {
                    true => table.stream().ok()?,
                    false => table.bytes()?,
                };
                let base = Self::of(&space.at(1)?, depth + 1)?;
                Some(Self::Indexed(Box::new(base), table))
            }
            b"Separation" | b"DeviceN" => {
                let base = Self::of(&space.at(2)?, depth + 1)?;
                let function = Function::of(&space.at(3)?, depth)?;
                Some(Self::Inks(Box::new(base), function))
            }
            name => Self::device(name),
        }
    }

    fn components(&self) -> usize {
        match self {
            Self::Gray | Self::Indexed(..) => 1,
            Self::Rgb | Self::Lab => 3,
            Self::Cmyk => 4,
            Self::Inks(..) => usize::MAX,
        }
    }

    /// The color as red, green and blue, each 0 to 1.
    pub fn rgb(&self, values: &[f64]) -> Option<[f32; 3]> {
        let unit = |value: f64| value.clamp(0.0, 1.0) as f32;
        match (self, values) {
            (Self::Gray, [gray, ..]) => Some([unit(*gray); 3]),
            (Self::Rgb, [red, green, blue, ..]) => Some([unit(*red), unit(*green), unit(*blue)]),
            (Self::Cmyk, [cyan, magenta, yellow, key, ..]) => {
                let ink = |ink: f64| unit(1.0 - (ink + key).min(1.0));
                Some([ink(*cyan), ink(*magenta), ink(*yellow)])
            }
            (Self::Lab, [light, a, b, ..]) => {
                let middle = (light + 16.0) / 116.0;
                let from = |value: f64| match value > 6.0 / 29.0 {
                    true => value.powi(3),
                    false => 3.0 * (6.0_f64 / 29.0).powi(2) * (value - 4.0 / 29.0),
                };
                let (x, y, z) = (
                    0.9505 * from(middle + a / 500.0),
                    from(middle),
                    1.089 * from(middle - b / 200.0),
                );
                let curve = |value: f64| unit(value.clamp(0.0, 1.0).powf(1.0 / 2.2));
                Some([
                    curve(3.2406 * x - 1.5372 * y - 0.4986 * z),
                    curve(-0.9689 * x + 1.8758 * y + 0.0415 * z),
                    curve(0.0557 * x - 0.204 * y + 1.057 * z),
                ])
            }
            (Self::Indexed(base, table), [index, ..]) => {
                let count = base.components().min(32);
                let start = index.max(0.0) as usize * count;
                let entry = table.get(start..start + count)?;
                let values: Vec<f64> = entry.iter().map(|byte| f64::from(*byte) / 255.0).collect();
                base.rgb(&values)
            }
            (Self::Inks(base, function), values) => base.rgb(&function.at(values)?),
            _ => None,
        }
    }
}

/// A function of numbers, of the kinds that need no program to run.
#[derive(Clone)]
pub(crate) enum Function {
    /// A table of samples: how many along each input, the values of each,
    /// and the range of each output.
    Sampled {
        sizes: Vec<usize>,
        samples: Vec<f64>,
        ranges: Vec<f64>,
    },
    Exponential {
        from: Vec<f64>,
        to: Vec<f64>,
        power: f64,
    },
    /// One after the other along the input, with where each begins.
    Stitched {
        parts: Vec<Function>,
        bounds: Vec<f64>,
        encode: Vec<f64>,
    },
    /// One for each output.
    Each(Vec<Function>),
}

impl Function {
    fn of(object: &Object, depth: usize) -> Option<Self> {
        if depth > DEPTH {
            return None;
        }
        let all = |list: Option<Object>| -> Option<Vec<Function>> {
            list?
                .items()
                .iter()
                .map(|function| Self::of(function, depth + 1))
                .collect()
        };
        if object.is_array() {
            return Some(Self::Each(all(Some(object.clone()))?));
        }
        let numbers = |key: &str| object.get(key).map(|list| list.all_numbers());
        match object.get("FunctionType")?.int()? {
            0 => {
                let sizes: Vec<usize> =
                    numbers("Size")?.iter().map(|size| *size as usize).collect();
                let ranges = numbers("Range")?;
                let bits = object.get("BitsPerSample")?.int()? as usize;
                if !matches!(bits, 8 | 16) {
                    return None;
                }
                let data = object.stream().ok()?;
                let samples = match bits {
                    8 => data.iter().map(|byte| f64::from(*byte) / 255.0).collect(),
                    _ => data
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|pair| f64::from(u16::from_be_bytes(*pair)) / 65535.0)
                        .collect(),
                };
                Some(Self::Sampled {
                    sizes,
                    samples,
                    ranges,
                })
            }
            2 => Some(Self::Exponential {
                from: numbers("C0").unwrap_or_else(|| vec![0.0]),
                to: numbers("C1").unwrap_or_else(|| vec![1.0]),
                power: object.get("N")?.real()?,
            }),
            3 => {
                let domain = numbers("Domain")?;
                let mut bounds = vec![*domain.first()?];
                bounds.extend(numbers("Bounds")?);
                bounds.push(*domain.get(1)?);
                Some(Self::Stitched {
                    parts: all(object.get("Functions"))?,
                    bounds,
                    encode: numbers("Encode")?,
                })
            }
            _ => None,
        }
    }

    pub fn at(&self, inputs: &[f64]) -> Option<Vec<f64>> {
        let first = *inputs.first()?;
        match self {
            // The nearest sample is near enough.
            Self::Sampled {
                sizes,
                samples,
                ranges,
            } => {
                let (mut place, mut step) = (0, 1);
                for (size, input) in sizes.iter().zip(inputs) {
                    let last = size.saturating_sub(1);
                    place += (input.clamp(0.0, 1.0) * last as f64).round() as usize * step;
                    step *= size;
                }
                let count = ranges.len() / 2;
                (0..count)
                    .map(|output| {
                        let sample = samples.get(place * count + output)?;
                        let (low, high) = (ranges[output * 2], ranges[output * 2 + 1]);
                        Some(low + sample * (high - low))
                    })
                    .collect()
            }
            Self::Exponential { from, to, power } => {
                let share = first.clamp(0.0, 1.0).powf(*power);
                let between = |(from, to): (&f64, &f64)| from + share * (to - from);
                Some(from.iter().zip(to).map(between).collect())
            }
            Self::Stitched {
                parts,
                bounds,
                encode,
            } => {
                let last = parts.len().checked_sub(1)?;
                let part = (0..last)
                    .find(|part| first < bounds[part + 1])
                    .unwrap_or(last);
                let (low, high) = (*bounds.get(part)?, *bounds.get(part + 1)?);
                let (from, to) = (*encode.get(part * 2)?, *encode.get(part * 2 + 1)?);
                let share = match high > low {
                    true => ((first - low) / (high - low)).clamp(0.0, 1.0),
                    false => 0.0,
                };
                parts[part].at(&[from + share * (to - from)])
            }
            Self::Each(parts) => parts
                .iter()
                .map(|part| part.at(inputs)?.first().copied())
                .collect(),
        }
    }
}
