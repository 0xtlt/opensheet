//! Points, sizes and rectangles in logical pixels (PrismSDK's points).

use std::fmt;
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

/// A length in logical pixels: PrismSDK lays out and draws in points, one
/// logical pixel each.
#[derive(Clone, Copy, Default, PartialEq, PartialOrd)]
#[repr(transparent)]
pub struct Pixels(pub f32);

/// `px(12.)`: twelve logical pixels.
pub const fn px(value: f32) -> Pixels {
    Pixels(value)
}

impl Pixels {
    pub const ZERO: Pixels = Pixels(0.);
    pub const MAX: Pixels = Pixels(f32::MAX);
    pub const MIN: Pixels = Pixels(f32::MIN);

    pub fn floor(self) -> Self {
        Pixels(self.0.floor())
    }
    pub fn ceil(self) -> Self {
        Pixels(self.0.ceil())
    }
    pub fn round(self) -> Self {
        Pixels(self.0.round())
    }
    pub fn abs(self) -> Self {
        Pixels(self.0.abs())
    }
    pub fn max(self, other: Self) -> Self {
        Pixels(self.0.max(other.0))
    }
    pub fn min(self, other: Self) -> Self {
        Pixels(self.0.min(other.0))
    }
    pub fn clamp(self, min: Self, max: Self) -> Self {
        Pixels(self.0.clamp(min.0, max.0))
    }
    pub fn signum(self) -> f32 {
        self.0.signum()
    }
    pub fn is_zero(self) -> bool {
        self.0 == 0.
    }
    pub fn as_f32(self) -> f32 {
        self.0
    }
    pub fn to_f64(self) -> f64 {
        self.0 as f64
    }
    pub fn scale(self, factor: f32) -> ScaledPixels {
        ScaledPixels(self.0 * factor)
    }
    pub fn pow(self, e: f32) -> Self {
        Pixels(self.0.powf(e))
    }
}

/// Pixels times the display's scale factor.
#[derive(Clone, Copy, Default, Debug, PartialEq, PartialOrd)]
pub struct ScaledPixels(pub f32);

impl fmt::Debug for Pixels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} px", self.0)
    }
}

impl fmt::Display for Pixels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}px", self.0)
    }
}

impl From<Pixels> for f32 {
    fn from(p: Pixels) -> f32 {
        p.0
    }
}
impl From<Pixels> for f64 {
    fn from(p: Pixels) -> f64 {
        p.0 as f64
    }
}
impl From<f32> for Pixels {
    fn from(v: f32) -> Pixels {
        Pixels(v)
    }
}
impl From<f64> for Pixels {
    fn from(v: f64) -> Pixels {
        Pixels(v as f32)
    }
}
impl From<i32> for Pixels {
    fn from(v: i32) -> Pixels {
        Pixels(v as f32)
    }
}
impl From<u32> for Pixels {
    fn from(v: u32) -> Pixels {
        Pixels(v as f32)
    }
}
impl From<usize> for Pixels {
    fn from(v: usize) -> Pixels {
        Pixels(v as f32)
    }
}

impl Eq for Pixels {}
impl Ord for Pixels {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}
impl std::hash::Hash for Pixels {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state)
    }
}

macro_rules! px_ops {
    ($($tr:ident $m:ident $op:tt),*) => {$(
        impl $tr for Pixels {
            type Output = Pixels;
            fn $m(self, rhs: Pixels) -> Pixels { Pixels(self.0 $op rhs.0) }
        }
    )*};
}
px_ops!(Add add +, Sub sub -);

impl Mul<f32> for Pixels {
    type Output = Pixels;
    fn mul(self, rhs: f32) -> Pixels {
        Pixels(self.0 * rhs)
    }
}
impl Mul<Pixels> for f32 {
    type Output = Pixels;
    fn mul(self, rhs: Pixels) -> Pixels {
        Pixels(self * rhs.0)
    }
}
impl Mul<usize> for Pixels {
    type Output = Pixels;
    fn mul(self, rhs: usize) -> Pixels {
        Pixels(self.0 * rhs as f32)
    }
}
impl Mul<Pixels> for Pixels {
    type Output = Pixels;
    fn mul(self, rhs: Pixels) -> Pixels {
        Pixels(self.0 * rhs.0)
    }
}
impl Div<f32> for Pixels {
    type Output = Pixels;
    fn div(self, rhs: f32) -> Pixels {
        Pixels(self.0 / rhs)
    }
}
impl Div<Pixels> for Pixels {
    type Output = f32;
    fn div(self, rhs: Pixels) -> f32 {
        self.0 / rhs.0
    }
}
impl Neg for Pixels {
    type Output = Pixels;
    fn neg(self) -> Pixels {
        Pixels(-self.0)
    }
}
impl AddAssign for Pixels {
    fn add_assign(&mut self, rhs: Pixels) {
        self.0 += rhs.0
    }
}
impl SubAssign for Pixels {
    fn sub_assign(&mut self, rhs: Pixels) {
        self.0 -= rhs.0
    }
}
impl MulAssign<f32> for Pixels {
    fn mul_assign(&mut self, rhs: f32) {
        self.0 *= rhs
    }
}
impl DivAssign<f32> for Pixels {
    fn div_assign(&mut self, rhs: f32) {
        self.0 /= rhs
    }
}
impl std::iter::Sum for Pixels {
    fn sum<I: Iterator<Item = Pixels>>(iter: I) -> Pixels {
        Pixels(iter.map(|p| p.0).sum())
    }
}

/// Root em units (16 px each).
#[derive(Clone, Copy, Default, Debug, PartialEq, PartialOrd)]
pub struct Rems(pub f32);

pub fn rems(value: f32) -> Rems {
    Rems(value)
}

impl Rems {
    pub fn to_pixels(self, rem_size: Pixels) -> Pixels {
        Pixels(self.0 * rem_size.0)
    }
}

/// Degrees or radians for rotations.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Radians(pub f32);

pub fn radians(value: f32) -> Radians {
    Radians(value)
}

/// A point.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash, PartialOrd)]
pub struct Point<T> {
    pub x: T,
    pub y: T,
}

pub const fn point<T>(x: T, y: T) -> Point<T> {
    Point { x, y }
}

impl<T> Point<T> {
    pub const fn new(x: T, y: T) -> Self {
        Point { x, y }
    }
    pub fn map<U>(&self, f: impl Fn(T) -> U) -> Point<U>
    where
        T: Clone,
    {
        Point {
            x: f(self.x.clone()),
            y: f(self.y.clone()),
        }
    }
}

impl Point<Pixels> {
    pub fn max(&self, other: &Self) -> Self {
        point(self.x.max(other.x), self.y.max(other.y))
    }
    pub fn min(&self, other: &Self) -> Self {
        point(self.x.min(other.x), self.y.min(other.y))
    }
    pub fn clamp(&self, min: &Self, max: &Self) -> Self {
        self.max(min).min(max)
    }
    pub fn scale(&self, factor: f32) -> Point<ScaledPixels> {
        point(self.x.scale(factor), self.y.scale(factor))
    }
    pub fn magnitude(&self) -> f64 {
        ((self.x.0 as f64).powi(2) + (self.y.0 as f64).powi(2)).sqrt()
    }
}

impl<T: Add<Output = T>> Add for Point<T> {
    type Output = Point<T>;
    fn add(self, rhs: Self) -> Self {
        point(self.x + rhs.x, self.y + rhs.y)
    }
}
impl<T: Sub<Output = T>> Sub for Point<T> {
    type Output = Point<T>;
    fn sub(self, rhs: Self) -> Self {
        point(self.x - rhs.x, self.y - rhs.y)
    }
}
impl<T: AddAssign> AddAssign for Point<T> {
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.y += rhs.y;
    }
}
impl<T: SubAssign> SubAssign for Point<T> {
    fn sub_assign(&mut self, rhs: Self) {
        self.x -= rhs.x;
        self.y -= rhs.y;
    }
}
impl<T: Mul<f32, Output = T>> Mul<f32> for Point<T> {
    type Output = Point<T>;
    fn mul(self, rhs: f32) -> Self {
        point(self.x * rhs, self.y * rhs)
    }
}
impl<T: Div<f32, Output = T>> Div<f32> for Point<T> {
    type Output = Point<T>;
    fn div(self, rhs: f32) -> Self {
        point(self.x / rhs, self.y / rhs)
    }
}
impl<T: Neg<Output = T>> Neg for Point<T> {
    type Output = Point<T>;
    fn neg(self) -> Self {
        point(-self.x, -self.y)
    }
}

/// A size.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub struct Size<T> {
    pub width: T,
    pub height: T,
}

pub const fn size<T>(width: T, height: T) -> Size<T> {
    Size { width, height }
}

impl<T> Size<T> {
    pub const fn new(width: T, height: T) -> Self {
        Size { width, height }
    }
    pub fn map<U>(&self, f: impl Fn(T) -> U) -> Size<U>
    where
        T: Clone,
    {
        Size {
            width: f(self.width.clone()),
            height: f(self.height.clone()),
        }
    }
}

impl Size<Pixels> {
    pub fn max(&self, other: &Self) -> Self {
        size(self.width.max(other.width), self.height.max(other.height))
    }
    pub fn min(&self, other: &Self) -> Self {
        size(self.width.min(other.width), self.height.min(other.height))
    }
    pub fn full() -> Size<super::style::Length> {
        size(
            super::style::relative(1.).into(),
            super::style::relative(1.).into(),
        )
    }
}

impl<T: Mul<f32, Output = T>> Mul<f32> for Size<T> {
    type Output = Size<T>;
    fn mul(self, rhs: f32) -> Self {
        size(self.width * rhs, self.height * rhs)
    }
}
impl<T: Div<f32, Output = T>> Div<f32> for Size<T> {
    type Output = Size<T>;
    fn div(self, rhs: f32) -> Self {
        size(self.width / rhs, self.height / rhs)
    }
}
impl<T: Add<Output = T>> Add for Size<T> {
    type Output = Size<T>;
    fn add(self, rhs: Self) -> Self {
        size(self.width + rhs.width, self.height + rhs.height)
    }
}
impl<T: Sub<Output = T>> Sub for Size<T> {
    type Output = Size<T>;
    fn sub(self, rhs: Self) -> Self {
        size(self.width - rhs.width, self.height - rhs.height)
    }
}

impl From<Size<Pixels>> for Size<super::style::Length> {
    fn from(s: Size<Pixels>) -> Self {
        size(s.width.into(), s.height.into())
    }
}
impl From<Size<Pixels>> for Size<super::style::AvailableSpace> {
    fn from(s: Size<Pixels>) -> Self {
        size(
            super::style::AvailableSpace::Definite(s.width),
            super::style::AvailableSpace::Definite(s.height),
        )
    }
}

/// A rectangle: its top-left corner and size.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub struct Bounds<T> {
    pub origin: Point<T>,
    pub size: Size<T>,
}

pub fn bounds<T>(origin: Point<T>, size: Size<T>) -> Bounds<T> {
    Bounds { origin, size }
}

impl Bounds<Pixels> {
    pub fn new(origin: Point<Pixels>, size: Size<Pixels>) -> Self {
        Bounds { origin, size }
    }

    pub fn from_corners(a: Point<Pixels>, b: Point<Pixels>) -> Self {
        let origin = point(a.x.min(b.x), a.y.min(b.y));
        let end = point(a.x.max(b.x), a.y.max(b.y));
        Bounds {
            origin,
            size: size(end.x - origin.x, end.y - origin.y),
        }
    }

    pub fn from_corner_and_size(corner: Corner, origin: Point<Pixels>, sz: Size<Pixels>) -> Self {
        let origin = match corner {
            Corner::TopLeft => origin,
            Corner::TopRight => point(origin.x - sz.width, origin.y),
            Corner::BottomLeft => point(origin.x, origin.y - sz.height),
            Corner::BottomRight => point(origin.x - sz.width, origin.y - sz.height),
        };
        Bounds { origin, size: sz }
    }

    /// A rectangle of `size` centered in the screen (PrismSDK places
    /// windows itself: centered on a 1440 × 900 area).
    pub fn centered(_display: Option<()>, sz: Size<Pixels>, _cx: &crate::App) -> Self {
        let screen = size(px(1440.), px(900.));
        Bounds {
            origin: point(
                (screen.width - sz.width).max(px(0.)) / 2.,
                (screen.height - sz.height).max(px(0.)) / 2.,
            ),
            size: sz,
        }
    }

    pub fn left(&self) -> Pixels {
        self.origin.x
    }
    pub fn right(&self) -> Pixels {
        self.origin.x + self.size.width
    }
    pub fn top(&self) -> Pixels {
        self.origin.y
    }
    pub fn bottom(&self) -> Pixels {
        self.origin.y + self.size.height
    }
    pub fn top_left(&self) -> Point<Pixels> {
        self.origin
    }
    pub fn top_right(&self) -> Point<Pixels> {
        point(self.right(), self.top())
    }
    pub fn bottom_left(&self) -> Point<Pixels> {
        point(self.left(), self.bottom())
    }
    pub fn bottom_right(&self) -> Point<Pixels> {
        point(self.right(), self.bottom())
    }
    pub fn corner(&self, corner: Corner) -> Point<Pixels> {
        match corner {
            Corner::TopLeft => self.top_left(),
            Corner::TopRight => self.top_right(),
            Corner::BottomLeft => self.bottom_left(),
            Corner::BottomRight => self.bottom_right(),
        }
    }
    pub fn center(&self) -> Point<Pixels> {
        point(
            self.origin.x + self.size.width / 2.,
            self.origin.y + self.size.height / 2.,
        )
    }
    pub fn contains(&self, p: &Point<Pixels>) -> bool {
        p.x >= self.left() && p.x < self.right() && p.y >= self.top() && p.y < self.bottom()
    }
    pub fn intersects(&self, other: &Self) -> bool {
        self.left() < other.right()
            && other.left() < self.right()
            && self.top() < other.bottom()
            && other.top() < self.bottom()
    }
    pub fn intersect(&self, other: &Self) -> Self {
        let l = self.left().max(other.left());
        let t = self.top().max(other.top());
        let r = self.right().min(other.right()).max(l);
        let b = self.bottom().min(other.bottom()).max(t);
        Bounds::from_corners(point(l, t), point(r, b))
    }
    pub fn union(&self, other: &Self) -> Self {
        Bounds::from_corners(
            point(self.left().min(other.left()), self.top().min(other.top())),
            point(
                self.right().max(other.right()),
                self.bottom().max(other.bottom()),
            ),
        )
    }
    pub fn dilate(&self, amount: Pixels) -> Self {
        Bounds {
            origin: point(self.origin.x - amount, self.origin.y - amount),
            size: size(
                self.size.width + amount * 2.,
                self.size.height + amount * 2.,
            ),
        }
    }
    pub fn inset(&self, amount: Pixels) -> Self {
        self.dilate(-amount)
    }
    pub fn extend(&self, edges: Edges<Pixels>) -> Self {
        Bounds {
            origin: point(self.origin.x - edges.left, self.origin.y - edges.top),
            size: size(
                self.size.width + edges.left + edges.right,
                self.size.height + edges.top + edges.bottom,
            ),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.size.width.0 <= 0. || self.size.height.0 <= 0.
    }
    pub fn offset(&self, by: Point<Pixels>) -> Self {
        Bounds {
            origin: self.origin + by,
            size: self.size,
        }
    }
    pub fn localize(&self, p: &Point<Pixels>) -> Option<Point<Pixels>> {
        self.contains(p).then(|| *p - self.origin)
    }
    pub fn scale(&self, factor: f32) -> Bounds<ScaledPixels> {
        Bounds {
            origin: self.origin.scale(factor),
            size: size(
                self.size.width.scale(factor),
                self.size.height.scale(factor),
            ),
        }
    }
}

/// A corner of a rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Values for the four sides of a box.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Edges<T> {
    pub top: T,
    pub right: T,
    pub bottom: T,
    pub left: T,
}

impl<T: Clone> Edges<T> {
    pub fn all(value: T) -> Self {
        Edges {
            top: value.clone(),
            right: value.clone(),
            bottom: value.clone(),
            left: value,
        }
    }
}

/// Values for the four corners of a box.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Corners<T> {
    pub top_left: T,
    pub top_right: T,
    pub bottom_right: T,
    pub bottom_left: T,
}

impl<T: Clone> Corners<T> {
    pub fn all(value: T) -> Self {
        Corners {
            top_left: value.clone(),
            top_right: value.clone(),
            bottom_right: value.clone(),
            bottom_left: value,
        }
    }
}

/// An axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// A 2D transform (used by `paint_svg` / images: kept for compatibility,
/// PrismSDK drawings are axis-aligned here).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransformationMatrix {
    pub rotation_scale: [[f32; 2]; 2],
    pub translation: [f32; 2],
}

impl TransformationMatrix {
    pub fn unit() -> Self {
        TransformationMatrix {
            rotation_scale: [[1., 0.], [0., 1.]],
            translation: [0., 0.],
        }
    }
    pub fn translate(mut self, point: Point<ScaledPixels>) -> Self {
        let m = self.rotation_scale;
        self.translation[0] += m[0][0] * point.x.0 + m[0][1] * point.y.0;
        self.translation[1] += m[1][0] * point.x.0 + m[1][1] * point.y.0;
        self
    }
    pub fn rotate(self, angle: Radians) -> Self {
        let (s, c) = angle.0.sin_cos();
        let m = self.rotation_scale;
        TransformationMatrix {
            rotation_scale: [
                [m[0][0] * c + m[0][1] * s, -m[0][0] * s + m[0][1] * c],
                [m[1][0] * c + m[1][1] * s, -m[1][0] * s + m[1][1] * c],
            ],
            translation: self.translation,
        }
    }
}

impl Default for TransformationMatrix {
    fn default() -> Self {
        Self::unit()
    }
}

/// A clip rectangle for painting.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct ContentMask<P> {
    pub bounds: Bounds<P>,
}

impl From<Pixels> for Corners<Pixels> {
    fn from(v: Pixels) -> Self {
        Corners::all(v)
    }
}
impl From<f32> for Corners<Pixels> {
    fn from(v: f32) -> Self {
        Corners::all(px(v))
    }
}
impl From<Pixels> for Edges<Pixels> {
    fn from(v: Pixels) -> Self {
        Edges::all(v)
    }
}
impl From<f32> for Edges<Pixels> {
    fn from(v: f32) -> Self {
        Edges::all(px(v))
    }
}

impl std::ops::Neg for Rems {
    type Output = Rems;
    fn neg(self) -> Rems {
        Rems(-self.0)
    }
}

impl std::ops::Add<Point<Pixels>> for Bounds<Pixels> {
    type Output = Bounds<Pixels>;
    fn add(self, by: Point<Pixels>) -> Bounds<Pixels> {
        Bounds {
            origin: self.origin + by,
            size: self.size,
        }
    }
}
