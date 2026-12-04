//! Painting: quads, paths, text and images recorded while an element
//! paints, then turned into a PrismSDK vector drawing (`shape()`), which
//! the native backend draws (Core Graphics on macOS, cairo on Linux,
//! Direct2D/XAML on Windows).

use crate::color::{Background, Hsla, transparent_black};
use crate::geometry::{Bounds, Corners, Edges, Pixels, Point, Size, point, px};
use crate::style::{BorderStyle, Font, FontStyle};
use prism::shape as ps;
use std::sync::{Arc, OnceLock};

// ---------------------------------------------------------------------------
// Quads

#[derive(Clone, Debug, PartialEq)]
pub struct PaintQuad {
    pub bounds: Bounds<Pixels>,
    pub corner_radii: Corners<Pixels>,
    pub background: Background,
    pub border_widths: Edges<Pixels>,
    pub border_color: Hsla,
    pub border_style: BorderStyle,
}

impl PaintQuad {
    pub fn corner_radii(self, corner_radii: impl Into<Corners<Pixels>>) -> Self {
        PaintQuad {
            corner_radii: corner_radii.into(),
            ..self
        }
    }
    pub fn border_widths(self, border_widths: impl Into<Edges<Pixels>>) -> Self {
        PaintQuad {
            border_widths: border_widths.into(),
            ..self
        }
    }
    pub fn border_color(self, border_color: impl Into<Hsla>) -> Self {
        PaintQuad {
            border_color: border_color.into(),
            ..self
        }
    }
    pub fn background(self, background: impl Into<Background>) -> Self {
        PaintQuad {
            background: background.into(),
            ..self
        }
    }
}

pub fn quad(
    bounds: Bounds<Pixels>,
    corner_radii: impl Into<Corners<Pixels>>,
    background: impl Into<Background>,
    border_widths: impl Into<Edges<Pixels>>,
    border_color: impl Into<Hsla>,
    border_style: BorderStyle,
) -> PaintQuad {
    PaintQuad {
        bounds,
        corner_radii: corner_radii.into(),
        background: background.into(),
        border_widths: border_widths.into(),
        border_color: border_color.into(),
        border_style,
    }
}

pub fn fill(bounds: impl Into<Bounds<Pixels>>, background: impl Into<Background>) -> PaintQuad {
    PaintQuad {
        bounds: bounds.into(),
        corner_radii: Corners::all(px(0.)),
        background: background.into(),
        border_widths: Edges::all(px(0.)),
        border_color: transparent_black(),
        border_style: BorderStyle::default(),
    }
}

pub fn outline(
    bounds: impl Into<Bounds<Pixels>>,
    border_color: impl Into<Hsla>,
    border_style: BorderStyle,
) -> PaintQuad {
    PaintQuad {
        bounds: bounds.into(),
        corner_radii: Corners::all(px(0.)),
        background: transparent_black().into(),
        border_widths: Edges::all(px(1.)),
        border_color: border_color.into(),
        border_style,
    }
}

// ---------------------------------------------------------------------------
// Paths

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Seg {
    Move(Point<Pixels>),
    Line(Point<Pixels>),
    Cubic(Point<Pixels>, Point<Pixels>, Point<Pixels>),
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PathKind {
    Fill,
    Stroke(Pixels),
}

/// A built path, in window coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Path<P> {
    pub(crate) segs: Vec<Seg>,
    kind: PathKind,
    dash: Option<(f32, f32)>,
    _p: std::marker::PhantomData<P>,
}

impl Path<Pixels> {
    /// A path starting at `start` (filled).
    pub fn new(start: Point<Pixels>) -> Self {
        Path {
            segs: vec![Seg::Move(start)],
            kind: PathKind::Fill,
            dash: None,
            _p: std::marker::PhantomData,
        }
    }
    pub fn line_to(&mut self, to: Point<Pixels>) {
        self.segs.push(Seg::Line(to));
    }
    pub fn move_to(&mut self, to: Point<Pixels>) {
        self.segs.push(Seg::Move(to));
    }
    pub fn curve_to(&mut self, to: Point<Pixels>, ctrl: Point<Pixels>) {
        let from = self.current();
        self.segs.push(quadratic(from, ctrl, to));
    }
    fn current(&self) -> Point<Pixels> {
        for s in self.segs.iter().rev() {
            match s {
                Seg::Move(p) | Seg::Line(p) | Seg::Cubic(_, _, p) => return *p,
                Seg::Close => {}
            }
        }
        Point::default()
    }
    /// Moves every point by `by`.
    pub(crate) fn offset(&mut self, by: Point<Pixels>) {
        for s in &mut self.segs {
            *s = match *s {
                Seg::Move(p) => Seg::Move(p + by),
                Seg::Line(p) => Seg::Line(p + by),
                Seg::Cubic(a, b, c) => Seg::Cubic(a + by, b + by, c + by),
                Seg::Close => Seg::Close,
            };
        }
    }
    pub fn bounds(&self) -> Bounds<Pixels> {
        let mut pts = self.segs.iter().flat_map(|s| match s {
            Seg::Move(p) | Seg::Line(p) => vec![*p],
            Seg::Cubic(a, b, c) => vec![*a, *b, *c],
            Seg::Close => vec![],
        });
        let Some(first) = pts.next() else {
            return Bounds::default();
        };
        let (mut lo, mut hi) = (first, first);
        for p in pts {
            lo = lo.min(&p);
            hi = hi.max(&p);
        }
        Bounds::from_corners(lo, hi)
    }
}

fn quadratic(from: Point<Pixels>, ctrl: Point<Pixels>, to: Point<Pixels>) -> Seg {
    let c1 = from + (ctrl - from) * (2. / 3.);
    let c2 = to + (ctrl - to) * (2. / 3.);
    Seg::Cubic(c1, c2, to)
}

/// Builds a filled or stroked path.
#[derive(Clone, Debug)]
pub struct PathBuilder {
    segs: Vec<Seg>,
    kind: PathKind,
    dash: Option<(f32, f32)>,
    transform: Option<(Point<Pixels>, f32)>,
}

impl Default for PathBuilder {
    fn default() -> Self {
        Self::fill()
    }
}

impl PathBuilder {
    pub fn fill() -> Self {
        PathBuilder {
            segs: Vec::new(),
            kind: PathKind::Fill,
            dash: None,
            transform: None,
        }
    }
    pub fn stroke(width: Pixels) -> Self {
        PathBuilder {
            kind: PathKind::Stroke(width),
            ..Self::fill()
        }
    }
    /// Dashes: lengths of dash and gap.
    pub fn dash_array(mut self, lengths: &[Pixels]) -> Self {
        if let [dash, gap, ..] = lengths {
            self.dash = Some((dash.0, gap.0));
        } else if let [dash] = lengths {
            self.dash = Some((dash.0, dash.0));
        }
        self
    }
    pub fn with_style(self, _style: ()) -> Self {
        self
    }
    fn current(&self) -> Point<Pixels> {
        for s in self.segs.iter().rev() {
            match s {
                Seg::Move(p) | Seg::Line(p) | Seg::Cubic(_, _, p) => return *p,
                Seg::Close => {}
            }
        }
        Point::default()
    }
    pub fn move_to(&mut self, to: Point<Pixels>) {
        self.segs.push(Seg::Move(to));
    }
    pub fn line_to(&mut self, to: Point<Pixels>) {
        self.segs.push(Seg::Line(to));
    }
    /// A quadratic curve to `to` through `ctrl`.
    pub fn curve_to(&mut self, to: Point<Pixels>, ctrl: Point<Pixels>) {
        let from = self.current();
        self.segs.push(quadratic(from, ctrl, to));
    }
    pub fn cubic_bezier_to(
        &mut self,
        to: Point<Pixels>,
        control_a: Point<Pixels>,
        control_b: Point<Pixels>,
    ) {
        self.segs.push(Seg::Cubic(control_a, control_b, to));
    }
    /// An elliptical arc to `to` (SVG's arc).
    pub fn arc_to(
        &mut self,
        radii: Point<Pixels>,
        x_rotation: Pixels,
        large_arc: bool,
        sweep: bool,
        to: Point<Pixels>,
    ) {
        let from = self.current();
        for c in arc_to_cubics(from, radii, x_rotation.0, large_arc, sweep, to) {
            self.segs.push(c);
        }
    }
    pub fn add_polygon(&mut self, points: &[Point<Pixels>], closed: bool) {
        let mut it = points.iter();
        if let Some(first) = it.next() {
            self.segs.push(Seg::Move(*first));
            for p in it {
                self.segs.push(Seg::Line(*p));
            }
            if closed {
                self.segs.push(Seg::Close);
            }
        }
    }
    pub fn close(&mut self) {
        self.segs.push(Seg::Close);
    }
    pub fn translate(&mut self, by: Point<Pixels>) {
        let t = self.transform.get_or_insert((Point::default(), 1.));
        t.0 += by;
    }
    pub fn scale(&mut self, factor: f32) {
        let t = self.transform.get_or_insert((Point::default(), 1.));
        t.1 *= factor;
    }
    pub fn build(self) -> Result<Path<Pixels>, crate::text::anyhow_lite::Error> {
        let mut segs = self.segs;
        if let Some((by, k)) = self.transform {
            let f = |p: Point<Pixels>| point(p.x * k + by.x, p.y * k + by.y);
            for s in &mut segs {
                *s = match *s {
                    Seg::Move(p) => Seg::Move(f(p)),
                    Seg::Line(p) => Seg::Line(f(p)),
                    Seg::Cubic(a, b, c) => Seg::Cubic(f(a), f(b), f(c)),
                    Seg::Close => Seg::Close,
                };
            }
        }
        if segs.is_empty() {
            return Err(crate::text::anyhow_lite::Error("an empty path".into()));
        }
        Ok(Path {
            segs,
            kind: self.kind,
            dash: self.dash,
            _p: std::marker::PhantomData,
        })
    }
}

/// SVG arc → cubic Béziers.
fn arc_to_cubics(
    from: Point<Pixels>,
    radii: Point<Pixels>,
    rotation_deg: f32,
    large_arc: bool,
    sweep: bool,
    to: Point<Pixels>,
) -> Vec<Seg> {
    let (x1, y1, x2, y2) = (from.x.0, from.y.0, to.x.0, to.y.0);
    let (mut rx, mut ry) = (radii.x.0.abs(), radii.y.0.abs());
    if rx == 0. || ry == 0. || (x1 == x2 && y1 == y2) {
        return vec![Seg::Line(to)];
    }
    let phi = rotation_deg.to_radians();
    let (sp, cp) = phi.sin_cos();
    let dx = (x1 - x2) / 2.;
    let dy = (y1 - y2) / 2.;
    let x1p = cp * dx + sp * dy;
    let y1p = -sp * dx + cp * dy;
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1. {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let mut coef = (num / den).max(0.).sqrt();
    if large_arc == sweep {
        coef = -coef;
    }
    let cxp = coef * rx * y1p / ry;
    let cyp = -coef * ry * x1p / rx;
    let cx = cp * cxp - sp * cyp + (x1 + x2) / 2.;
    let cy = sp * cxp + cp * cyp + (y1 + y2) / 2.;
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| {
        let a = (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
        a
    };
    let t1 = angle(1., 0., (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dt = angle(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    if !sweep && dt > 0. {
        dt -= std::f32::consts::TAU;
    } else if sweep && dt < 0. {
        dt += std::f32::consts::TAU;
    }
    let n = (dt.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.) as usize;
    let step = dt / n as f32;
    let k = 4. / 3. * (step / 4.).tan();
    let mut out = Vec::with_capacity(n);
    let pt = |t: f32| {
        let (s, c) = t.sin_cos();
        (
            cx + rx * c * cp - ry * s * sp,
            cy + rx * c * sp + ry * s * cp,
        )
    };
    let dpt = |t: f32| {
        let (s, c) = t.sin_cos();
        (-rx * s * cp - ry * c * sp, -rx * s * sp + ry * c * cp)
    };
    for i in 0..n {
        let a = t1 + step * i as f32;
        let b = a + step;
        let (p0, d0) = (pt(a), dpt(a));
        let (p1, d1) = (pt(b), dpt(b));
        let c1 = point(px(p0.0 + k * d0.0), px(p0.1 + k * d0.1));
        let c2 = point(px(p1.0 - k * d1.0), px(p1.1 - k * d1.1));
        out.push(Seg::Cubic(c1, c2, point(px(p1.0), px(p1.1))));
    }
    out
}

// ---------------------------------------------------------------------------
// Images

/// An image format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Webp,
    Gif,
    Svg,
    Bmp,
    Tiff,
}

/// Device pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DevicePixels(pub i32);

impl From<DevicePixels> for i32 {
    fn from(d: DevicePixels) -> i32 {
        d.0
    }
}

/// Decoded frames, in blue, green, red, alpha order (GPUI's convention).
pub struct RenderImage {
    pub id: usize,
    frames: Vec<image::Frame>,
    png: OnceLock<String>,
}

impl std::fmt::Debug for RenderImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RenderImage({})", self.id)
    }
}

static NEXT_IMAGE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

impl RenderImage {
    pub fn new(frames: impl Into<Vec<image::Frame>>) -> Self {
        RenderImage {
            id: NEXT_IMAGE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            frames: frames.into(),
            png: OnceLock::new(),
        }
    }
    pub fn size(&self, frame_index: usize) -> Size<DevicePixels> {
        self.frames
            .get(frame_index)
            .map(|f| {
                let (w, h) = f.buffer().dimensions();
                Size {
                    width: DevicePixels(w as i32),
                    height: DevicePixels(h as i32),
                }
            })
            .unwrap_or_default()
    }
    pub fn as_bytes(&self, frame_index: usize) -> Option<&[u8]> {
        self.frames
            .get(frame_index)
            .map(|f| f.buffer().as_raw().as_slice())
    }
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }
    pub fn delay(&self, frame_index: usize) -> std::time::Duration {
        self.frames
            .get(frame_index)
            .map(|f| f.delay().into())
            .unwrap_or_default()
    }

    /// The first frame as a `data:` URL (PNG), made once.
    pub(crate) fn data_url(&self) -> &str {
        self.png.get_or_init(|| {
            let Some(frame) = self.frames.first() else {
                return String::new();
            };
            let mut rgba = frame.buffer().clone();
            for p in rgba.chunks_exact_mut(4) {
                p.swap(0, 2);
            }
            let mut out = std::io::Cursor::new(Vec::new());
            if image::DynamicImage::ImageRgba8(rgba)
                .write_to(&mut out, image::ImageFormat::Png)
                .is_err()
            {
                return String::new();
            }
            format!("data:image/png;base64,{}", base64_encode(out.get_ref()))
        })
    }
}

pub(crate) fn base64_encode(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// An encoded image (PNG, JPEG, SVG…).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Image {
    pub format: ImageFormat,
    pub bytes: Vec<u8>,
    pub id: u64,
}

impl Image {
    pub fn from_bytes(format: ImageFormat, bytes: Vec<u8>) -> Self {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        bytes.hash(&mut h);
        Image {
            format,
            id: h.finish(),
            bytes,
        }
    }
    pub fn format(&self) -> ImageFormat {
        self.format
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Decodes the image: raster formats into BGRA frames, SVG into
    /// premultiplied RGBA at its own size (as GPUI's renderer gives it).
    pub fn to_image_data(
        &self,
        svg_renderer: SvgRenderer,
    ) -> Result<Arc<RenderImage>, crate::text::anyhow_lite::Error> {
        let err = |e: String| crate::text::anyhow_lite::Error(e);
        if self.format == ImageFormat::Svg {
            let pixmap = svg_renderer.render_pixmap(&self.bytes, 1.)?;
            let (w, h) = (pixmap.width(), pixmap.height());
            let buffer = image::RgbaImage::from_raw(w, h, pixmap.take())
                .ok_or_else(|| err("an SVG of no size".into()))?;
            return Ok(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])));
        }
        let format = match self.format {
            ImageFormat::Png => image::ImageFormat::Png,
            ImageFormat::Jpeg => image::ImageFormat::Jpeg,
            ImageFormat::Webp => image::ImageFormat::WebP,
            ImageFormat::Gif => image::ImageFormat::Gif,
            ImageFormat::Bmp => image::ImageFormat::Bmp,
            ImageFormat::Tiff => image::ImageFormat::Tiff,
            ImageFormat::Svg => unreachable!(),
        };
        let decoded = image::load_from_memory_with_format(&self.bytes, format)
            .map_err(|e| err(e.to_string()))?;
        let mut rgba = decoded.into_rgba8();
        for p in rgba.chunks_exact_mut(4) {
            p.swap(0, 2);
        }
        Ok(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
    }
}

/// Renders SVG documents to pixels (resvg, with the system's fonts).
#[derive(Clone, Default)]
pub struct SvgRenderer {
    fonts: Arc<OnceLock<Arc<resvg::usvg::fontdb::Database>>>,
}

impl SvgRenderer {
    fn fonts(&self) -> Arc<resvg::usvg::fontdb::Database> {
        self.fonts
            .get_or_init(|| {
                let mut db = resvg::usvg::fontdb::Database::new();
                db.load_system_fonts();
                Arc::new(db)
            })
            .clone()
    }

    /// The SVG at `scale` times its size, premultiplied RGBA.
    pub fn render_pixmap(
        &self,
        bytes: &[u8],
        scale: f32,
    ) -> Result<resvg::tiny_skia::Pixmap, crate::text::anyhow_lite::Error> {
        let err = |e: String| crate::text::anyhow_lite::Error(e);
        let mut options = resvg::usvg::Options::default();
        options.fontdb = self.fonts();
        let tree = resvg::usvg::Tree::from_data(bytes, &options).map_err(|e| err(e.to_string()))?;
        let size = tree.size();
        let (w, h) = (
            (size.width() * scale).ceil().max(1.) as u32,
            (size.height() * scale).ceil().max(1.) as u32,
        );
        let mut pixmap =
            resvg::tiny_skia::Pixmap::new(w, h).ok_or_else(|| err("an SVG of no size".into()))?;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        Ok(pixmap)
    }

    /// An SVG drawn at `w` × `h` pixels in one color (an icon), as a PNG
    /// `data:` URL.
    pub(crate) fn tinted_png(&self, bytes: &[u8], w: u32, h: u32, color: Hsla) -> Option<String> {
        let mut options = resvg::usvg::Options::default();
        options.fontdb = self.fonts();
        let tree = resvg::usvg::Tree::from_data(bytes, &options).ok()?;
        let size = tree.size();
        let mut pixmap = resvg::tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(
                w as f32 / size.width(),
                h as f32 / size.height(),
            ),
            &mut pixmap.as_mut(),
        );
        let c = color.to_rgb();
        let mut rgba = image::RgbaImage::new(w.max(1), h.max(1));
        for (i, p) in pixmap.pixels().iter().enumerate() {
            let a = p.alpha() as f32 / 255. * c.a;
            let px = image::Rgba([
                (c.r * 255.) as u8,
                (c.g * 255.) as u8,
                (c.b * 255.) as u8,
                (a * 255.) as u8,
            ]);
            rgba.put_pixel(i as u32 % w.max(1), i as u32 / w.max(1), px);
        }
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(rgba)
            .write_to(&mut out, image::ImageFormat::Png)
            .ok()?;
        Some(format!(
            "data:image/png;base64,{}",
            base64_encode(out.get_ref())
        ))
    }
}

// ---------------------------------------------------------------------------
// Paint operations and their drawing

/// A line of text to paint (a run in one font).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TextOp {
    pub x: f32,
    pub baseline: f32,
    pub text: String,
    pub font: Font,
    pub size: f32,
    pub color: Hsla,
}

#[derive(Clone, Debug)]
pub(crate) enum PaintOp {
    Quad(PaintQuad),
    Path(Path<Pixels>, Background),
    Text(TextOp),
    Image {
        bounds: Bounds<Pixels>,
        url: String,
        radius: Pixels,
    },
    /// Starts drawing through a clip.
    PushClip(Bounds<Pixels>),
    PopClip,
}

/// Turns window-coordinate paint operations into a drawing in the frame
/// `frame` (a shape node's: coordinates are fractions of it).
pub(crate) fn to_drawing(ops: &[PaintOp], frame: Bounds<Pixels>) -> ps::Drawing {
    let (ox, oy) = (frame.origin.x.0, frame.origin.y.0);
    let (w, h) = (frame.size.width.0.max(0.01), frame.size.height.0.max(0.01));
    let fx = |x: f32| (x - ox) / w;
    let fy = |y: f32| (y - oy) / h;
    let fp = |p: Point<Pixels>| (fx(p.x.0), fy(p.y.0));
    let minside = w.min(h);
    // Maps points of the window to fractions of the frame (text, images).
    let to_frame: ps::Matrix = [1. / w, 0., 0., 1. / h, -ox / w, -oy / h];

    let mut stack: Vec<Vec<ps::Item>> = vec![Vec::new()];
    let mut clips: Vec<Bounds<Pixels>> = Vec::new();

    for op in ops {
        let items = stack.last_mut().unwrap();
        match op {
            PaintOp::PushClip(b) => {
                clips.push(*b);
                stack.push(Vec::new());
            }
            PaintOp::PopClip => {
                if stack.len() > 1 {
                    let inner = stack.pop().unwrap();
                    let b = clips.pop().unwrap();
                    let clip = rect_segments(
                        fx(b.left().0),
                        fy(b.top().0),
                        fx(b.right().0),
                        fy(b.bottom().0),
                    );
                    stack.last_mut().unwrap().push(ps::Item::Group(ps::Group {
                        clip: Some(ps::Clip {
                            segments: clip,
                            even_odd: false,
                        }),
                        items: inner,
                        ..Default::default()
                    }));
                }
            }
            PaintOp::Quad(q) => quad_items(q, &fx, &fy, minside, items),
            PaintOp::Path(path, bg) => {
                let mut segments = Vec::with_capacity(path.segs.len());
                for s in &path.segs {
                    segments.push(match *s {
                        Seg::Move(p) => {
                            let (x, y) = fp(p);
                            ps::Segment::Move(x, y)
                        }
                        Seg::Line(p) => {
                            let (x, y) = fp(p);
                            ps::Segment::Line(x, y)
                        }
                        Seg::Cubic(a, b, c) => {
                            let (a, b, c) = (fp(a), fp(b), fp(c));
                            ps::Segment::Cubic(a.0, a.1, b.0, b.1, c.0, c.1)
                        }
                        Seg::Close => ps::Segment::Close,
                    });
                }
                let color = bg.solid().to_prism();
                let mut p = ps::Path {
                    segments,
                    width: 1.,
                    ..Default::default()
                };
                match path.kind {
                    PathKind::Fill => p.fill = Some(color),
                    PathKind::Stroke(width) => {
                        p.stroke = Some(color);
                        p.width = width.0;
                        p.round = true;
                    }
                }
                p.dash = path.dash;
                items.push(ps::Item::Path(p));
            }
            PaintOp::Text(t) => {
                items.push(ps::Item::Text(ps::Text {
                    transform: to_frame,
                    x: t.x,
                    y: t.baseline,
                    anchor: ps::Anchor::Start,
                    baseline: ps::Baseline::Alphabetic,
                    runs: vec![ps::TextRun {
                        text: t.text.clone(),
                        family: crate::style::prism_family(&t.font.family),
                        size: t.size,
                        weight: t.font.weight.0.round().clamp(100., 900.) as u16,
                        italic: t.font.style != FontStyle::Normal,
                        spacing: 0.,
                        fill: t.color.to_prism(),
                        dx: 0.,
                        dy: 0.,
                    }],
                }));
            }
            PaintOp::Image {
                bounds,
                url,
                radius,
            } => {
                if url.is_empty() {
                    continue;
                }
                let img = ps::Item::Image(ps::Image {
                    transform: to_frame,
                    x: bounds.origin.x.0,
                    y: bounds.origin.y.0,
                    w: bounds.size.width.0,
                    h: bounds.size.height.0,
                    src: url.clone(),
                    fit: ps::Fit::Stretch,
                    align: (0.5, 0.5),
                    opacity: 1.,
                });
                if radius.0 > 0. {
                    let mut segs = Vec::new();
                    rounded_rect(
                        fx(bounds.left().0),
                        fy(bounds.top().0),
                        fx(bounds.right().0),
                        fy(bounds.bottom().0),
                        [radius.0 / minside; 4],
                        w,
                        h,
                        &mut segs,
                    );
                    items.push(ps::Item::Group(ps::Group {
                        clip: Some(ps::Clip {
                            segments: segs,
                            even_odd: false,
                        }),
                        items: vec![img],
                        ..Default::default()
                    }));
                } else {
                    items.push(img);
                }
            }
        }
    }
    // Clips left open.
    while stack.len() > 1 {
        let inner = stack.pop().unwrap();
        let b = clips.pop().unwrap();
        let clip = rect_segments(
            fx(b.left().0),
            fy(b.top().0),
            fx(b.right().0),
            fy(b.bottom().0),
        );
        stack.last_mut().unwrap().push(ps::Item::Group(ps::Group {
            clip: Some(ps::Clip {
                segments: clip,
                even_odd: false,
            }),
            items: inner,
            ..Default::default()
        }));
    }
    ps::Drawing {
        inset: (0., 0.),
        paths: Vec::new(),
        size: None,
        items: stack.pop().unwrap_or_default(),
    }
}

fn rect_segments(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<ps::Segment> {
    vec![
        ps::Segment::Move(x0, y0),
        ps::Segment::Line(x1, y0),
        ps::Segment::Line(x1, y1),
        ps::Segment::Line(x0, y1),
        ps::Segment::Close,
    ]
}

/// A rounded rectangle (radii as fractions of the smaller side, in the
/// order top-left, top-right, bottom-right, bottom-left).
#[allow(clippy::too_many_arguments)]
fn rounded_rect(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    r: [f32; 4],
    w: f32,
    h: f32,
    out: &mut Vec<ps::Segment>,
) {
    // Radii in frame fractions per axis.
    let side = w.min(h);
    let rx = |f: f32| f * side / w;
    let ry = |f: f32| f * side / h;
    let k = 0.552_284_8;
    let [tl, tr, br, bl] = r;
    out.push(ps::Segment::Move(x0 + rx(tl), y0));
    out.push(ps::Segment::Line(x1 - rx(tr), y0));
    if tr > 0. {
        out.push(ps::Segment::Cubic(
            x1 - rx(tr) * (1. - k),
            y0,
            x1,
            y0 + ry(tr) * (1. - k),
            x1,
            y0 + ry(tr),
        ));
    }
    out.push(ps::Segment::Line(x1, y1 - ry(br)));
    if br > 0. {
        out.push(ps::Segment::Cubic(
            x1,
            y1 - ry(br) * (1. - k),
            x1 - rx(br) * (1. - k),
            y1,
            x1 - rx(br),
            y1,
        ));
    }
    out.push(ps::Segment::Line(x0 + rx(bl), y1));
    if bl > 0. {
        out.push(ps::Segment::Cubic(
            x0 + rx(bl) * (1. - k),
            y1,
            x0,
            y1 - ry(bl) * (1. - k),
            x0,
            y1 - ry(bl),
        ));
    }
    out.push(ps::Segment::Line(x0, y0 + ry(tl)));
    if tl > 0. {
        out.push(ps::Segment::Cubic(
            x0,
            y0 + ry(tl) * (1. - k),
            x0 + rx(tl) * (1. - k),
            y0,
            x0 + rx(tl),
            y0,
        ));
    }
    out.push(ps::Segment::Close);
}

fn quad_items(
    q: &PaintQuad,
    fx: &dyn Fn(f32) -> f32,
    fy: &dyn Fn(f32) -> f32,
    minside: f32,
    items: &mut Vec<ps::Item>,
) {
    let b = q.bounds;
    if b.size.width.0 <= 0. || b.size.height.0 <= 0. {
        return;
    }
    let (x0, y0, x1, y1) = (
        fx(b.left().0),
        fy(b.top().0),
        fx(b.right().0),
        fy(b.bottom().0),
    );
    let c = q.corner_radii;
    let radii = [
        c.top_left.0,
        c.top_right.0,
        c.bottom_right.0,
        c.bottom_left.0,
    ];
    let rounded = radii.iter().any(|r| *r > 0.);
    // Frame width/height recovered from the mappings.
    let w = 1. / (fx(1.) - fx(0.));
    let h = 1. / (fy(1.) - fy(0.));
    let shape = |out: &mut Vec<ps::Segment>, x0: f32, y0: f32, x1: f32, y1: f32| {
        if rounded {
            rounded_rect(x0, y0, x1, y1, radii.map(|r| r / minside), w, h, out);
        } else {
            out.extend(rect_segments(x0, y0, x1, y1));
        }
    };
    if !q.background.is_transparent() {
        let mut segments = Vec::new();
        shape(&mut segments, x0, y0, x1, y1);
        let mut p = ps::Path {
            segments,
            width: 1.,
            fill: Some(q.background.solid().to_prism()),
            ..Default::default()
        };
        if let Background::LinearGradient { angle, stops } = q.background {
            // Along the angle (CSS: 0deg points up), across the quad.
            let a = angle.to_radians();
            let (dx, dy) = (a.sin() / 2., -a.cos() / 2.);
            let (cx, cy) = ((x0 + x1) / 2., (y0 + y1) / 2.);
            let (sx, sy) = ((x1 - x0), (y1 - y0));
            p.fill_gradient = Some(ps::Gradient::linear(
                (cx - dx * sx, cy - dy * sy),
                (cx + dx * sx, cy + dy * sy),
                stops
                    .iter()
                    .map(|s| (s.percentage, s.color.to_prism()))
                    .collect::<Vec<_>>(),
            ));
        }
        items.push(ps::Item::Path(p));
    }
    let bw = q.border_widths;
    if q.border_color.a > 0.
        && (bw.top.0 > 0. || bw.right.0 > 0. || bw.bottom.0 > 0. || bw.left.0 > 0.)
    {
        let color = q.border_color.to_prism();
        let dash = (q.border_style == BorderStyle::Dashed).then_some((4., 3.));
        let uniform = bw.top == bw.right && bw.right == bw.bottom && bw.bottom == bw.left;
        if uniform {
            let t = bw.top.0;
            // Stroke inside the bounds.
            let (ix, iy) = (t / 2. / w, t / 2. / h);
            let mut segments = Vec::new();
            shape(&mut segments, x0 + ix, y0 + iy, x1 - ix, y1 - iy);
            items.push(ps::Item::Path(ps::Path {
                segments,
                stroke: Some(color),
                width: t,
                dash,
                ..Default::default()
            }));
        } else {
            let side = |x0: f32, y0: f32, x1: f32, y1: f32| {
                ps::Item::Path(ps::Path {
                    segments: rect_segments(x0, y0, x1, y1),
                    fill: Some(color),
                    width: 1.,
                    ..Default::default()
                })
            };
            if bw.top.0 > 0. {
                items.push(side(x0, y0, x1, y0 + bw.top.0 / h));
            }
            if bw.bottom.0 > 0. {
                items.push(side(x0, y1 - bw.bottom.0 / h, x1, y1));
            }
            if bw.left.0 > 0. {
                items.push(side(x0, y0, x0 + bw.left.0 / w, y1));
            }
            if bw.right.0 > 0. {
                items.push(side(x1 - bw.right.0 / w, y0, x1, y1));
            }
        }
    }
}
