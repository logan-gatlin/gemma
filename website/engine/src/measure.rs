use std::ops::{Add, AddAssign, Div, Mul, MulAssign, Neg, Sub, SubAssign};

#[derive(
    Clone, Copy, Debug, Default, PartialEq, PartialOrd, serde::Deserialize, serde::Serialize,
)]
pub struct Pixels(f32);

pub const fn px(value: f32) -> Pixels {
    Pixels(value)
}

impl Pixels {
    pub fn max(self, other: Self) -> Self {
        Self(self.0.max(other.0))
    }

    pub fn min(self, other: Self) -> Self {
        Self(self.0.min(other.0))
    }

    pub fn ceil(self) -> Self {
        Self(self.0.ceil())
    }

    pub fn round(self) -> Self {
        Self(self.0.round())
    }

    pub fn abs(self) -> Self {
        Self(self.0.abs())
    }
}

impl From<Pixels> for f32 {
    fn from(value: Pixels) -> Self {
        value.0
    }
}

impl From<f32> for Pixels {
    fn from(value: f32) -> Self {
        Self(value)
    }
}

impl Add for Pixels {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

impl Sub for Pixels {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
}

impl Neg for Pixels {
    type Output = Self;

    fn neg(self) -> Self {
        Self(-self.0)
    }
}

impl AddAssign for Pixels {
    fn add_assign(&mut self, other: Self) {
        self.0 += other.0;
    }
}

impl SubAssign for Pixels {
    fn sub_assign(&mut self, other: Self) {
        self.0 -= other.0;
    }
}

impl Mul<f32> for Pixels {
    type Output = Self;

    fn mul(self, by: f32) -> Self {
        Self(self.0 * by)
    }
}

impl Div<f32> for Pixels {
    type Output = Self;

    fn div(self, by: f32) -> Self {
        Self(self.0 / by)
    }
}

impl Div for Pixels {
    type Output = f32;

    fn div(self, other: Self) -> f32 {
        self.0 / other.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct Point<T> {
    pub x: T,
    pub y: T,
}

pub const fn point<T>(x: T, y: T) -> Point<T> {
    Point { x, y }
}

impl Point<Pixels> {
    pub fn magnitude(&self) -> f64 {
        self.x.0.hypot(self.y.0) as f64
    }

    pub fn min(&self, other: &Self) -> Self {
        point(self.x.min(other.x), self.y.min(other.y))
    }

    pub fn max(&self, other: &Self) -> Self {
        point(self.x.max(other.x), self.y.max(other.y))
    }
}

impl<T: Add<Output = T>> Add for Point<T> {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        point(self.x + other.x, self.y + other.y)
    }
}

impl<T: Sub<Output = T>> Sub for Point<T> {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        point(self.x - other.x, self.y - other.y)
    }
}

impl<T: AddAssign> AddAssign for Point<T> {
    fn add_assign(&mut self, other: Self) {
        self.x += other.x;
        self.y += other.y;
    }
}

impl<T: Mul<f32, Output = T>> Mul<f32> for Point<T> {
    type Output = Self;

    fn mul(self, by: f32) -> Self {
        point(self.x * by, self.y * by)
    }
}

impl<T: Copy + Mul<f32, Output = T>> MulAssign<f32> for Point<T> {
    fn mul_assign(&mut self, by: f32) {
        *self = *self * by;
    }
}

impl<T: Div<f32, Output = T>> Div<f32> for Point<T> {
    type Output = Self;

    fn div(self, by: f32) -> Self {
        point(self.x / by, self.y / by)
    }
}

impl From<Point<Pixels>> for lyon_geom::Point<f32> {
    fn from(at: Point<Pixels>) -> Self {
        lyon_geom::point(at.x.0, at.y.0)
    }
}

impl From<lyon_geom::Point<f32>> for Point<Pixels> {
    fn from(at: lyon_geom::Point<f32>) -> Self {
        point(px(at.x), px(at.y))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct Size<T> {
    pub width: T,
    pub height: T,
}

pub const fn size<T>(width: T, height: T) -> Size<T> {
    Size { width, height }
}

impl<T> Size<T> {
    pub fn map<U>(self, f: impl Fn(T) -> U) -> Size<U> {
        size(f(self.width), f(self.height))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct Bounds<T> {
    pub origin: Point<T>,
    pub size: Size<T>,
}

impl Bounds<Pixels> {
    pub fn centered_at(center: Point<Pixels>, size: Size<Pixels>) -> Self {
        Self::new(center - point(size.width, size.height) * 0.5, size)
    }

    pub fn top_right(&self) -> Point<Pixels> {
        point(self.right(), self.top())
    }

    pub fn inset(&self, by: Pixels) -> Self {
        let shift = point(by, by);
        Self::from_corners(self.origin + shift, self.bottom_right() - shift)
    }

    pub fn dilate(&self, by: Pixels) -> Self {
        self.inset(-by)
    }

    pub fn union(&self, other: &Self) -> Self {
        Self::from_corners(
            self.origin.min(&other.origin),
            self.bottom_right().max(&other.bottom_right()),
        )
    }

    pub fn intersect(&self, other: &Self) -> Self {
        let start = self.origin.max(&other.origin);
        let end = self.bottom_right().min(&other.bottom_right()).max(&start);
        Self::from_corners(start, end)
    }

    pub fn new(origin: Point<Pixels>, size: Size<Pixels>) -> Self {
        Self { origin, size }
    }

    pub fn from_corners(from: Point<Pixels>, to: Point<Pixels>) -> Self {
        Self::new(from, size(to.x - from.x, to.y - from.y))
    }

    pub fn contains(&self, at: &Point<Pixels>) -> bool {
        let (from, to) = (self.origin, self.bottom_right());
        at.x >= from.x && at.x < to.x && at.y >= from.y && at.y < to.y
    }

    pub fn center(&self) -> Point<Pixels> {
        point(
            self.origin.x + self.size.width / 2.,
            self.origin.y + self.size.height / 2.,
        )
    }

    pub fn bottom_right(&self) -> Point<Pixels> {
        point(self.right(), self.bottom())
    }

    pub fn left(&self) -> Pixels {
        self.origin.x
    }

    pub fn top(&self) -> Pixels {
        self.origin.y
    }

    pub fn right(&self) -> Pixels {
        self.origin.x + self.size.width
    }

    pub fn bottom(&self) -> Pixels {
        self.origin.y + self.size.height
    }
}

impl Add<Point<Pixels>> for Bounds<Pixels> {
    type Output = Self;

    fn add(self, by: Point<Pixels>) -> Self {
        Self::new(self.origin + by, self.size)
    }
}
