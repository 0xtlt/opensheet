//! Colors: GPUI's HSLA and RGBA, converted to PrismSDK's `Color` when drawn.

use std::fmt;

/// A color in RGBA, each channel `0.0..=1.0`.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl fmt::Debug for Rgba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "rgba({:.3}, {:.3}, {:.3}, {:.3})",
            self.r, self.g, self.b, self.a
        )
    }
}

/// `rgb(0xRRGGBB)`.
pub fn rgb(hex: u32) -> Rgba {
    Rgba {
        r: ((hex >> 16) & 0xFF) as f32 / 255.,
        g: ((hex >> 8) & 0xFF) as f32 / 255.,
        b: (hex & 0xFF) as f32 / 255.,
        a: 1.,
    }
}

/// `rgba(0xRRGGBBAA)`.
pub fn rgba(hex: u32) -> Rgba {
    Rgba {
        r: ((hex >> 24) & 0xFF) as f32 / 255.,
        g: ((hex >> 16) & 0xFF) as f32 / 255.,
        b: ((hex >> 8) & 0xFF) as f32 / 255.,
        a: (hex & 0xFF) as f32 / 255.,
    }
}

impl Rgba {
    pub fn blend(&self, other: Rgba) -> Rgba {
        if other.a >= 1. {
            return other;
        }
        let a = other.a;
        Rgba {
            r: self.r * (1. - a) + other.r * a,
            g: self.g * (1. - a) + other.g * a,
            b: self.b * (1. - a) + other.b * a,
            a: self.a,
        }
    }
}

/// A color in HSLA, each component `0.0..=1.0` (hue as a fraction of the
/// turn).
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Hsla {
    pub h: f32,
    pub s: f32,
    pub l: f32,
    pub a: f32,
}

impl fmt::Debug for Hsla {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let c = self.to_rgb();
        write!(f, "Hsla({:?})", c)
    }
}

impl Eq for Hsla {}
impl std::hash::Hash for Hsla {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        for v in [self.h, self.s, self.l, self.a] {
            v.to_bits().hash(state);
        }
    }
}
impl PartialOrd for Hsla {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Hsla {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.h, self.s, self.l, self.a)
            .partial_cmp(&(other.h, other.s, other.l, other.a))
            .unwrap_or(std::cmp::Ordering::Equal)
    }
}

pub fn hsla(h: f32, s: f32, l: f32, a: f32) -> Hsla {
    Hsla {
        h: h.clamp(0., 1.),
        s: s.clamp(0., 1.),
        l: l.clamp(0., 1.),
        a: a.clamp(0., 1.),
    }
}

pub fn black() -> Hsla {
    hsla(0., 0., 0., 1.)
}
pub fn white() -> Hsla {
    hsla(0., 0., 1., 1.)
}
pub fn transparent_black() -> Hsla {
    hsla(0., 0., 0., 0.)
}
pub fn transparent_white() -> Hsla {
    hsla(0., 0., 1., 0.)
}
pub fn red() -> Hsla {
    rgb(0xFF0000).into()
}
pub fn blue() -> Hsla {
    rgb(0x0000FF).into()
}
pub fn green() -> Hsla {
    rgb(0x00FF00).into()
}
pub fn yellow() -> Hsla {
    rgb(0xFFFF00).into()
}

impl Hsla {
    pub fn to_rgb(self) -> Rgba {
        let (h, s, l) = (self.h * 6., self.s, self.l);
        let c = (1. - (2. * l - 1.).abs()) * s;
        let x = c * (1. - ((h % 2.) - 1.).abs());
        let m = l - c / 2.;
        let (r, g, b) = match h as i32 {
            0 => (c, x, 0.),
            1 => (x, c, 0.),
            2 => (0., c, x),
            3 => (0., x, c),
            4 => (x, 0., c),
            _ => (c, 0., x),
        };
        Rgba {
            r: (r + m).clamp(0., 1.),
            g: (g + m).clamp(0., 1.),
            b: (b + m).clamp(0., 1.),
            a: self.a,
        }
    }
    pub fn opacity(&self, factor: f32) -> Hsla {
        Hsla {
            a: self.a * factor.clamp(0., 1.),
            ..*self
        }
    }
    pub fn alpha(&self, a: f32) -> Hsla {
        Hsla { a, ..*self }
    }
    pub fn fade_out(&mut self, factor: f32) {
        self.a *= 1. - factor.clamp(0., 1.);
    }
    pub fn is_transparent(&self) -> bool {
        self.a == 0.
    }
    pub fn is_opaque(&self) -> bool {
        self.a >= 1.
    }
    pub fn grayscale(&self) -> Hsla {
        Hsla { s: 0., ..*self }
    }
    pub fn blend(self, other: Hsla) -> Hsla {
        self.to_rgb().blend(other.to_rgb()).into()
    }
    pub fn black() -> Hsla {
        black()
    }
    pub fn white() -> Hsla {
        white()
    }
    pub fn transparent_black() -> Hsla {
        transparent_black()
    }

    /// The PrismSDK color.
    pub fn to_prism(self) -> prism::Color {
        let c = self.to_rgb();
        prism::Color {
            r: c.r,
            g: c.g,
            b: c.b,
            a: c.a,
            dark: None,
        }
    }
}

impl From<Rgba> for Hsla {
    fn from(c: Rgba) -> Hsla {
        let max = c.r.max(c.g).max(c.b);
        let min = c.r.min(c.g).min(c.b);
        let l = (max + min) / 2.;
        if max == min {
            return Hsla {
                h: 0.,
                s: 0.,
                l,
                a: c.a,
            };
        }
        let d = max - min;
        let s = if l > 0.5 {
            d / (2. - max - min)
        } else {
            d / (max + min)
        };
        let h = if max == c.r {
            (c.g - c.b) / d + if c.g < c.b { 6. } else { 0. }
        } else if max == c.g {
            (c.b - c.r) / d + 2.
        } else {
            (c.r - c.g) / d + 4.
        } / 6.;
        Hsla { h, s, l, a: c.a }
    }
}

impl From<Hsla> for Rgba {
    fn from(c: Hsla) -> Rgba {
        c.to_rgb()
    }
}

impl From<u32> for Rgba {
    fn from(hex: u32) -> Rgba {
        rgb(hex)
    }
}

impl From<u32> for Hsla {
    fn from(hex: u32) -> Hsla {
        rgb(hex).into()
    }
}

impl Rgba {
    pub fn to_prism(self) -> prism::Color {
        prism::Color {
            r: self.r,
            g: self.g,
            b: self.b,
            a: self.a,
            dark: None,
        }
    }
}

/// A stop of a linear gradient.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LinearColorStop {
    pub color: Hsla,
    pub percentage: f32,
}

pub fn linear_color_stop(color: impl Into<Hsla>, percentage: f32) -> LinearColorStop {
    LinearColorStop {
        color: color.into(),
        percentage,
    }
}

/// What fills a box or a path: one color, or a linear gradient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Background {
    Solid(Hsla),
    LinearGradient {
        angle: f32,
        stops: [LinearColorStop; 2],
    },
}

impl Default for Background {
    fn default() -> Self {
        Background::Solid(transparent_black())
    }
}

impl Background {
    pub fn is_transparent(&self) -> bool {
        match self {
            Background::Solid(c) => c.a == 0.,
            Background::LinearGradient { stops, .. } => stops.iter().all(|s| s.color.a == 0.),
        }
    }
    /// The color a renderer without gradients uses.
    pub fn solid(&self) -> Hsla {
        match self {
            Background::Solid(c) => *c,
            Background::LinearGradient { stops, .. } => stops[0].color,
        }
    }
    pub fn opacity(&self, factor: f32) -> Background {
        match *self {
            Background::Solid(c) => Background::Solid(c.opacity(factor)),
            Background::LinearGradient { angle, stops } => Background::LinearGradient {
                angle,
                stops: stops.map(|s| LinearColorStop {
                    color: s.color.opacity(factor),
                    ..s
                }),
            },
        }
    }
}

pub fn linear_gradient(angle: f32, from: LinearColorStop, to: LinearColorStop) -> Background {
    Background::LinearGradient {
        angle,
        stops: [from, to],
    }
}

/// A solid fill.
pub fn solid_background(color: impl Into<Hsla>) -> Background {
    Background::Solid(color.into())
}

impl From<Hsla> for Background {
    fn from(c: Hsla) -> Background {
        Background::Solid(c)
    }
}
impl From<Rgba> for Background {
    fn from(c: Rgba) -> Background {
        Background::Solid(c.into())
    }
}
