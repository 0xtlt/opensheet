//! Text shaping for layout and painting: widths come from the platform's
//! own font metrics (AppKit on macOS), so carets, column widths and the
//! text PrismSDK draws line up.

use crate::color::Hsla;
use crate::geometry::{Bounds, Pixels, Point, Size, point, px, size};
use crate::shared::SharedString;
use crate::style::{Font, FontStyle, FontWeight, StrikethroughStyle, TextAlign, UnderlineStyle};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// A stretch of text in one font and color.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextRun {
    /// Length in bytes.
    pub len: usize,
    pub font: Font,
    pub color: Hsla,
    pub background_color: Option<Hsla>,
    pub underline: Option<UnderlineStyle>,
    pub strikethrough: Option<StrikethroughStyle>,
}

/// A resolved font.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FontId(pub usize);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct GlyphId(pub u32);

// ---------------------------------------------------------------------------
// Metrics

/// The key of a font at a size.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct FaceKey {
    family: String,
    weight: u16,
    italic: bool,
    /// Size in 1/64 points.
    size: u32,
}

impl FaceKey {
    fn new(font: &Font, size: f32) -> FaceKey {
        FaceKey {
            family: font.family.to_string(),
            weight: font.weight.0.round() as u16,
            italic: font.style != FontStyle::Normal,
            size: (size * 64.).round().max(1.) as u32,
        }
    }
    fn points(&self) -> f32 {
        self.size as f32 / 64.
    }
}

#[derive(Default)]
struct MetricsCache {
    advances: HashMap<(FaceKey, char), f32>,
    vertical: HashMap<FaceKey, (f32, f32)>,
    exists: HashMap<String, bool>,
}

thread_local! {
    static METRICS: RefCell<MetricsCache> = RefCell::new(MetricsCache::default());
}

fn advance_of(face: &FaceKey, ch: char) -> f32 {
    if ch == '\t' {
        return advance_of(face, ' ') * 4.;
    }
    if ch.is_control() {
        return 0.;
    }
    METRICS.with(|m| {
        if let Some(a) = m.borrow().advances.get(&(face.clone(), ch)) {
            return *a;
        }
        let a = platform::advance(face, ch).unwrap_or_else(|| fallback_advance(face, ch));
        m.borrow_mut().advances.insert((face.clone(), ch), a);
        a
    })
}

fn vertical_of(face: &FaceKey) -> (f32, f32) {
    METRICS.with(|m| {
        if let Some(v) = m.borrow().vertical.get(face) {
            return *v;
        }
        let v =
            platform::ascent_descent(face).unwrap_or((face.points() * 0.93, face.points() * 0.24));
        m.borrow_mut().vertical.insert(face.clone(), v);
        v
    })
}

/// Widths close to a humanist sans serif's, where the platform cannot
/// measure.
fn fallback_advance(face: &FaceKey, ch: char) -> f32 {
    let em = face.points();
    let mono = matches!(
        face.family.as_str(),
        "Menlo" | "monospace" | "Courier New" | "Consolas"
    );
    if mono {
        return em * 0.6;
    }
    let w = match ch {
        'i' | 'j' | 'l' | '|' | '\'' | '!' | '.' | ',' | ':' | ';' => 0.28,
        'f' | 't' | 'r' | 'I' | '(' | ')' | '[' | ']' | ' ' | '-' => 0.35,
        'm' | 'w' | 'M' | 'W' | '@' | '%' => 0.85,
        c if c.is_ascii_digit() => 0.56,
        c if c.is_ascii_uppercase() => 0.66,
        c if c.is_ascii_lowercase() => 0.53,
        c if (c as u32) > 0x2E80 => 1.0,
        _ => 0.6,
    };
    let bold = if face.weight >= 600 { 1.06 } else { 1. };
    em * w * bold
}

/// Whether a family is installed.
pub(crate) fn family_exists(name: &str) -> bool {
    if name.is_empty() || name.starts_with('.') {
        return true;
    }
    METRICS.with(|m| {
        if let Some(e) = m.borrow().exists.get(name) {
            return *e;
        }
        let e = platform::family_exists(name).unwrap_or(false);
        m.borrow_mut().exists.insert(name.to_string(), e);
        e
    })
}

#[cfg(target_os = "macos")]
mod platform {
    //! AppKit's metrics: the fonts PrismSDK's macOS backend draws with.
    use super::FaceKey;
    use objc::runtime::{Class, Object};
    use objc::{msg_send, sel, sel_impl};
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NSSize {
        width: f64,
        height: f64,
    }

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {
        static NSFontAttributeName: *mut Object;
    }

    thread_local! {
        static FONTS: RefCell<HashMap<FaceKey, usize>> = RefCell::new(HashMap::new());
    }

    fn nsstring(s: &str) -> *mut Object {
        unsafe {
            let class = Class::get("NSString").unwrap();
            let obj: *mut Object = msg_send![class, alloc];
            let obj: *mut Object = msg_send![obj,
                initWithBytes: s.as_ptr() as *const std::ffi::c_void
                length: s.len()
                encoding: 4usize];
            obj
        }
    }

    fn system_weight(css: u16) -> f64 {
        match css {
            0..=150 => -0.8,
            151..=250 => -0.6,
            251..=350 => -0.4,
            351..=450 => 0.0,
            451..=550 => 0.23,
            551..=650 => 0.3,
            651..=750 => 0.4,
            751..=850 => 0.56,
            _ => 0.62,
        }
    }

    /// The NSFont for a face (retained, cached).
    fn font(face: &FaceKey) -> Option<*mut Object> {
        if let Some(f) = FONTS.with(|f| f.borrow().get(face).copied()) {
            return (f != 0).then_some(f as *mut Object);
        }
        let size = face.points() as f64;
        let font: *mut Object = unsafe {
            let ns_font = Class::get("NSFont")?;
            match face.family.as_str() {
                "" | ".SystemUIFont" | "system-ui" | "Zed Plex Sans" => {
                    msg_send![ns_font, systemFontOfSize: size weight: system_weight(face.weight)]
                }
                "monospace" | "Zed Plex Mono" => {
                    msg_send![ns_font, monospacedSystemFontOfSize: size weight: system_weight(face.weight)]
                }
                family => {
                    let manager_class = Class::get("NSFontManager")?;
                    let manager: *mut Object = msg_send![manager_class, sharedFontManager];
                    let name = nsstring(family);
                    let mut traits: usize = 0;
                    if face.italic {
                        traits |= 1;
                    }
                    if face.weight >= 600 {
                        traits |= 2;
                    }
                    let weight: isize = match face.weight {
                        0..=150 => 2,
                        151..=250 => 3,
                        251..=350 => 4,
                        351..=450 => 5,
                        451..=550 => 6,
                        551..=650 => 8,
                        651..=750 => 9,
                        751..=850 => 10,
                        _ => 11,
                    };
                    let f: *mut Object = msg_send![manager,
                        fontWithFamily: name traits: traits weight: weight size: size];
                    let f: *mut Object = if f.is_null() {
                        msg_send![ns_font, fontWithName: name size: size]
                    } else {
                        f
                    };
                    let _: () = msg_send![name, release];
                    f
                }
            }
        };
        if !font.is_null() {
            unsafe {
                let _: *mut Object = msg_send![font, retain];
            }
        }
        FONTS.with(|f| f.borrow_mut().insert(face.clone(), font as usize));
        (!font.is_null()).then_some(font)
    }

    pub(super) fn advance(face: &FaceKey, ch: char) -> Option<f32> {
        let font = font(face)?;
        let mut buf = [0u8; 4];
        let s = nsstring(ch.encode_utf8(&mut buf));
        unsafe {
            let dict_class = Class::get("NSDictionary")?;
            let attrs: *mut Object =
                msg_send![dict_class, dictionaryWithObject: font forKey: NSFontAttributeName];
            let size: NSSize = msg_send![s, sizeWithAttributes: attrs];
            let _: () = msg_send![s, release];
            Some(size.width as f32)
        }
    }

    pub(super) fn ascent_descent(face: &FaceKey) -> Option<(f32, f32)> {
        let font = font(face)?;
        unsafe {
            let ascent: f64 = msg_send![font, ascender];
            let descent: f64 = msg_send![font, descender];
            Some((ascent as f32, (-descent) as f32))
        }
    }

    pub(super) fn family_exists(name: &str) -> Option<bool> {
        unsafe {
            let ns_font = Class::get("NSFont")?;
            let n = nsstring(name);
            let f: *mut Object = msg_send![ns_font, fontWithName: n size: 12.0f64];
            let found = !f.is_null()
                || {
                    let manager_class = Class::get("NSFontManager")?;
                    let manager: *mut Object = msg_send![manager_class, sharedFontManager];
                    let f: *mut Object = msg_send![manager, fontWithFamily: n traits: 0usize weight: 5isize size: 12.0f64];
                    !f.is_null()
                };
            let _: () = msg_send![n, release];
            Some(found)
        }
    }

    pub(super) fn families() -> Vec<String> {
        unsafe {
            let Some(manager_class) = Class::get("NSFontManager") else {
                return Vec::new();
            };
            let manager: *mut Object = msg_send![manager_class, sharedFontManager];
            let list: *mut Object = msg_send![manager, availableFontFamilies];
            let count: usize = msg_send![list, count];
            let mut out = Vec::with_capacity(count);
            for i in 0..count {
                let s: *mut Object = msg_send![list, objectAtIndex: i];
                let utf8: *const std::os::raw::c_char = msg_send![s, UTF8String];
                if !utf8.is_null() {
                    out.push(
                        std::ffi::CStr::from_ptr(utf8)
                            .to_string_lossy()
                            .into_owned(),
                    );
                }
            }
            out
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::FaceKey;
    pub(super) fn advance(_: &FaceKey, _: char) -> Option<f32> {
        None
    }
    pub(super) fn ascent_descent(_: &FaceKey) -> Option<(f32, f32)> {
        None
    }
    pub(super) fn family_exists(name: &str) -> Option<bool> {
        Some(matches!(
            name,
            "Helvetica Neue" | "Arial" | "Liberation Sans" | "DejaVu Sans" | "Menlo"
        ))
    }
    pub(super) fn families() -> Vec<String> {
        Vec::new()
    }
}

// ---------------------------------------------------------------------------
// Shaped lines

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShapedGlyph {
    pub id: GlyphId,
    pub position: Point<Pixels>,
    /// Byte index of the glyph's character.
    pub index: usize,
    pub is_emoji: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShapedRun {
    pub font_id: FontId,
    pub glyphs: Vec<ShapedGlyph>,
}

/// What a run paints: its bytes, font and decorations.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PaintRun {
    pub start: usize,
    pub end: usize,
    pub font: Font,
    pub color: Hsla,
    pub background: Option<Hsla>,
    pub underline: Option<UnderlineStyle>,
    pub strikethrough: Option<StrikethroughStyle>,
}

/// One line of text, measured.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineLayout {
    pub font_size: Pixels,
    pub width: Pixels,
    pub ascent: Pixels,
    pub descent: Pixels,
    pub runs: Vec<ShapedRun>,
    pub len: usize,
    /// x of each character's start: (byte index, x), then (len, width).
    pub(crate) stops: Vec<(usize, f32)>,
}

impl LineLayout {
    /// The byte index of the character under `x`, if `x` is on the text.
    pub fn index_for_x(&self, x: Pixels) -> Option<usize> {
        if x.0 < 0. || x.0 >= self.width.0 {
            return None;
        }
        self.stops
            .windows(2)
            .find(|w| x.0 >= w[0].1 && x.0 < w[1].1)
            .map(|w| w[0].0)
    }

    /// The byte index of the boundary closest to `x`.
    pub fn closest_index_for_x(&self, x: Pixels) -> usize {
        let mut best = (0usize, f32::MAX);
        for &(i, sx) in &self.stops {
            let d = (sx - x.0).abs();
            if d < best.1 {
                best = (i, d);
            }
        }
        best.0
    }

    /// The x of the boundary before byte `index`.
    pub fn x_for_index(&self, index: usize) -> Pixels {
        for &(i, x) in &self.stops {
            if i >= index {
                return px(x);
            }
        }
        self.width
    }

    pub fn font_id_for_index(&self, index: usize) -> Option<FontId> {
        self.runs
            .iter()
            .find(|r| r.glyphs.iter().any(|g| g.index == index))
            .map(|r| r.font_id)
    }
}

/// A line of text, measured, ready to paint.
#[derive(Clone, Debug, Default)]
pub struct ShapedLine {
    pub(crate) layout: Arc<LineLayout>,
    pub text: SharedString,
    pub(crate) paint_runs: Vec<PaintRun>,
}

impl std::ops::Deref for ShapedLine {
    type Target = LineLayout;
    fn deref(&self) -> &LineLayout {
        &self.layout
    }
}

impl ShapedLine {
    pub fn len(&self) -> usize {
        self.layout.len
    }
    pub fn is_empty(&self) -> bool {
        self.layout.len == 0
    }
    pub fn with_len(mut self, len: usize) -> Self {
        let mut layout = (*self.layout).clone();
        layout.len = len;
        self.layout = Arc::new(layout);
        self
    }

    /// Paints the line with its top-left corner at `origin`, centered in
    /// `line_height`.
    pub fn paint(
        &self,
        origin: Point<Pixels>,
        line_height: Pixels,
        window: &mut crate::Window,
        _cx: &mut crate::App,
    ) -> anyhow_lite::Result<()> {
        paint_line(self, 0, self.len(), origin, 0., line_height, window);
        Ok(())
    }

    pub fn paint_background(
        &self,
        origin: Point<Pixels>,
        line_height: Pixels,
        window: &mut crate::Window,
        _cx: &mut crate::App,
    ) -> anyhow_lite::Result<()> {
        paint_backgrounds(self, 0, self.len(), origin, 0., line_height, window);
        Ok(())
    }
}

/// Where a wrapped line breaks: the glyph that starts a new row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WrapBoundary {
    pub run_ix: usize,
    pub glyph_ix: usize,
}

/// A paragraph wrapped in a width.
#[derive(Clone, Debug, Default)]
pub struct WrappedLineLayout {
    pub unwrapped_layout: Arc<LineLayout>,
    pub wrap_boundaries: Vec<WrapBoundary>,
    pub wrap_width: Option<Pixels>,
    /// Byte index where each row starts.
    pub(crate) row_starts: Vec<usize>,
}

impl WrappedLineLayout {
    pub fn len(&self) -> usize {
        self.unwrapped_layout.len
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// The width of the widest row.
    pub fn width(&self) -> Pixels {
        let rows = self.rows();
        let l = &self.unwrapped_layout;
        rows.iter()
            .map(|r| l.x_for_index(r.end) - l.x_for_index(r.start))
            .fold(px(0.), Pixels::max)
    }
    pub fn size(&self, line_height: Pixels) -> Size<Pixels> {
        size(
            self.width(),
            line_height * self.row_starts.len().max(1) as f32,
        )
    }
    pub fn ascent(&self) -> Pixels {
        self.unwrapped_layout.ascent
    }
    pub fn descent(&self) -> Pixels {
        self.unwrapped_layout.descent
    }
    pub fn wrap_boundaries(&self) -> &[WrapBoundary] {
        &self.wrap_boundaries
    }
    pub fn font_size(&self) -> Pixels {
        self.unwrapped_layout.font_size
    }
    pub fn runs(&self) -> &[ShapedRun] {
        &self.unwrapped_layout.runs
    }

    pub(crate) fn rows(&self) -> Vec<std::ops::Range<usize>> {
        let mut out = Vec::new();
        for (i, &s) in self.row_starts.iter().enumerate() {
            let e = self.row_starts.get(i + 1).copied().unwrap_or(self.len());
            out.push(s..e);
        }
        if out.is_empty() {
            out.push(0..0);
        }
        out
    }

    /// The byte index at a point of the paragraph (`Err` with the closest
    /// one when the point is off the text).
    pub fn index_for_position(
        &self,
        position: Point<Pixels>,
        line_height: Pixels,
    ) -> Result<usize, usize> {
        let rows = self.rows();
        let row = ((position.y / line_height).floor().max(0.) as usize).min(rows.len() - 1);
        let r = &rows[row];
        let l = &self.unwrapped_layout;
        let x0 = l.x_for_index(r.start);
        let x = position.x + x0;
        let index = l
            .stops
            .iter()
            .filter(|(i, _)| *i >= r.start && *i <= r.end)
            .min_by(|a, b| (a.1 - x.0).abs().total_cmp(&(b.1 - x.0).abs()))
            .map(|s| s.0)
            .unwrap_or(r.start);
        let inside = position.y.0 >= 0.
            && position.y.0 < line_height.0 * rows.len() as f32
            && position.x.0 >= 0.
            && x <= l.x_for_index(r.end);
        if inside { Ok(index) } else { Err(index) }
    }

    pub fn closest_index_for_position(
        &self,
        position: Point<Pixels>,
        line_height: Pixels,
    ) -> Result<usize, usize> {
        self.index_for_position(position, line_height)
    }

    /// Where byte `index` is, from the paragraph's top-left corner.
    pub fn position_for_index(&self, index: usize, line_height: Pixels) -> Option<Point<Pixels>> {
        if index > self.len() {
            return None;
        }
        let rows = self.rows();
        let l = &self.unwrapped_layout;
        let row = rows.iter().rposition(|r| r.start <= index).unwrap_or(0);
        let x = l.x_for_index(index) - l.x_for_index(rows[row].start);
        Some(point(x, line_height * row as f32))
    }
}

/// A wrapped paragraph, ready to paint.
#[derive(Clone, Debug, Default)]
pub struct WrappedLine {
    pub(crate) layout: Arc<WrappedLineLayout>,
    pub text: SharedString,
    pub(crate) line: ShapedLine,
}

impl std::ops::Deref for WrappedLine {
    type Target = WrappedLineLayout;
    fn deref(&self) -> &WrappedLineLayout {
        &self.layout
    }
}

impl WrappedLine {
    pub fn len(&self) -> usize {
        self.layout.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn paint(
        &self,
        origin: Point<Pixels>,
        line_height: Pixels,
        align: TextAlign,
        bounds: Option<Bounds<Pixels>>,
        window: &mut crate::Window,
        _cx: &mut crate::App,
    ) -> anyhow_lite::Result<()> {
        let width = bounds.map(|b| b.size.width).or(self.layout.wrap_width);
        let l = &self.layout.unwrapped_layout;
        for (i, r) in self.layout.rows().into_iter().enumerate() {
            let row_w = (l.x_for_index(r.end) - l.x_for_index(r.start)).0;
            let shift = match (align, width) {
                (TextAlign::Center, Some(w)) => (w.0 - row_w) / 2.,
                (TextAlign::Right, Some(w)) => w.0 - row_w,
                _ => 0.,
            };
            let o = point(origin.x + px(shift), origin.y + line_height * i as f32);
            paint_line(
                &self.line,
                r.start,
                r.end,
                o,
                l.x_for_index(r.start).0,
                line_height,
                window,
            );
        }
        Ok(())
    }

    pub fn paint_background(
        &self,
        origin: Point<Pixels>,
        line_height: Pixels,
        _align: TextAlign,
        _bounds: Option<Bounds<Pixels>>,
        window: &mut crate::Window,
        _cx: &mut crate::App,
    ) -> anyhow_lite::Result<()> {
        let l = &self.layout.unwrapped_layout;
        for (i, r) in self.layout.rows().into_iter().enumerate() {
            let o = point(origin.x, origin.y + line_height * i as f32);
            paint_backgrounds(
                &self.line,
                r.start,
                r.end,
                o,
                l.x_for_index(r.start).0,
                line_height,
                window,
            );
        }
        Ok(())
    }
}

/// Paints bytes `start..end` of a line at `origin` (the line's x `skip`
/// sits at `origin.x`).
fn paint_line(
    line: &ShapedLine,
    start: usize,
    end: usize,
    origin: Point<Pixels>,
    skip: f32,
    line_height: Pixels,
    window: &mut crate::Window,
) {
    let l = &line.layout;
    let half = (line_height.0 - (l.ascent.0 + l.descent.0)) / 2.;
    let baseline = origin.y.0 + half + l.ascent.0;
    for run in &line.paint_runs {
        let (s, e) = (run.start.max(start), run.end.min(end));
        if s >= e {
            continue;
        }
        let text = &line.text[s..e];
        let text = text.trim_end_matches(['\n', '\r']);
        if text.is_empty() {
            continue;
        }
        let x0 = l.x_for_index(s).0 - skip + origin.x.0;
        let x1 = l.x_for_index(e).0 - skip + origin.x.0;
        window.paint_text_run(crate::paint::TextOp {
            x: x0,
            baseline,
            text: text.to_string(),
            font: run.font.clone(),
            size: l.font_size.0,
            color: run.color,
        });
        if let Some(u) = run.underline {
            let y = baseline + (l.descent.0 * 0.45).max(1.);
            let t = u.thickness.0.max(1.);
            window.paint_quad(crate::paint::fill(
                Bounds::new(point(px(x0), px(y)), size(px(x1 - x0), px(t))),
                u.color.unwrap_or(run.color),
            ));
        }
        if let Some(st) = run.strikethrough {
            let y = baseline - l.ascent.0 * 0.32;
            let t = st.thickness.0.max(1.);
            window.paint_quad(crate::paint::fill(
                Bounds::new(point(px(x0), px(y)), size(px(x1 - x0), px(t))),
                st.color.unwrap_or(run.color),
            ));
        }
    }
}

fn paint_backgrounds(
    line: &ShapedLine,
    start: usize,
    end: usize,
    origin: Point<Pixels>,
    skip: f32,
    line_height: Pixels,
    window: &mut crate::Window,
) {
    let l = &line.layout;
    for run in &line.paint_runs {
        let (s, e) = (run.start.max(start), run.end.min(end));
        if s >= e {
            continue;
        }
        if let Some(bg) = run.background {
            let x0 = l.x_for_index(s).0 - skip + origin.x.0;
            let x1 = l.x_for_index(e).0 - skip + origin.x.0;
            window.paint_quad(crate::paint::fill(
                Bounds::new(point(px(x0), origin.y), size(px(x1 - x0), line_height)),
                bg,
            ));
        }
    }
}

/// Measures `text` in `runs` at `font_size`.
pub(crate) fn layout_line(text: &str, font_size: Pixels, runs: &[TextRun]) -> ShapedLine {
    let mut paint_runs = Vec::new();
    let mut shaped_runs = Vec::new();
    let mut stops = Vec::with_capacity(text.len() + 1);
    let mut x = 0f32;
    let mut ascent = 0f32;
    let mut descent = 0f32;
    let mut start = 0usize;
    let fallback = TextRun {
        len: text.len(),
        ..runs.last().cloned().unwrap_or_default()
    };
    let mut runs_iter: Vec<TextRun> = runs.iter().filter(|r| r.len > 0).cloned().collect();
    let covered: usize = runs_iter.iter().map(|r| r.len).sum();
    if covered < text.len() {
        runs_iter.push(TextRun {
            len: text.len() - covered,
            ..fallback
        });
    }
    for run in runs_iter {
        let end = (start + run.len).min(text.len());
        if start >= end {
            continue;
        }
        let face = FaceKey::new(&run.font, font_size.0);
        let (a, d) = vertical_of(&face);
        ascent = ascent.max(a);
        descent = descent.max(d);
        let mut glyphs = Vec::new();
        let slice = text.get(start..end).unwrap_or("");
        for (i, ch) in slice.char_indices() {
            stops.push((start + i, x));
            glyphs.push(ShapedGlyph {
                id: GlyphId(ch as u32),
                position: point(px(x), px(0.)),
                index: start + i,
                is_emoji: (ch as u32) > 0x1F000,
            });
            x += advance_of(&face, ch);
        }
        shaped_runs.push(ShapedRun {
            font_id: font_id_for(&run.font),
            glyphs,
        });
        paint_runs.push(PaintRun {
            start,
            end,
            font: run.font.clone(),
            color: run.color,
            background: run.background_color,
            underline: run.underline,
            strikethrough: run.strikethrough,
        });
        start = end;
    }
    if ascent == 0. {
        let face = FaceKey::new(&Font::default(), font_size.0);
        let (a, d) = vertical_of(&face);
        ascent = a;
        descent = d;
    }
    stops.push((text.len(), x));
    ShapedLine {
        layout: Arc::new(LineLayout {
            font_size,
            width: px(x),
            ascent: px(ascent),
            descent: px(descent),
            runs: shaped_runs,
            len: text.len(),
            stops,
        }),
        text: SharedString::from(text.to_string()),
        paint_runs,
    }
}

/// Wraps one paragraph (no newline in it) at `width`.
fn wrap(line: &ShapedLine, width: Option<Pixels>) -> WrappedLine {
    let l = &line.layout;
    let mut row_starts = vec![0usize];
    let mut boundaries = Vec::new();
    if let Some(w) = width {
        let text = &line.text;
        let mut row_x = 0f32;
        let mut last_break: Option<(usize, f32)> = None;
        let stops = &l.stops;
        for k in 0..stops.len().saturating_sub(1) {
            let (i, x) = stops[k];
            let next_x = stops[k + 1].1;
            let ch = text[i..].chars().next().unwrap_or(' ');
            if ch == ' ' {
                last_break = Some((stops[k + 1].0, next_x));
            }
            if next_x - row_x > w.0 && i > *row_starts.last().unwrap() && ch != ' ' {
                let (at, at_x) = match last_break {
                    Some((b, bx)) if b > *row_starts.last().unwrap() && b <= i => (b, bx),
                    _ => (i, x),
                };
                row_starts.push(at);
                row_x = at_x;
                last_break = None;
                let (mut run_ix, mut glyph_ix) = (0, 0);
                for (ri, r) in l.runs.iter().enumerate() {
                    if let Some(gi) = r.glyphs.iter().position(|g| g.index == at) {
                        run_ix = ri;
                        glyph_ix = gi;
                    }
                }
                boundaries.push(WrapBoundary { run_ix, glyph_ix });
            }
        }
    }
    WrappedLine {
        layout: Arc::new(WrappedLineLayout {
            unwrapped_layout: line.layout.clone(),
            wrap_boundaries: boundaries,
            wrap_width: width,
            row_starts,
        }),
        text: line.text.clone(),
        line: line.clone(),
    }
}

thread_local! {
    static FONT_IDS: RefCell<Vec<(String, u16, bool)>> = const { RefCell::new(Vec::new()) };
}

fn font_id_for(font: &Font) -> FontId {
    let key = (
        font.family.to_string(),
        font.weight.0 as u16,
        font.style != FontStyle::Normal,
    );
    FONT_IDS.with(|ids| {
        let mut ids = ids.borrow_mut();
        if let Some(i) = ids.iter().position(|k| *k == key) {
            return FontId(i + 1);
        }
        ids.push(key);
        FontId(ids.len())
    })
}

fn font_of(id: FontId) -> Font {
    FONT_IDS.with(|ids| {
        ids.borrow()
            .get(id.0.wrapping_sub(1))
            .map(|(family, weight, italic)| Font {
                family: family.clone().into(),
                weight: FontWeight(*weight as f32),
                style: if *italic {
                    FontStyle::Italic
                } else {
                    FontStyle::Normal
                },
                ..Font::default()
            })
            .unwrap_or_default()
    })
}

/// The text system: fonts and measuring.
#[derive(Default)]
pub struct TextSystem;

impl TextSystem {
    pub fn new() -> Self {
        TextSystem
    }
    /// The one text system of the process.
    pub fn shared() -> &'static std::sync::Arc<TextSystem> {
        static SHARED: std::sync::OnceLock<std::sync::Arc<TextSystem>> = std::sync::OnceLock::new();
        SHARED.get_or_init(|| std::sync::Arc::new(TextSystem))
    }
    pub fn all_font_names(&self) -> Vec<String> {
        let mut names = platform::families();
        names.push(".SystemUIFont".into());
        names.sort();
        names.dedup();
        names
    }

    /// Fonts loaded at run time: PrismSDK loads fonts from the app's assets
    /// (`fonts/`), not from bytes, so these are accepted and not used.
    pub fn add_fonts(
        &self,
        _fonts: Vec<std::borrow::Cow<'static, [u8]>>,
    ) -> anyhow_lite::Result<()> {
        Ok(())
    }

    /// The font for `font`, or the system font's when its family is not
    /// installed.
    pub fn resolve_font(&self, font: &Font) -> FontId {
        if family_exists(&font.family) {
            font_id_for(font)
        } else {
            FontId(0)
        }
    }

    pub fn advance(
        &self,
        font_id: FontId,
        font_size: Pixels,
        ch: char,
    ) -> anyhow_lite::Result<Size<Pixels>> {
        let face = FaceKey::new(&font_of(font_id), font_size.0);
        Ok(size(px(advance_of(&face, ch)), font_size))
    }

    pub fn em_width(&self, font_id: FontId, font_size: Pixels) -> anyhow_lite::Result<Pixels> {
        Ok(self.advance(font_id, font_size, 'm')?.width)
    }

    pub fn em_advance(&self, font_id: FontId, font_size: Pixels) -> anyhow_lite::Result<Pixels> {
        self.em_width(font_id, font_size)
    }

    pub fn ascent(&self, font_id: FontId, font_size: Pixels) -> Pixels {
        px(vertical_of(&FaceKey::new(&font_of(font_id), font_size.0)).0)
    }

    pub fn descent(&self, font_id: FontId, font_size: Pixels) -> Pixels {
        px(vertical_of(&FaceKey::new(&font_of(font_id), font_size.0)).1)
    }

    pub fn baseline_offset(
        &self,
        font_id: FontId,
        font_size: Pixels,
        line_height: Pixels,
    ) -> Pixels {
        let a = self.ascent(font_id, font_size);
        let d = self.descent(font_id, font_size);
        a + (line_height - a - d) / 2.
    }

    pub fn shape_line(
        &self,
        text: SharedString,
        font_size: Pixels,
        runs: &[TextRun],
        _force_width: Option<Pixels>,
    ) -> ShapedLine {
        layout_line(&text, font_size, runs)
    }

    pub fn shape_text(
        &self,
        text: SharedString,
        font_size: Pixels,
        runs: &[TextRun],
        wrap_width: Option<Pixels>,
        line_clamp: Option<usize>,
    ) -> anyhow_lite::Result<Vec<WrappedLine>> {
        let mut out = Vec::new();
        let mut offset = 0usize;
        let mut runs: Vec<TextRun> = runs.to_vec();
        let mut run_ix = 0usize;
        let mut run_used = 0usize;
        for para in text.split('\n') {
            // The runs covering this paragraph.
            let mut para_runs = Vec::new();
            let mut need = para.len();
            while need > 0 && run_ix < runs.len() {
                let left = runs[run_ix].len - run_used;
                let take = left.min(need);
                if take > 0 {
                    para_runs.push(TextRun {
                        len: take,
                        ..runs[run_ix].clone()
                    });
                }
                need -= take;
                run_used += take;
                if run_used >= runs[run_ix].len {
                    run_ix += 1;
                    run_used = 0;
                }
            }
            // Skip the newline in the runs.
            if run_ix < runs.len() {
                run_used += 1;
                if run_used >= runs[run_ix].len {
                    run_ix += 1;
                    run_used = 0;
                }
            }
            if para_runs.is_empty()
                && let Some(last) = runs.last()
            {
                para_runs.push(TextRun {
                    len: para.len(),
                    ..last.clone()
                });
            }
            let shaped = layout_line(para, font_size, &para_runs);
            out.push(wrap(&shaped, wrap_width));
            offset += para.len() + 1;
            if let Some(n) = line_clamp
                && out.iter().map(|l| l.row_starts.len()).sum::<usize>() >= n
            {
                break;
            }
        }
        let _ = (offset, &mut runs);
        Ok(out)
    }

    pub fn layout_line(&self, text: &str, font_size: Pixels, runs: &[TextRun]) -> Arc<LineLayout> {
        layout_line(text, font_size, runs).layout
    }
}

/// The text system of a window (same measuring; GPUI keeps a per-window
/// cache).
pub type WindowTextSystem = TextSystem;

/// Errors of fallible text calls.
pub mod anyhow_lite {
    pub type Result<T> = std::result::Result<T, Error>;

    #[derive(Debug)]
    pub struct Error(pub String);

    impl std::fmt::Display for Error {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(&self.0)
        }
    }
    impl std::error::Error for Error {}
}
