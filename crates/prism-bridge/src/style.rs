//! GPUI's style vocabulary (`Styled`, `StyleRefinement`, lengths, fonts),
//! turned into PrismSDK `Style`s when an element is built.

use crate::color::{Background, Hsla, transparent_black};
use crate::geometry::{Corners, Edges, Pixels, Rems, Size, px, rems};
use crate::shared::SharedString;

// ---------------------------------------------------------------------------
// Lengths

/// A length that is known without the parent: pixels or rems.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AbsoluteLength {
    Pixels(Pixels),
    Rems(Rems),
}

impl AbsoluteLength {
    pub fn to_pixels(&self, rem_size: Pixels) -> Pixels {
        match self {
            AbsoluteLength::Pixels(p) => *p,
            AbsoluteLength::Rems(r) => r.to_pixels(rem_size),
        }
    }
    pub(crate) fn px(&self) -> f32 {
        self.to_pixels(px(crate::REM_SIZE)).0
    }
}

impl Default for AbsoluteLength {
    fn default() -> Self {
        AbsoluteLength::Pixels(px(0.))
    }
}
impl From<Pixels> for AbsoluteLength {
    fn from(p: Pixels) -> Self {
        AbsoluteLength::Pixels(p)
    }
}
impl From<Rems> for AbsoluteLength {
    fn from(r: Rems) -> Self {
        AbsoluteLength::Rems(r)
    }
}

/// An absolute length or a fraction of the parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DefiniteLength {
    Absolute(AbsoluteLength),
    Fraction(f32),
}

impl DefiniteLength {
    pub fn to_pixels(&self, base_size: AbsoluteLength, rem_size: Pixels) -> Pixels {
        match self {
            DefiniteLength::Absolute(a) => a.to_pixels(rem_size),
            DefiniteLength::Fraction(f) => base_size.to_pixels(rem_size) * *f,
        }
    }
    pub(crate) fn to_prism(self) -> prism::Length {
        match self {
            DefiniteLength::Absolute(a) => prism::Length::Px(a.px()),
            DefiniteLength::Fraction(f) => prism::Length::Fraction(f),
        }
    }
    /// Points, a fraction counting as nothing (paddings, gaps).
    pub(crate) fn points(self) -> f32 {
        match self {
            DefiniteLength::Absolute(a) => a.px(),
            DefiniteLength::Fraction(_) => 0.,
        }
    }
}

impl Default for DefiniteLength {
    fn default() -> Self {
        DefiniteLength::Absolute(AbsoluteLength::default())
    }
}
impl From<Pixels> for DefiniteLength {
    fn from(p: Pixels) -> Self {
        DefiniteLength::Absolute(p.into())
    }
}
impl From<Rems> for DefiniteLength {
    fn from(r: Rems) -> Self {
        DefiniteLength::Absolute(r.into())
    }
}
impl From<AbsoluteLength> for DefiniteLength {
    fn from(a: AbsoluteLength) -> Self {
        DefiniteLength::Absolute(a)
    }
}

/// A definite length or `auto`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Length {
    Definite(DefiniteLength),
    #[default]
    Auto,
}

impl Length {
    pub(crate) fn to_prism(self) -> prism::Length {
        match self {
            Length::Definite(d) => d.to_prism(),
            Length::Auto => prism::Length::Auto,
        }
    }
}

impl From<Pixels> for Length {
    fn from(p: Pixels) -> Self {
        Length::Definite(p.into())
    }
}
impl From<Rems> for Length {
    fn from(r: Rems) -> Self {
        Length::Definite(r.into())
    }
}
impl From<DefiniteLength> for Length {
    fn from(d: DefiniteLength) -> Self {
        Length::Definite(d)
    }
}
impl From<AbsoluteLength> for Length {
    fn from(a: AbsoluteLength) -> Self {
        Length::Definite(a.into())
    }
}

/// A fraction of the parent: `relative(0.5)` is half of it.
pub fn relative(fraction: f32) -> DefiniteLength {
    DefiniteLength::Fraction(fraction)
}

/// `auto`.
pub fn auto() -> Length {
    Length::Auto
}

/// The room offered to an element when it is measured.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum AvailableSpace {
    Definite(Pixels),
    #[default]
    MinContent,
    MaxContent,
}

impl AvailableSpace {
    pub fn min_size() -> Size<AvailableSpace> {
        Size {
            width: AvailableSpace::MinContent,
            height: AvailableSpace::MinContent,
        }
    }
}

impl From<Pixels> for AvailableSpace {
    fn from(p: Pixels) -> Self {
        AvailableSpace::Definite(p)
    }
}

// ---------------------------------------------------------------------------
// Enumerations

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Display {
    #[default]
    Block,
    Flex,
    Grid,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Visibility {
    #[default]
    Visible,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Overflow {
    #[default]
    Visible,
    Clip,
    Hidden,
    Scroll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Position {
    #[default]
    Relative,
    Absolute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FlexDirection {
    #[default]
    Row,
    Column,
    RowReverse,
    ColumnReverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FlexWrap {
    #[default]
    NoWrap,
    Wrap,
    WrapReverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignItems {
    Start,
    End,
    FlexStart,
    FlexEnd,
    Center,
    Baseline,
    Stretch,
}
pub type AlignSelf = AlignItems;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignContent {
    Start,
    End,
    FlexStart,
    FlexEnd,
    Center,
    Stretch,
    SpaceBetween,
    SpaceEvenly,
    SpaceAround,
}
pub type JustifyContent = AlignContent;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WhiteSpace {
    #[default]
    Normal,
    Nowrap,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextOverflow {
    Truncate(SharedString),
    TruncateStart(SharedString),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum BorderStyle {
    #[default]
    Solid,
    Dashed,
}

/// The pointer's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum CursorStyle {
    #[default]
    Arrow,
    IBeam,
    Crosshair,
    ClosedHand,
    OpenHand,
    PointingHand,
    ResizeLeft,
    ResizeRight,
    ResizeLeftRight,
    ResizeUp,
    ResizeDown,
    ResizeUpDown,
    ResizeUpLeftDownRight,
    ResizeUpRightDownLeft,
    ResizeColumn,
    ResizeRow,
    IBeamCursorForVerticalLayout,
    OperationNotAllowed,
    DragLink,
    DragCopy,
    ContextualMenu,
    None,
}

impl CursorStyle {
    pub(crate) fn to_prism(self) -> prism::Cursor {
        use prism::Cursor as C;
        match self {
            CursorStyle::Arrow | CursorStyle::None | CursorStyle::ContextualMenu => C::Default,
            CursorStyle::IBeam | CursorStyle::IBeamCursorForVerticalLayout => C::Text,
            CursorStyle::Crosshair => C::Crosshair,
            CursorStyle::ClosedHand => C::Grabbing,
            CursorStyle::OpenHand => C::Grab,
            CursorStyle::PointingHand | CursorStyle::DragLink | CursorStyle::DragCopy => C::Pointer,
            CursorStyle::ResizeLeft => C::ResizeW,
            CursorStyle::ResizeRight => C::ResizeE,
            CursorStyle::ResizeLeftRight | CursorStyle::ResizeColumn => C::ResizeHorizontal,
            CursorStyle::ResizeUp => C::ResizeN,
            CursorStyle::ResizeDown => C::ResizeS,
            CursorStyle::ResizeUpDown | CursorStyle::ResizeRow => C::ResizeVertical,
            CursorStyle::ResizeUpLeftDownRight => C::ResizeNw,
            CursorStyle::ResizeUpRightDownLeft => C::ResizeNe,
            CursorStyle::OperationNotAllowed => C::NotAllowed,
        }
    }
}

// ---------------------------------------------------------------------------
// Fonts

/// A font weight, 100 to 900.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
pub struct FontWeight(pub f32);

impl FontWeight {
    pub const THIN: FontWeight = FontWeight(100.);
    pub const EXTRA_LIGHT: FontWeight = FontWeight(200.);
    pub const LIGHT: FontWeight = FontWeight(300.);
    pub const NORMAL: FontWeight = FontWeight(400.);
    pub const MEDIUM: FontWeight = FontWeight(500.);
    pub const SEMIBOLD: FontWeight = FontWeight(600.);
    pub const BOLD: FontWeight = FontWeight(700.);
    pub const EXTRA_BOLD: FontWeight = FontWeight(800.);
    pub const BLACK: FontWeight = FontWeight(900.);

    pub(crate) fn to_prism(self) -> prism::FontWeight {
        prism::FontWeight::from_css(self.0.round() as u16)
    }
}

impl Eq for FontWeight {}
impl std::hash::Hash for FontWeight {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum FontStyle {
    #[default]
    Normal,
    Italic,
    Oblique,
}

/// OpenType features (kept for the API; PrismSDK picks the font's defaults).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct FontFeatures;

/// Font fallbacks (kept for the API).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct FontFallbacks;

/// A font: its family, weight and style.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Font {
    pub family: SharedString,
    pub features: FontFeatures,
    pub fallbacks: Option<FontFallbacks>,
    pub weight: FontWeight,
    pub style: FontStyle,
}

impl Default for Font {
    fn default() -> Self {
        font(".SystemUIFont")
    }
}

/// The font of `family`, regular.
pub fn font(family: impl Into<SharedString>) -> Font {
    Font {
        family: family.into(),
        features: FontFeatures,
        fallbacks: None,
        weight: FontWeight::NORMAL,
        style: FontStyle::Normal,
    }
}

impl Font {
    pub fn bold(mut self) -> Self {
        self.weight = FontWeight::BOLD;
        self
    }
    pub fn italic(mut self) -> Self {
        self.style = FontStyle::Italic;
        self
    }
}

/// PrismSDK's family for a GPUI family name.
pub(crate) fn prism_family(family: &str) -> prism::FontFamily {
    match family {
        "" | ".SystemUIFont" | "system-ui" | "Zed Plex Sans" => prism::FontFamily::System,
        "monospace" | "Menlo" | "Zed Plex Mono" => prism::FontFamily::Monospace,
        name => prism::FontFamily::Named(name.to_string()),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnderlineStyle {
    pub thickness: Pixels,
    pub color: Option<Hsla>,
    pub wavy: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StrikethroughStyle {
    pub thickness: Pixels,
    pub color: Option<Hsla>,
}

/// The text style inherited down the tree.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    pub color: Hsla,
    pub font_family: SharedString,
    pub font_features: FontFeatures,
    pub font_fallbacks: Option<FontFallbacks>,
    pub font_size: AbsoluteLength,
    pub line_height: DefiniteLength,
    pub font_weight: FontWeight,
    pub font_style: FontStyle,
    pub background_color: Option<Hsla>,
    pub underline: Option<UnderlineStyle>,
    pub strikethrough: Option<StrikethroughStyle>,
    pub white_space: WhiteSpace,
    pub text_overflow: Option<TextOverflow>,
    pub text_align: TextAlign,
    pub line_clamp: Option<usize>,
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle {
            color: crate::color::black(),
            font_family: ".SystemUIFont".into(),
            font_features: FontFeatures,
            font_fallbacks: None,
            font_size: AbsoluteLength::Rems(Rems(1.)),
            line_height: DefiniteLength::Fraction(1.618),
            font_weight: FontWeight::NORMAL,
            font_style: FontStyle::Normal,
            background_color: None,
            underline: None,
            strikethrough: None,
            white_space: WhiteSpace::Normal,
            text_overflow: None,
            text_align: TextAlign::Left,
            line_clamp: None,
        }
    }
}

impl TextStyle {
    pub fn font(&self) -> Font {
        Font {
            family: self.font_family.clone(),
            features: FontFeatures,
            fallbacks: None,
            weight: self.font_weight,
            style: self.font_style,
        }
    }

    pub fn line_height_in_pixels(&self, rem_size: Pixels) -> Pixels {
        self.line_height.to_pixels(self.font_size, rem_size).round()
    }

    pub fn to_run(&self, len: usize) -> crate::text::TextRun {
        crate::text::TextRun {
            len,
            font: self.font(),
            color: self.color,
            background_color: self.background_color,
            underline: self.underline,
            strikethrough: self.strikethrough,
        }
    }

    pub fn highlight(mut self, style: impl Into<HighlightStyle>) -> Self {
        let style = style.into();
        if let Some(c) = style.color {
            self.color = c;
        }
        if let Some(w) = style.font_weight {
            self.font_weight = w;
        }
        if let Some(s) = style.font_style {
            self.font_style = s;
        }
        if let Some(b) = style.background_color {
            self.background_color = Some(b);
        }
        if let Some(u) = style.underline {
            self.underline = Some(u);
        }
        if let Some(s) = style.strikethrough {
            self.strikethrough = Some(s);
        }
        self
    }

    /// Applies a refinement (the text part of an element's style).
    pub(crate) fn refine(&mut self, r: &TextStyleRefinement) {
        if let Some(c) = r.color {
            self.color = c;
        }
        if let Some(f) = &r.font_family {
            self.font_family = f.clone();
        }
        if let Some(s) = r.font_size {
            self.font_size = s;
        }
        if let Some(l) = r.line_height {
            self.line_height = l;
        }
        if let Some(w) = r.font_weight {
            self.font_weight = w;
        }
        if let Some(s) = r.font_style {
            self.font_style = s;
        }
        if let Some(b) = r.background_color {
            self.background_color = Some(b);
        }
        if let Some(u) = r.underline {
            self.underline = Some(u);
        }
        if let Some(s) = r.strikethrough {
            self.strikethrough = Some(s);
        }
        if let Some(w) = r.white_space {
            self.white_space = w;
        }
        if let Some(o) = &r.text_overflow {
            self.text_overflow = Some(o.clone());
        }
        if let Some(a) = r.text_align {
            self.text_align = a;
        }
        if let Some(c) = r.line_clamp {
            self.line_clamp = Some(c);
        }
    }

    pub(crate) fn font_px(&self) -> f32 {
        self.font_size.px()
    }

    /// Line height in points.
    pub(crate) fn line_px(&self) -> f32 {
        match self.line_height {
            DefiniteLength::Fraction(f) => self.font_px() * f,
            DefiniteLength::Absolute(a) => a.px(),
        }
    }

    /// Applies this text style to a PrismSDK leaf (text styles are not
    /// inherited there).
    pub(crate) fn apply_to(&self, s: &mut prism::Style) {
        s.text_color = Some(self.color.to_prism());
        s.font_size = self.font_px();
        s.font_weight = self.font_weight.to_prism();
        s.font_family = prism_family(&self.font_family);
        s.italic = self.font_style != FontStyle::Normal;
        s.underline = self.underline.is_some();
        s.strikethrough = self.strikethrough.is_some();
        s.line_height = match self.line_height {
            DefiniteLength::Fraction(f) => prism::Length::Fraction(f),
            DefiniteLength::Absolute(a) => prism::Length::Px(a.px()),
        };
        s.text_align = match self.text_align {
            TextAlign::Left => prism::TextAlign::Left,
            TextAlign::Center => prism::TextAlign::Center,
            TextAlign::Right => prism::TextAlign::Right,
        };
        if self.white_space == WhiteSpace::Nowrap {
            s.no_wrap = true;
        }
        if self.text_overflow.is_some() {
            s.max_lines = Some(1);
            s.no_wrap = true;
        }
        if let Some(n) = self.line_clamp {
            s.max_lines = Some(n as u32);
        }
    }
}

/// A partial text style.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextStyleRefinement {
    pub color: Option<Hsla>,
    pub font_family: Option<SharedString>,
    pub font_size: Option<AbsoluteLength>,
    pub line_height: Option<DefiniteLength>,
    pub font_weight: Option<FontWeight>,
    pub font_style: Option<FontStyle>,
    pub background_color: Option<Hsla>,
    pub underline: Option<UnderlineStyle>,
    pub strikethrough: Option<StrikethroughStyle>,
    pub white_space: Option<WhiteSpace>,
    pub text_overflow: Option<TextOverflow>,
    pub text_align: Option<TextAlign>,
    pub line_clamp: Option<usize>,
}

impl TextStyleRefinement {
    pub(crate) fn is_empty(&self) -> bool {
        *self == TextStyleRefinement::default()
    }
}

/// Parts of a text styled differently (`StyledText::with_highlights`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HighlightStyle {
    pub color: Option<Hsla>,
    pub font_weight: Option<FontWeight>,
    pub font_style: Option<FontStyle>,
    pub background_color: Option<Hsla>,
    pub underline: Option<UnderlineStyle>,
    pub strikethrough: Option<StrikethroughStyle>,
    pub fade_out: Option<f32>,
}

impl From<Hsla> for HighlightStyle {
    fn from(color: Hsla) -> Self {
        HighlightStyle {
            color: Some(color),
            ..Default::default()
        }
    }
}
impl From<FontWeight> for HighlightStyle {
    fn from(font_weight: FontWeight) -> Self {
        HighlightStyle {
            font_weight: Some(font_weight),
            ..Default::default()
        }
    }
}

// ---------------------------------------------------------------------------
// Box shadows

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxShadow {
    pub color: Hsla,
    pub offset: crate::geometry::Point<Pixels>,
    pub blur_radius: Pixels,
    pub spread_radius: Pixels,
}

impl BoxShadow {
    fn to_prism(self) -> prism::Shadow {
        let mut s = prism::Shadow::new(
            self.offset.x.0,
            self.offset.y.0,
            self.blur_radius.0,
            self.color.to_prism(),
        );
        s.spread = self.spread_radius.0;
        s
    }
}

// ---------------------------------------------------------------------------
// Styles

/// A complete style, as custom elements hand it to `request_layout`.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub display: Display,
    pub visibility: Visibility,
    pub overflow: crate::geometry::Point<Overflow>,
    pub position: Position,
    pub inset: Edges<Length>,
    pub size: Size<Length>,
    pub min_size: Size<Length>,
    pub max_size: Size<Length>,
    pub aspect_ratio: Option<f32>,
    pub margin: Edges<Length>,
    pub padding: Edges<DefiniteLength>,
    pub border_widths: Edges<AbsoluteLength>,
    pub align_items: Option<AlignItems>,
    pub align_self: Option<AlignSelf>,
    pub align_content: Option<AlignContent>,
    pub justify_content: Option<JustifyContent>,
    pub gap: Size<DefiniteLength>,
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub flex_basis: Length,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub background: Option<Background>,
    pub border_color: Option<Hsla>,
    pub border_style: BorderStyle,
    pub corner_radii: Corners<AbsoluteLength>,
    pub box_shadow: Vec<BoxShadow>,
    pub text: TextStyleRefinement,
    pub mouse_cursor: Option<CursorStyle>,
    pub opacity: Option<f32>,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            display: Display::Block,
            visibility: Visibility::Visible,
            overflow: crate::geometry::Point {
                x: Overflow::Visible,
                y: Overflow::Visible,
            },
            position: Position::Relative,
            inset: Edges::all(Length::Auto),
            size: Size {
                width: Length::Auto,
                height: Length::Auto,
            },
            min_size: Size {
                width: Length::Auto,
                height: Length::Auto,
            },
            max_size: Size {
                width: Length::Auto,
                height: Length::Auto,
            },
            aspect_ratio: None,
            margin: Edges::all(Length::Definite(DefiniteLength::default())),
            padding: Edges::all(DefiniteLength::default()),
            border_widths: Edges::all(AbsoluteLength::default()),
            align_items: None,
            align_self: None,
            align_content: None,
            justify_content: None,
            gap: Size {
                width: DefiniteLength::default(),
                height: DefiniteLength::default(),
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::NoWrap,
            flex_basis: Length::Auto,
            flex_grow: 0.,
            flex_shrink: 1.,
            background: None,
            border_color: None,
            border_style: BorderStyle::Solid,
            corner_radii: Corners::all(AbsoluteLength::default()),
            box_shadow: Vec::new(),
            text: TextStyleRefinement::default(),
            mouse_cursor: None,
            opacity: None,
        }
    }
}

/// Some fields of a style: what `Styled` methods set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StyleRefinement {
    pub display: Option<Display>,
    pub visibility: Option<Visibility>,
    pub overflow_x: Option<Overflow>,
    pub overflow_y: Option<Overflow>,
    pub position: Option<Position>,
    pub inset: Edges<Option<Length>>,
    pub width: Option<Length>,
    pub height: Option<Length>,
    pub min_width: Option<Length>,
    pub min_height: Option<Length>,
    pub max_width: Option<Length>,
    pub max_height: Option<Length>,
    pub aspect_ratio: Option<f32>,
    pub margin: Edges<Option<Length>>,
    pub padding: Edges<Option<DefiniteLength>>,
    pub border_widths: Edges<Option<AbsoluteLength>>,
    pub align_items: Option<AlignItems>,
    pub align_self: Option<AlignSelf>,
    pub align_content: Option<AlignContent>,
    pub justify_content: Option<JustifyContent>,
    pub gap_x: Option<DefiniteLength>,
    pub gap_y: Option<DefiniteLength>,
    pub flex_direction: Option<FlexDirection>,
    pub flex_wrap: Option<FlexWrap>,
    pub flex_basis: Option<Length>,
    pub flex_grow: Option<f32>,
    pub flex_shrink: Option<f32>,
    pub background: Option<Background>,
    pub border_color: Option<Hsla>,
    pub border_style: Option<BorderStyle>,
    pub corner_radii: Corners<Option<AbsoluteLength>>,
    pub box_shadow: Option<Vec<BoxShadow>>,
    pub text: TextStyleRefinement,
    pub mouse_cursor: Option<CursorStyle>,
    pub opacity: Option<f32>,
    pub z_index: Option<i32>,
}

impl From<Style> for StyleRefinement {
    fn from(s: Style) -> Self {
        StyleRefinement {
            display: Some(s.display),
            visibility: Some(s.visibility),
            overflow_x: Some(s.overflow.x),
            overflow_y: Some(s.overflow.y),
            position: Some(s.position),
            inset: Edges {
                top: Some(s.inset.top),
                right: Some(s.inset.right),
                bottom: Some(s.inset.bottom),
                left: Some(s.inset.left),
            },
            width: Some(s.size.width),
            height: Some(s.size.height),
            min_width: Some(s.min_size.width),
            min_height: Some(s.min_size.height),
            max_width: Some(s.max_size.width),
            max_height: Some(s.max_size.height),
            aspect_ratio: s.aspect_ratio,
            margin: Edges {
                top: Some(s.margin.top),
                right: Some(s.margin.right),
                bottom: Some(s.margin.bottom),
                left: Some(s.margin.left),
            },
            padding: Edges {
                top: Some(s.padding.top),
                right: Some(s.padding.right),
                bottom: Some(s.padding.bottom),
                left: Some(s.padding.left),
            },
            border_widths: Edges {
                top: Some(s.border_widths.top),
                right: Some(s.border_widths.right),
                bottom: Some(s.border_widths.bottom),
                left: Some(s.border_widths.left),
            },
            align_items: s.align_items,
            align_self: s.align_self,
            align_content: s.align_content,
            justify_content: s.justify_content,
            gap_x: Some(s.gap.width),
            gap_y: Some(s.gap.height),
            flex_direction: Some(s.flex_direction),
            flex_wrap: Some(s.flex_wrap),
            flex_basis: Some(s.flex_basis),
            flex_grow: Some(s.flex_grow),
            flex_shrink: Some(s.flex_shrink),
            background: s.background,
            border_color: s.border_color,
            border_style: Some(s.border_style),
            corner_radii: Corners {
                top_left: Some(s.corner_radii.top_left),
                top_right: Some(s.corner_radii.top_right),
                bottom_right: Some(s.corner_radii.bottom_right),
                bottom_left: Some(s.corner_radii.bottom_left),
            },
            box_shadow: (!s.box_shadow.is_empty()).then_some(s.box_shadow),
            text: s.text,
            mouse_cursor: s.mouse_cursor,
            opacity: s.opacity,
            z_index: None,
        }
    }
}

fn align(a: AlignItems) -> prism::Align {
    match a {
        AlignItems::Start | AlignItems::FlexStart => prism::Align::Start,
        AlignItems::End | AlignItems::FlexEnd => prism::Align::End,
        AlignItems::Center => prism::Align::Center,
        AlignItems::Baseline => prism::Align::Baseline,
        AlignItems::Stretch => prism::Align::Stretch,
    }
}

fn justify(j: JustifyContent) -> prism::Justify {
    match j {
        AlignContent::Start | AlignContent::FlexStart => prism::Justify::Start,
        AlignContent::End | AlignContent::FlexEnd => prism::Justify::End,
        AlignContent::Center => prism::Justify::Center,
        AlignContent::Stretch => prism::Justify::Stretch,
        AlignContent::SpaceBetween => prism::Justify::SpaceBetween,
        AlignContent::SpaceEvenly => prism::Justify::SpaceEvenly,
        AlignContent::SpaceAround => prism::Justify::SpaceAround,
    }
}

impl StyleRefinement {
    pub fn refined(mut self, other: StyleRefinement) -> Self {
        self.refine(&other);
        self
    }

    /// Lays `other` over this refinement.
    pub fn refine(&mut self, o: &StyleRefinement) {
        macro_rules! take {
            ($($f:ident),*) => {$( if o.$f.is_some() { self.$f = o.$f.clone(); } )*};
        }
        take!(
            display,
            visibility,
            overflow_x,
            overflow_y,
            position,
            width,
            height,
            min_width,
            min_height,
            max_width,
            max_height,
            aspect_ratio,
            align_items,
            align_self,
            align_content,
            justify_content,
            gap_x,
            gap_y,
            flex_direction,
            flex_wrap,
            flex_basis,
            flex_grow,
            flex_shrink,
            background,
            border_color,
            border_style,
            box_shadow,
            mouse_cursor,
            opacity,
            z_index
        );
        macro_rules! edges {
            ($($f:ident),*) => {$(
                if o.$f.top.is_some() { self.$f.top = o.$f.top.clone(); }
                if o.$f.right.is_some() { self.$f.right = o.$f.right.clone(); }
                if o.$f.bottom.is_some() { self.$f.bottom = o.$f.bottom.clone(); }
                if o.$f.left.is_some() { self.$f.left = o.$f.left.clone(); }
            )*};
        }
        edges!(inset, margin, padding, border_widths);
        let c = &o.corner_radii;
        if c.top_left.is_some() {
            self.corner_radii.top_left = c.top_left;
        }
        if c.top_right.is_some() {
            self.corner_radii.top_right = c.top_right;
        }
        if c.bottom_right.is_some() {
            self.corner_radii.bottom_right = c.bottom_right;
        }
        if c.bottom_left.is_some() {
            self.corner_radii.bottom_left = c.bottom_left;
        }
        let t = &o.text;
        macro_rules! text {
            ($($f:ident),*) => {$( if t.$f.is_some() { self.text.$f = t.$f.clone(); } )*};
        }
        text!(
            color,
            font_family,
            font_size,
            line_height,
            font_weight,
            font_style,
            background_color,
            underline,
            strikethrough,
            white_space,
            text_overflow,
            text_align,
            line_clamp
        );
    }

    pub(crate) fn is_flex(&self) -> bool {
        self.display == Some(Display::Flex)
    }

    pub(crate) fn scrolls(&self) -> Option<prism::ScrollAxis> {
        if self.overflow_y == Some(Overflow::Scroll) {
            Some(prism::ScrollAxis::Vertical)
        } else if self.overflow_x == Some(Overflow::Scroll) {
            Some(prism::ScrollAxis::Horizontal)
        } else {
            None
        }
    }

    pub(crate) fn has_text(&self) -> bool {
        !self.text.is_empty()
    }

    /// The layout and box part of this style as a PrismSDK style. Text
    /// styles are applied to the leaves by the builder (they inherit).
    pub(crate) fn to_prism(&self) -> prism::Style {
        let mut s = prism::Style::default();
        self.apply_layout(&mut s);
        self.apply_visual(&mut s);
        s
    }

    /// Layout: display, flex, sizes, spacing, position.
    pub(crate) fn apply_layout(&self, s: &mut prism::Style) {
        match self.display.unwrap_or_default() {
            Display::Flex => {
                s.direction = match self.flex_direction.unwrap_or_default() {
                    FlexDirection::Row => prism::FlexDirection::Row,
                    FlexDirection::Column => prism::FlexDirection::Column,
                    FlexDirection::RowReverse => prism::FlexDirection::RowReverse,
                    FlexDirection::ColumnReverse => prism::FlexDirection::ColumnReverse,
                };
                s.wrap = matches!(self.flex_wrap, Some(FlexWrap::Wrap | FlexWrap::WrapReverse));
                s.align_items = self.align_items.map(align).unwrap_or(prism::Align::Stretch);
                s.justify_content = self
                    .justify_content
                    .map(justify)
                    .unwrap_or(prism::Justify::Start);
            }
            Display::Grid => {
                s.grid = true;
            }
            Display::Block => {
                // Block layout: children stacked, as wide as the box.
                s.direction = prism::FlexDirection::Column;
                s.align_items = prism::Align::Stretch;
                s.justify_content = prism::Justify::Start;
                if let Some(a) = self.align_items {
                    s.align_items = align(a);
                }
            }
            Display::None => s.display_none = true,
        }
        if self.visibility == Some(Visibility::Hidden) {
            s.opacity = 0.;
            s.hit_test = false;
        }
        if let Some(a) = self.align_self {
            s.align_self = Some(align(a));
        }
        let gx = self.gap_x.map(DefiniteLength::points);
        let gy = self.gap_y.map(DefiniteLength::points);
        if s.direction.is_row() {
            s.gap = gx.unwrap_or(0.);
        } else {
            s.gap = gy.unwrap_or(0.);
        }
        if s.wrap || s.grid {
            s.gap_x = gx;
            s.gap_y = gy;
        }
        if let Some(w) = self.width {
            s.width = w.to_prism();
        }
        if let Some(h) = self.height {
            s.height = h.to_prism();
        }
        if let Some(w) = self.min_width {
            s.min_width = w.to_prism();
        }
        if let Some(h) = self.min_height {
            s.min_height = h.to_prism();
        }
        if let Some(w) = self.max_width {
            s.max_width = w.to_prism();
        }
        if let Some(h) = self.max_height {
            s.max_height = h.to_prism();
        }
        s.aspect_ratio = self.aspect_ratio;
        if let Some(g) = self.flex_grow {
            s.flex_grow = g;
        }
        if let Some(sh) = self.flex_shrink {
            s.flex_shrink = sh;
        }
        if let Some(b) = self.flex_basis {
            s.flex_basis = b.to_prism();
        }
        // Margins: an `auto` side takes the free space.
        let m = &self.margin;
        let mut auto = [false; 4];
        let mut side = |l: Option<Length>, i: usize| -> f32 {
            match l {
                Some(Length::Auto) => {
                    auto[i] = true;
                    0.
                }
                Some(Length::Definite(d)) => d.points(),
                None => 0.,
            }
        };
        s.margin = prism::Edges {
            top: side(m.top, 0),
            right: side(m.right, 1),
            bottom: side(m.bottom, 2),
            left: side(m.left, 3),
        };
        s.margin_auto = auto;
        let p = &self.padding;
        let pad = |l: Option<DefiniteLength>| l.map(DefiniteLength::points).unwrap_or(0.);
        s.padding = prism::Edges {
            top: pad(p.top),
            right: pad(p.right),
            bottom: pad(p.bottom),
            left: pad(p.left),
        };
        s.padding_set =
            p.top.is_some() || p.right.is_some() || p.bottom.is_some() || p.left.is_some();
        if self.position == Some(Position::Absolute) {
            s.position = prism::Position::Absolute;
            let i = &self.inset;
            let len = |l: Option<Length>| l.map(Length::to_prism).unwrap_or(prism::Length::Auto);
            s.inset = prism::Inset {
                top: len(i.top),
                right: len(i.right),
                bottom: len(i.bottom),
                left: len(i.left),
            };
        }
        if let Some(z) = self.z_index {
            s.z_index = z;
        }
        if matches!(
            self.overflow_x,
            Some(Overflow::Hidden | Overflow::Clip | Overflow::Scroll)
        ) || matches!(
            self.overflow_y,
            Some(Overflow::Hidden | Overflow::Clip | Overflow::Scroll)
        ) {
            s.clip = true;
        }
    }

    /// Box decorations: background, border, corners, shadows, opacity,
    /// cursor.
    pub(crate) fn apply_visual(&self, s: &mut prism::Style) {
        if let Some(bg) = &self.background {
            match *bg {
                Background::Solid(c) => s.background = Some(c.to_prism()),
                Background::LinearGradient { angle, stops } => {
                    s.background = Some(stops[0].color.to_prism());
                    s.gradient = Some(prism::Gradient::linear_stops(
                        angle,
                        stops
                            .iter()
                            .map(|st| (st.color.to_prism(), st.percentage))
                            .collect::<Vec<_>>(),
                    ));
                }
            }
        }
        let b = &self.border_widths;
        let w = |l: Option<AbsoluteLength>| l.map(|a| a.px()).unwrap_or(0.);
        let (t, r, bo, l) = (w(b.top), w(b.right), w(b.bottom), w(b.left));
        let color = self.border_color.unwrap_or_else(transparent_black);
        if t > 0. || r > 0. || bo > 0. || l > 0. {
            if t == r && r == bo && bo == l {
                s.border_width = t;
                s.border_color = Some(color.to_prism());
                s.border_sides = Default::default();
            } else {
                let side = |v: f32| {
                    Some(prism::BorderSide {
                        width: v,
                        color: Some(if v > 0. {
                            color.to_prism()
                        } else {
                            prism::Color::TRANSPARENT
                        }),
                    })
                };
                s.border_width = 0.;
                s.border_sides = prism::BorderSides {
                    top: side(t),
                    right: side(r),
                    bottom: side(bo),
                    left: side(l),
                };
            }
        } else if b.top.is_some() || b.left.is_some() || b.right.is_some() || b.bottom.is_some() {
            s.border_width = 0.;
            s.border_sides = Default::default();
        }
        if self.border_style == Some(BorderStyle::Dashed) {
            s.border_style = prism::BorderStyle::Dashed;
        }
        let c = &self.corner_radii;
        let r = |l: Option<AbsoluteLength>| l.map(|a| a.px()).unwrap_or(0.);
        let radii = [
            (r(c.top_left), prism::Corners::TOP_LEADING),
            (r(c.top_right), prism::Corners::TOP_TRAILING),
            (r(c.bottom_right), prism::Corners::BOTTOM_TRAILING),
            (r(c.bottom_left), prism::Corners::BOTTOM_LEADING),
        ];
        let max = radii.iter().map(|(v, _)| *v).fold(0., f32::max);
        if max > 0. {
            s.corner_radius = max;
            s.rounded_corners = radii
                .iter()
                .filter(|(v, _)| *v > 0.)
                .fold(prism::Corners::NONE, |acc, (_, c)| acc | *c);
        }
        if let Some(shadows) = &self.box_shadow {
            s.shadows = shadows.iter().map(|b| b.to_prism()).collect();
        }
        if let Some(o) = self.opacity {
            s.opacity = o;
        }
        if let Some(c) = self.mouse_cursor {
            s.cursor = Some(c.to_prism());
        }
    }

    /// The visual changes of a state refinement (hover, active), as
    /// PrismSDK applies them over the base style.
    pub(crate) fn state_fn(&self) -> impl Fn(prism::Style) -> prism::Style + 'static {
        let r = self.clone();
        move |mut s: prism::Style| {
            r.apply_visual(&mut s);
            if let Some(c) = r.text.color {
                s.text_color = Some(c.to_prism());
            }
            s
        }
    }
}

/// GPUI's styling methods, over a `StyleRefinement`.
pub trait Styled: Sized {
    fn style(&mut self) -> &mut StyleRefinement;

    fn text_style(&mut self) -> &mut TextStyleRefinement {
        &mut self.style().text
    }

    fn refine_style(mut self, refinement: &StyleRefinement) -> Self {
        self.style().refine(refinement);
        self
    }

    // --- display and flex
    fn block(mut self) -> Self {
        self.style().display = Some(Display::Block);
        self
    }
    fn flex(mut self) -> Self {
        self.style().display = Some(Display::Flex);
        self
    }
    fn grid(mut self) -> Self {
        self.style().display = Some(Display::Grid);
        self
    }
    fn hidden(mut self) -> Self {
        self.style().display = Some(Display::None);
        self
    }
    fn visible(mut self) -> Self {
        self.style().visibility = Some(Visibility::Visible);
        self
    }
    fn invisible(mut self) -> Self {
        self.style().visibility = Some(Visibility::Hidden);
        self
    }
    fn flex_row(mut self) -> Self {
        self.style().flex_direction = Some(FlexDirection::Row);
        self
    }
    fn flex_col(mut self) -> Self {
        self.style().flex_direction = Some(FlexDirection::Column);
        self
    }
    fn flex_row_reverse(mut self) -> Self {
        self.style().flex_direction = Some(FlexDirection::RowReverse);
        self
    }
    fn flex_col_reverse(mut self) -> Self {
        self.style().flex_direction = Some(FlexDirection::ColumnReverse);
        self
    }
    fn flex_wrap(mut self) -> Self {
        self.style().flex_wrap = Some(FlexWrap::Wrap);
        self
    }
    fn flex_wrap_reverse(mut self) -> Self {
        self.style().flex_wrap = Some(FlexWrap::WrapReverse);
        self
    }
    fn flex_nowrap(mut self) -> Self {
        self.style().flex_wrap = Some(FlexWrap::NoWrap);
        self
    }
    fn flex_1(mut self) -> Self {
        let s = self.style();
        s.flex_grow = Some(1.);
        s.flex_shrink = Some(1.);
        s.flex_basis = Some(relative(0.).into());
        self
    }
    fn flex_auto(mut self) -> Self {
        let s = self.style();
        s.flex_grow = Some(1.);
        s.flex_shrink = Some(1.);
        s.flex_basis = Some(Length::Auto);
        self
    }
    fn flex_initial(mut self) -> Self {
        let s = self.style();
        s.flex_grow = Some(0.);
        s.flex_shrink = Some(1.);
        s.flex_basis = Some(Length::Auto);
        self
    }
    fn flex_none(mut self) -> Self {
        let s = self.style();
        s.flex_grow = Some(0.);
        s.flex_shrink = Some(0.);
        self
    }
    fn flex_grow(mut self) -> Self {
        self.style().flex_grow = Some(1.);
        self
    }
    fn flex_shrink(mut self) -> Self {
        self.style().flex_shrink = Some(1.);
        self
    }
    fn flex_shrink_0(mut self) -> Self {
        self.style().flex_shrink = Some(0.);
        self
    }
    fn flex_basis(mut self, basis: impl Into<Length>) -> Self {
        self.style().flex_basis = Some(basis.into());
        self
    }
    fn items_start(mut self) -> Self {
        self.style().align_items = Some(AlignItems::FlexStart);
        self
    }
    fn items_end(mut self) -> Self {
        self.style().align_items = Some(AlignItems::FlexEnd);
        self
    }
    fn items_center(mut self) -> Self {
        self.style().align_items = Some(AlignItems::Center);
        self
    }
    fn items_baseline(mut self) -> Self {
        self.style().align_items = Some(AlignItems::Baseline);
        self
    }
    fn items_stretch(mut self) -> Self {
        self.style().align_items = Some(AlignItems::Stretch);
        self
    }
    fn self_start(mut self) -> Self {
        self.style().align_self = Some(AlignItems::FlexStart);
        self
    }
    fn self_end(mut self) -> Self {
        self.style().align_self = Some(AlignItems::FlexEnd);
        self
    }
    fn self_center(mut self) -> Self {
        self.style().align_self = Some(AlignItems::Center);
        self
    }
    fn self_stretch(mut self) -> Self {
        self.style().align_self = Some(AlignItems::Stretch);
        self
    }
    fn self_flex_start(self) -> Self {
        self.self_start()
    }
    fn self_flex_end(self) -> Self {
        self.self_end()
    }
    fn justify_start(mut self) -> Self {
        self.style().justify_content = Some(AlignContent::Start);
        self
    }
    fn justify_end(mut self) -> Self {
        self.style().justify_content = Some(AlignContent::End);
        self
    }
    fn justify_center(mut self) -> Self {
        self.style().justify_content = Some(AlignContent::Center);
        self
    }
    fn justify_between(mut self) -> Self {
        self.style().justify_content = Some(AlignContent::SpaceBetween);
        self
    }
    fn justify_around(mut self) -> Self {
        self.style().justify_content = Some(AlignContent::SpaceAround);
        self
    }
    fn justify_evenly(mut self) -> Self {
        self.style().justify_content = Some(AlignContent::SpaceEvenly);
        self
    }
    fn content_normal(self) -> Self {
        self
    }
    fn content_center(mut self) -> Self {
        self.style().align_content = Some(AlignContent::Center);
        self
    }
    fn content_start(mut self) -> Self {
        self.style().align_content = Some(AlignContent::FlexStart);
        self
    }
    fn content_end(mut self) -> Self {
        self.style().align_content = Some(AlignContent::FlexEnd);
        self
    }
    fn content_between(mut self) -> Self {
        self.style().align_content = Some(AlignContent::SpaceBetween);
        self
    }
    fn content_stretch(mut self) -> Self {
        self.style().align_content = Some(AlignContent::Stretch);
        self
    }

    // --- position
    fn relative(mut self) -> Self {
        self.style().position = Some(Position::Relative);
        self
    }
    fn absolute(mut self) -> Self {
        self.style().position = Some(Position::Absolute);
        self
    }
    fn top(mut self, v: impl Into<Length>) -> Self {
        self.style().inset.top = Some(v.into());
        self
    }
    fn bottom(mut self, v: impl Into<Length>) -> Self {
        self.style().inset.bottom = Some(v.into());
        self
    }
    fn left(mut self, v: impl Into<Length>) -> Self {
        self.style().inset.left = Some(v.into());
        self
    }
    fn right(mut self, v: impl Into<Length>) -> Self {
        self.style().inset.right = Some(v.into());
        self
    }
    fn inset(mut self, v: impl Into<Length>) -> Self {
        let v = v.into();
        self.style().inset = Edges::all(Some(v));
        self
    }

    // --- sizes
    fn w(mut self, v: impl Into<Length>) -> Self {
        self.style().width = Some(v.into());
        self
    }
    fn h(mut self, v: impl Into<Length>) -> Self {
        self.style().height = Some(v.into());
        self
    }
    fn size(mut self, v: impl Into<Length>) -> Self {
        let v = v.into();
        self.style().width = Some(v);
        self.style().height = Some(v);
        self
    }
    fn min_w(mut self, v: impl Into<Length>) -> Self {
        self.style().min_width = Some(v.into());
        self
    }
    fn min_h(mut self, v: impl Into<Length>) -> Self {
        self.style().min_height = Some(v.into());
        self
    }
    fn max_w(mut self, v: impl Into<Length>) -> Self {
        self.style().max_width = Some(v.into());
        self
    }
    fn max_h(mut self, v: impl Into<Length>) -> Self {
        self.style().max_height = Some(v.into());
        self
    }
    fn min_size(mut self, v: impl Into<Length>) -> Self {
        let v = v.into();
        self.style().min_width = Some(v);
        self.style().min_height = Some(v);
        self
    }
    fn aspect_ratio(mut self, ratio: f32) -> Self {
        self.style().aspect_ratio = Some(ratio);
        self
    }
    fn aspect_square(self) -> Self {
        self.aspect_ratio(1.)
    }

    // --- spacing
    fn m(mut self, v: impl Into<Length>) -> Self {
        let v = v.into();
        self.style().margin = Edges::all(Some(v));
        self
    }
    fn mt(mut self, v: impl Into<Length>) -> Self {
        self.style().margin.top = Some(v.into());
        self
    }
    fn mb(mut self, v: impl Into<Length>) -> Self {
        self.style().margin.bottom = Some(v.into());
        self
    }
    fn ml(mut self, v: impl Into<Length>) -> Self {
        self.style().margin.left = Some(v.into());
        self
    }
    fn mr(mut self, v: impl Into<Length>) -> Self {
        self.style().margin.right = Some(v.into());
        self
    }
    fn mx(mut self, v: impl Into<Length>) -> Self {
        let v = v.into();
        self.style().margin.left = Some(v);
        self.style().margin.right = Some(v);
        self
    }
    fn my(mut self, v: impl Into<Length>) -> Self {
        let v = v.into();
        self.style().margin.top = Some(v);
        self.style().margin.bottom = Some(v);
        self
    }
    fn p(mut self, v: impl Into<DefiniteLength>) -> Self {
        let v = v.into();
        self.style().padding = Edges::all(Some(v));
        self
    }
    fn pt(mut self, v: impl Into<DefiniteLength>) -> Self {
        self.style().padding.top = Some(v.into());
        self
    }
    fn pb(mut self, v: impl Into<DefiniteLength>) -> Self {
        self.style().padding.bottom = Some(v.into());
        self
    }
    fn pl(mut self, v: impl Into<DefiniteLength>) -> Self {
        self.style().padding.left = Some(v.into());
        self
    }
    fn pr(mut self, v: impl Into<DefiniteLength>) -> Self {
        self.style().padding.right = Some(v.into());
        self
    }
    fn px(mut self, v: impl Into<DefiniteLength>) -> Self {
        let v = v.into();
        self.style().padding.left = Some(v);
        self.style().padding.right = Some(v);
        self
    }
    fn py(mut self, v: impl Into<DefiniteLength>) -> Self {
        let v = v.into();
        self.style().padding.top = Some(v);
        self.style().padding.bottom = Some(v);
        self
    }
    fn gap(mut self, v: impl Into<DefiniteLength>) -> Self {
        let v = v.into();
        self.style().gap_x = Some(v);
        self.style().gap_y = Some(v);
        self
    }
    fn gap_x(mut self, v: impl Into<DefiniteLength>) -> Self {
        self.style().gap_x = Some(v.into());
        self
    }
    fn gap_y(mut self, v: impl Into<DefiniteLength>) -> Self {
        self.style().gap_y = Some(v.into());
        self
    }

    // --- overflow
    fn overflow_hidden(mut self) -> Self {
        self.style().overflow_x = Some(Overflow::Hidden);
        self.style().overflow_y = Some(Overflow::Hidden);
        self
    }
    fn overflow_x_hidden(mut self) -> Self {
        self.style().overflow_x = Some(Overflow::Hidden);
        self
    }
    fn overflow_y_hidden(mut self) -> Self {
        self.style().overflow_y = Some(Overflow::Hidden);
        self
    }

    // --- background, border, corners
    fn bg(mut self, fill: impl Into<Background>) -> Self {
        self.style().background = Some(fill.into());
        self
    }
    fn border_color(mut self, color: impl Into<Hsla>) -> Self {
        self.style().border_color = Some(color.into());
        self
    }
    fn border_dashed(mut self) -> Self {
        self.style().border_style = Some(BorderStyle::Dashed);
        self
    }
    fn border_w(mut self, w: impl Into<AbsoluteLength>) -> Self {
        let w = w.into();
        self.style().border_widths = Edges::all(Some(w));
        self
    }
    fn rounded(mut self, r: impl Into<AbsoluteLength>) -> Self {
        let r = r.into();
        self.style().corner_radii = Corners::all(Some(r));
        self
    }
    fn rounded_tl(mut self, r: impl Into<AbsoluteLength>) -> Self {
        self.style().corner_radii.top_left = Some(r.into());
        self
    }
    fn rounded_tr(mut self, r: impl Into<AbsoluteLength>) -> Self {
        self.style().corner_radii.top_right = Some(r.into());
        self
    }
    fn rounded_bl(mut self, r: impl Into<AbsoluteLength>) -> Self {
        self.style().corner_radii.bottom_left = Some(r.into());
        self
    }
    fn rounded_br(mut self, r: impl Into<AbsoluteLength>) -> Self {
        self.style().corner_radii.bottom_right = Some(r.into());
        self
    }
    fn rounded_t(mut self, r: impl Into<AbsoluteLength>) -> Self {
        let r = r.into();
        self.style().corner_radii.top_left = Some(r);
        self.style().corner_radii.top_right = Some(r);
        self
    }
    fn rounded_b(mut self, r: impl Into<AbsoluteLength>) -> Self {
        let r = r.into();
        self.style().corner_radii.bottom_left = Some(r);
        self.style().corner_radii.bottom_right = Some(r);
        self
    }
    fn rounded_l(mut self, r: impl Into<AbsoluteLength>) -> Self {
        let r = r.into();
        self.style().corner_radii.top_left = Some(r);
        self.style().corner_radii.bottom_left = Some(r);
        self
    }
    fn rounded_r(mut self, r: impl Into<AbsoluteLength>) -> Self {
        let r = r.into();
        self.style().corner_radii.top_right = Some(r);
        self.style().corner_radii.bottom_right = Some(r);
        self
    }
    fn shadow(mut self, shadows: impl Into<Vec<BoxShadow>>) -> Self {
        self.style().box_shadow = Some(shadows.into());
        self
    }
    fn opacity(mut self, opacity: f32) -> Self {
        self.style().opacity = Some(opacity);
        self
    }
    fn cursor(mut self, cursor: CursorStyle) -> Self {
        self.style().mouse_cursor = Some(cursor);
        self
    }

    // --- text
    fn text_color(mut self, color: impl Into<Hsla>) -> Self {
        self.style().text.color = Some(color.into());
        self
    }
    fn text_bg(mut self, color: impl Into<Hsla>) -> Self {
        self.style().text.background_color = Some(color.into());
        self
    }
    fn text_size(mut self, size: impl Into<AbsoluteLength>) -> Self {
        self.style().text.font_size = Some(size.into());
        self
    }
    fn font_weight(mut self, weight: FontWeight) -> Self {
        self.style().text.font_weight = Some(weight);
        self
    }
    fn font_family(mut self, family: impl Into<SharedString>) -> Self {
        self.style().text.font_family = Some(family.into());
        self
    }
    fn font(mut self, font: Font) -> Self {
        let t = &mut self.style().text;
        t.font_family = Some(font.family);
        t.font_weight = Some(font.weight);
        t.font_style = Some(font.style);
        self
    }
    fn italic(mut self) -> Self {
        self.style().text.font_style = Some(FontStyle::Italic);
        self
    }
    fn not_italic(mut self) -> Self {
        self.style().text.font_style = Some(FontStyle::Normal);
        self
    }
    fn underline(mut self) -> Self {
        self.style().text.underline = Some(UnderlineStyle {
            thickness: px(1.),
            ..Default::default()
        });
        self
    }
    fn line_through(mut self) -> Self {
        self.style().text.strikethrough = Some(StrikethroughStyle {
            thickness: px(1.),
            ..Default::default()
        });
        self
    }
    fn line_height(mut self, h: impl Into<DefiniteLength>) -> Self {
        self.style().text.line_height = Some(h.into());
        self
    }
    fn whitespace_nowrap(mut self) -> Self {
        self.style().text.white_space = Some(WhiteSpace::Nowrap);
        self
    }
    fn whitespace_normal(mut self) -> Self {
        self.style().text.white_space = Some(WhiteSpace::Normal);
        self
    }
    fn text_ellipsis(mut self) -> Self {
        self.style().text.text_overflow = Some(TextOverflow::Truncate("…".into()));
        self
    }
    fn text_ellipsis_start(mut self) -> Self {
        self.style().text.text_overflow = Some(TextOverflow::TruncateStart("…".into()));
        self
    }
    fn truncate(self) -> Self {
        self.overflow_hidden().whitespace_nowrap().text_ellipsis()
    }
    fn line_clamp(mut self, lines: usize) -> Self {
        self.style().text.line_clamp = Some(lines);
        self
    }
    fn text_left(mut self) -> Self {
        self.style().text.text_align = Some(TextAlign::Left);
        self
    }
    fn text_center(mut self) -> Self {
        self.style().text.text_align = Some(TextAlign::Center);
        self
    }
    fn text_right(mut self) -> Self {
        self.style().text.text_align = Some(TextAlign::Right);
        self
    }
    fn text_align(mut self, align: TextAlign) -> Self {
        self.style().text.text_align = Some(align);
        self
    }

    fn w_0(self) -> Self {
        self.w(crate::style::Length::from(px(0.)))
    }
    fn w_0p5(self) -> Self {
        self.w(crate::style::Length::from(rems(0.125)))
    }
    fn w_1(self) -> Self {
        self.w(crate::style::Length::from(rems(0.25)))
    }
    fn w_1p5(self) -> Self {
        self.w(crate::style::Length::from(rems(0.375)))
    }
    fn w_2(self) -> Self {
        self.w(crate::style::Length::from(rems(0.5)))
    }
    fn w_2p5(self) -> Self {
        self.w(crate::style::Length::from(rems(0.625)))
    }
    fn w_3(self) -> Self {
        self.w(crate::style::Length::from(rems(0.75)))
    }
    fn w_3p5(self) -> Self {
        self.w(crate::style::Length::from(rems(0.875)))
    }
    fn w_4(self) -> Self {
        self.w(crate::style::Length::from(rems(1.)))
    }
    fn w_5(self) -> Self {
        self.w(crate::style::Length::from(rems(1.25)))
    }
    fn w_6(self) -> Self {
        self.w(crate::style::Length::from(rems(1.5)))
    }
    fn w_7(self) -> Self {
        self.w(crate::style::Length::from(rems(1.75)))
    }
    fn w_8(self) -> Self {
        self.w(crate::style::Length::from(rems(2.)))
    }
    fn w_9(self) -> Self {
        self.w(crate::style::Length::from(rems(2.25)))
    }
    fn w_10(self) -> Self {
        self.w(crate::style::Length::from(rems(2.5)))
    }
    fn w_11(self) -> Self {
        self.w(crate::style::Length::from(rems(2.75)))
    }
    fn w_12(self) -> Self {
        self.w(crate::style::Length::from(rems(3.)))
    }
    fn w_16(self) -> Self {
        self.w(crate::style::Length::from(rems(4.)))
    }
    fn w_20(self) -> Self {
        self.w(crate::style::Length::from(rems(5.)))
    }
    fn w_24(self) -> Self {
        self.w(crate::style::Length::from(rems(6.)))
    }
    fn w_32(self) -> Self {
        self.w(crate::style::Length::from(rems(8.)))
    }
    fn w_40(self) -> Self {
        self.w(crate::style::Length::from(rems(10.)))
    }
    fn w_48(self) -> Self {
        self.w(crate::style::Length::from(rems(12.)))
    }
    fn w_56(self) -> Self {
        self.w(crate::style::Length::from(rems(14.)))
    }
    fn w_64(self) -> Self {
        self.w(crate::style::Length::from(rems(16.)))
    }
    fn w_72(self) -> Self {
        self.w(crate::style::Length::from(rems(18.)))
    }
    fn w_80(self) -> Self {
        self.w(crate::style::Length::from(rems(20.)))
    }
    fn w_96(self) -> Self {
        self.w(crate::style::Length::from(rems(24.)))
    }
    fn w_112(self) -> Self {
        self.w(crate::style::Length::from(rems(28.)))
    }
    fn w_128(self) -> Self {
        self.w(crate::style::Length::from(rems(32.)))
    }
    fn w_px(self) -> Self {
        self.w(crate::style::Length::from(px(1.)))
    }
    fn w_full(self) -> Self {
        self.w(crate::style::Length::from(relative(1.)))
    }
    fn w_auto(self) -> Self {
        self.w(crate::style::Length::Auto)
    }
    fn w_1_2(self) -> Self {
        self.w(crate::style::Length::from(relative(0.5)))
    }
    fn w_1_3(self) -> Self {
        self.w(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn w_2_3(self) -> Self {
        self.w(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn w_1_4(self) -> Self {
        self.w(crate::style::Length::from(relative(0.25)))
    }
    fn w_2_4(self) -> Self {
        self.w(crate::style::Length::from(relative(0.5)))
    }
    fn w_3_4(self) -> Self {
        self.w(crate::style::Length::from(relative(0.75)))
    }
    fn w_1_5(self) -> Self {
        self.w(crate::style::Length::from(relative(0.2)))
    }
    fn w_2_5(self) -> Self {
        self.w(crate::style::Length::from(relative(0.4)))
    }
    fn w_3_5(self) -> Self {
        self.w(crate::style::Length::from(relative(0.6)))
    }
    fn w_4_5(self) -> Self {
        self.w(crate::style::Length::from(relative(0.8)))
    }
    fn w_1_6(self) -> Self {
        self.w(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn w_5_6(self) -> Self {
        self.w(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn w_1_12(self) -> Self {
        self.w(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn h_0(self) -> Self {
        self.h(crate::style::Length::from(px(0.)))
    }
    fn h_0p5(self) -> Self {
        self.h(crate::style::Length::from(rems(0.125)))
    }
    fn h_1(self) -> Self {
        self.h(crate::style::Length::from(rems(0.25)))
    }
    fn h_1p5(self) -> Self {
        self.h(crate::style::Length::from(rems(0.375)))
    }
    fn h_2(self) -> Self {
        self.h(crate::style::Length::from(rems(0.5)))
    }
    fn h_2p5(self) -> Self {
        self.h(crate::style::Length::from(rems(0.625)))
    }
    fn h_3(self) -> Self {
        self.h(crate::style::Length::from(rems(0.75)))
    }
    fn h_3p5(self) -> Self {
        self.h(crate::style::Length::from(rems(0.875)))
    }
    fn h_4(self) -> Self {
        self.h(crate::style::Length::from(rems(1.)))
    }
    fn h_5(self) -> Self {
        self.h(crate::style::Length::from(rems(1.25)))
    }
    fn h_6(self) -> Self {
        self.h(crate::style::Length::from(rems(1.5)))
    }
    fn h_7(self) -> Self {
        self.h(crate::style::Length::from(rems(1.75)))
    }
    fn h_8(self) -> Self {
        self.h(crate::style::Length::from(rems(2.)))
    }
    fn h_9(self) -> Self {
        self.h(crate::style::Length::from(rems(2.25)))
    }
    fn h_10(self) -> Self {
        self.h(crate::style::Length::from(rems(2.5)))
    }
    fn h_11(self) -> Self {
        self.h(crate::style::Length::from(rems(2.75)))
    }
    fn h_12(self) -> Self {
        self.h(crate::style::Length::from(rems(3.)))
    }
    fn h_16(self) -> Self {
        self.h(crate::style::Length::from(rems(4.)))
    }
    fn h_20(self) -> Self {
        self.h(crate::style::Length::from(rems(5.)))
    }
    fn h_24(self) -> Self {
        self.h(crate::style::Length::from(rems(6.)))
    }
    fn h_32(self) -> Self {
        self.h(crate::style::Length::from(rems(8.)))
    }
    fn h_40(self) -> Self {
        self.h(crate::style::Length::from(rems(10.)))
    }
    fn h_48(self) -> Self {
        self.h(crate::style::Length::from(rems(12.)))
    }
    fn h_56(self) -> Self {
        self.h(crate::style::Length::from(rems(14.)))
    }
    fn h_64(self) -> Self {
        self.h(crate::style::Length::from(rems(16.)))
    }
    fn h_72(self) -> Self {
        self.h(crate::style::Length::from(rems(18.)))
    }
    fn h_80(self) -> Self {
        self.h(crate::style::Length::from(rems(20.)))
    }
    fn h_96(self) -> Self {
        self.h(crate::style::Length::from(rems(24.)))
    }
    fn h_112(self) -> Self {
        self.h(crate::style::Length::from(rems(28.)))
    }
    fn h_128(self) -> Self {
        self.h(crate::style::Length::from(rems(32.)))
    }
    fn h_px(self) -> Self {
        self.h(crate::style::Length::from(px(1.)))
    }
    fn h_full(self) -> Self {
        self.h(crate::style::Length::from(relative(1.)))
    }
    fn h_auto(self) -> Self {
        self.h(crate::style::Length::Auto)
    }
    fn h_1_2(self) -> Self {
        self.h(crate::style::Length::from(relative(0.5)))
    }
    fn h_1_3(self) -> Self {
        self.h(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn h_2_3(self) -> Self {
        self.h(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn h_1_4(self) -> Self {
        self.h(crate::style::Length::from(relative(0.25)))
    }
    fn h_2_4(self) -> Self {
        self.h(crate::style::Length::from(relative(0.5)))
    }
    fn h_3_4(self) -> Self {
        self.h(crate::style::Length::from(relative(0.75)))
    }
    fn h_1_5(self) -> Self {
        self.h(crate::style::Length::from(relative(0.2)))
    }
    fn h_2_5(self) -> Self {
        self.h(crate::style::Length::from(relative(0.4)))
    }
    fn h_3_5(self) -> Self {
        self.h(crate::style::Length::from(relative(0.6)))
    }
    fn h_4_5(self) -> Self {
        self.h(crate::style::Length::from(relative(0.8)))
    }
    fn h_1_6(self) -> Self {
        self.h(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn h_5_6(self) -> Self {
        self.h(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn h_1_12(self) -> Self {
        self.h(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn size_0(self) -> Self {
        self.size(crate::style::Length::from(px(0.)))
    }
    fn size_0p5(self) -> Self {
        self.size(crate::style::Length::from(rems(0.125)))
    }
    fn size_1(self) -> Self {
        self.size(crate::style::Length::from(rems(0.25)))
    }
    fn size_1p5(self) -> Self {
        self.size(crate::style::Length::from(rems(0.375)))
    }
    fn size_2(self) -> Self {
        self.size(crate::style::Length::from(rems(0.5)))
    }
    fn size_2p5(self) -> Self {
        self.size(crate::style::Length::from(rems(0.625)))
    }
    fn size_3(self) -> Self {
        self.size(crate::style::Length::from(rems(0.75)))
    }
    fn size_3p5(self) -> Self {
        self.size(crate::style::Length::from(rems(0.875)))
    }
    fn size_4(self) -> Self {
        self.size(crate::style::Length::from(rems(1.)))
    }
    fn size_5(self) -> Self {
        self.size(crate::style::Length::from(rems(1.25)))
    }
    fn size_6(self) -> Self {
        self.size(crate::style::Length::from(rems(1.5)))
    }
    fn size_7(self) -> Self {
        self.size(crate::style::Length::from(rems(1.75)))
    }
    fn size_8(self) -> Self {
        self.size(crate::style::Length::from(rems(2.)))
    }
    fn size_9(self) -> Self {
        self.size(crate::style::Length::from(rems(2.25)))
    }
    fn size_10(self) -> Self {
        self.size(crate::style::Length::from(rems(2.5)))
    }
    fn size_11(self) -> Self {
        self.size(crate::style::Length::from(rems(2.75)))
    }
    fn size_12(self) -> Self {
        self.size(crate::style::Length::from(rems(3.)))
    }
    fn size_16(self) -> Self {
        self.size(crate::style::Length::from(rems(4.)))
    }
    fn size_20(self) -> Self {
        self.size(crate::style::Length::from(rems(5.)))
    }
    fn size_24(self) -> Self {
        self.size(crate::style::Length::from(rems(6.)))
    }
    fn size_32(self) -> Self {
        self.size(crate::style::Length::from(rems(8.)))
    }
    fn size_40(self) -> Self {
        self.size(crate::style::Length::from(rems(10.)))
    }
    fn size_48(self) -> Self {
        self.size(crate::style::Length::from(rems(12.)))
    }
    fn size_56(self) -> Self {
        self.size(crate::style::Length::from(rems(14.)))
    }
    fn size_64(self) -> Self {
        self.size(crate::style::Length::from(rems(16.)))
    }
    fn size_72(self) -> Self {
        self.size(crate::style::Length::from(rems(18.)))
    }
    fn size_80(self) -> Self {
        self.size(crate::style::Length::from(rems(20.)))
    }
    fn size_96(self) -> Self {
        self.size(crate::style::Length::from(rems(24.)))
    }
    fn size_112(self) -> Self {
        self.size(crate::style::Length::from(rems(28.)))
    }
    fn size_128(self) -> Self {
        self.size(crate::style::Length::from(rems(32.)))
    }
    fn size_px(self) -> Self {
        self.size(crate::style::Length::from(px(1.)))
    }
    fn size_full(self) -> Self {
        self.size(crate::style::Length::from(relative(1.)))
    }
    fn size_auto(self) -> Self {
        self.size(crate::style::Length::Auto)
    }
    fn size_1_2(self) -> Self {
        self.size(crate::style::Length::from(relative(0.5)))
    }
    fn size_1_3(self) -> Self {
        self.size(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn size_2_3(self) -> Self {
        self.size(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn size_1_4(self) -> Self {
        self.size(crate::style::Length::from(relative(0.25)))
    }
    fn size_2_4(self) -> Self {
        self.size(crate::style::Length::from(relative(0.5)))
    }
    fn size_3_4(self) -> Self {
        self.size(crate::style::Length::from(relative(0.75)))
    }
    fn size_1_5(self) -> Self {
        self.size(crate::style::Length::from(relative(0.2)))
    }
    fn size_2_5(self) -> Self {
        self.size(crate::style::Length::from(relative(0.4)))
    }
    fn size_3_5(self) -> Self {
        self.size(crate::style::Length::from(relative(0.6)))
    }
    fn size_4_5(self) -> Self {
        self.size(crate::style::Length::from(relative(0.8)))
    }
    fn size_1_6(self) -> Self {
        self.size(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn size_5_6(self) -> Self {
        self.size(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn size_1_12(self) -> Self {
        self.size(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn min_w_0(self) -> Self {
        self.min_w(crate::style::Length::from(px(0.)))
    }
    fn min_w_0p5(self) -> Self {
        self.min_w(crate::style::Length::from(rems(0.125)))
    }
    fn min_w_1(self) -> Self {
        self.min_w(crate::style::Length::from(rems(0.25)))
    }
    fn min_w_1p5(self) -> Self {
        self.min_w(crate::style::Length::from(rems(0.375)))
    }
    fn min_w_2(self) -> Self {
        self.min_w(crate::style::Length::from(rems(0.5)))
    }
    fn min_w_2p5(self) -> Self {
        self.min_w(crate::style::Length::from(rems(0.625)))
    }
    fn min_w_3(self) -> Self {
        self.min_w(crate::style::Length::from(rems(0.75)))
    }
    fn min_w_3p5(self) -> Self {
        self.min_w(crate::style::Length::from(rems(0.875)))
    }
    fn min_w_4(self) -> Self {
        self.min_w(crate::style::Length::from(rems(1.)))
    }
    fn min_w_5(self) -> Self {
        self.min_w(crate::style::Length::from(rems(1.25)))
    }
    fn min_w_6(self) -> Self {
        self.min_w(crate::style::Length::from(rems(1.5)))
    }
    fn min_w_7(self) -> Self {
        self.min_w(crate::style::Length::from(rems(1.75)))
    }
    fn min_w_8(self) -> Self {
        self.min_w(crate::style::Length::from(rems(2.)))
    }
    fn min_w_9(self) -> Self {
        self.min_w(crate::style::Length::from(rems(2.25)))
    }
    fn min_w_10(self) -> Self {
        self.min_w(crate::style::Length::from(rems(2.5)))
    }
    fn min_w_11(self) -> Self {
        self.min_w(crate::style::Length::from(rems(2.75)))
    }
    fn min_w_12(self) -> Self {
        self.min_w(crate::style::Length::from(rems(3.)))
    }
    fn min_w_16(self) -> Self {
        self.min_w(crate::style::Length::from(rems(4.)))
    }
    fn min_w_20(self) -> Self {
        self.min_w(crate::style::Length::from(rems(5.)))
    }
    fn min_w_24(self) -> Self {
        self.min_w(crate::style::Length::from(rems(6.)))
    }
    fn min_w_32(self) -> Self {
        self.min_w(crate::style::Length::from(rems(8.)))
    }
    fn min_w_40(self) -> Self {
        self.min_w(crate::style::Length::from(rems(10.)))
    }
    fn min_w_48(self) -> Self {
        self.min_w(crate::style::Length::from(rems(12.)))
    }
    fn min_w_56(self) -> Self {
        self.min_w(crate::style::Length::from(rems(14.)))
    }
    fn min_w_64(self) -> Self {
        self.min_w(crate::style::Length::from(rems(16.)))
    }
    fn min_w_72(self) -> Self {
        self.min_w(crate::style::Length::from(rems(18.)))
    }
    fn min_w_80(self) -> Self {
        self.min_w(crate::style::Length::from(rems(20.)))
    }
    fn min_w_96(self) -> Self {
        self.min_w(crate::style::Length::from(rems(24.)))
    }
    fn min_w_112(self) -> Self {
        self.min_w(crate::style::Length::from(rems(28.)))
    }
    fn min_w_128(self) -> Self {
        self.min_w(crate::style::Length::from(rems(32.)))
    }
    fn min_w_px(self) -> Self {
        self.min_w(crate::style::Length::from(px(1.)))
    }
    fn min_w_full(self) -> Self {
        self.min_w(crate::style::Length::from(relative(1.)))
    }
    fn min_w_auto(self) -> Self {
        self.min_w(crate::style::Length::Auto)
    }
    fn min_w_1_2(self) -> Self {
        self.min_w(crate::style::Length::from(relative(0.5)))
    }
    fn min_w_1_3(self) -> Self {
        self.min_w(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn min_w_2_3(self) -> Self {
        self.min_w(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn min_w_1_4(self) -> Self {
        self.min_w(crate::style::Length::from(relative(0.25)))
    }
    fn min_w_2_4(self) -> Self {
        self.min_w(crate::style::Length::from(relative(0.5)))
    }
    fn min_w_3_4(self) -> Self {
        self.min_w(crate::style::Length::from(relative(0.75)))
    }
    fn min_w_1_5(self) -> Self {
        self.min_w(crate::style::Length::from(relative(0.2)))
    }
    fn min_w_2_5(self) -> Self {
        self.min_w(crate::style::Length::from(relative(0.4)))
    }
    fn min_w_3_5(self) -> Self {
        self.min_w(crate::style::Length::from(relative(0.6)))
    }
    fn min_w_4_5(self) -> Self {
        self.min_w(crate::style::Length::from(relative(0.8)))
    }
    fn min_w_1_6(self) -> Self {
        self.min_w(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn min_w_5_6(self) -> Self {
        self.min_w(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn min_w_1_12(self) -> Self {
        self.min_w(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn min_h_0(self) -> Self {
        self.min_h(crate::style::Length::from(px(0.)))
    }
    fn min_h_0p5(self) -> Self {
        self.min_h(crate::style::Length::from(rems(0.125)))
    }
    fn min_h_1(self) -> Self {
        self.min_h(crate::style::Length::from(rems(0.25)))
    }
    fn min_h_1p5(self) -> Self {
        self.min_h(crate::style::Length::from(rems(0.375)))
    }
    fn min_h_2(self) -> Self {
        self.min_h(crate::style::Length::from(rems(0.5)))
    }
    fn min_h_2p5(self) -> Self {
        self.min_h(crate::style::Length::from(rems(0.625)))
    }
    fn min_h_3(self) -> Self {
        self.min_h(crate::style::Length::from(rems(0.75)))
    }
    fn min_h_3p5(self) -> Self {
        self.min_h(crate::style::Length::from(rems(0.875)))
    }
    fn min_h_4(self) -> Self {
        self.min_h(crate::style::Length::from(rems(1.)))
    }
    fn min_h_5(self) -> Self {
        self.min_h(crate::style::Length::from(rems(1.25)))
    }
    fn min_h_6(self) -> Self {
        self.min_h(crate::style::Length::from(rems(1.5)))
    }
    fn min_h_7(self) -> Self {
        self.min_h(crate::style::Length::from(rems(1.75)))
    }
    fn min_h_8(self) -> Self {
        self.min_h(crate::style::Length::from(rems(2.)))
    }
    fn min_h_9(self) -> Self {
        self.min_h(crate::style::Length::from(rems(2.25)))
    }
    fn min_h_10(self) -> Self {
        self.min_h(crate::style::Length::from(rems(2.5)))
    }
    fn min_h_11(self) -> Self {
        self.min_h(crate::style::Length::from(rems(2.75)))
    }
    fn min_h_12(self) -> Self {
        self.min_h(crate::style::Length::from(rems(3.)))
    }
    fn min_h_16(self) -> Self {
        self.min_h(crate::style::Length::from(rems(4.)))
    }
    fn min_h_20(self) -> Self {
        self.min_h(crate::style::Length::from(rems(5.)))
    }
    fn min_h_24(self) -> Self {
        self.min_h(crate::style::Length::from(rems(6.)))
    }
    fn min_h_32(self) -> Self {
        self.min_h(crate::style::Length::from(rems(8.)))
    }
    fn min_h_40(self) -> Self {
        self.min_h(crate::style::Length::from(rems(10.)))
    }
    fn min_h_48(self) -> Self {
        self.min_h(crate::style::Length::from(rems(12.)))
    }
    fn min_h_56(self) -> Self {
        self.min_h(crate::style::Length::from(rems(14.)))
    }
    fn min_h_64(self) -> Self {
        self.min_h(crate::style::Length::from(rems(16.)))
    }
    fn min_h_72(self) -> Self {
        self.min_h(crate::style::Length::from(rems(18.)))
    }
    fn min_h_80(self) -> Self {
        self.min_h(crate::style::Length::from(rems(20.)))
    }
    fn min_h_96(self) -> Self {
        self.min_h(crate::style::Length::from(rems(24.)))
    }
    fn min_h_112(self) -> Self {
        self.min_h(crate::style::Length::from(rems(28.)))
    }
    fn min_h_128(self) -> Self {
        self.min_h(crate::style::Length::from(rems(32.)))
    }
    fn min_h_px(self) -> Self {
        self.min_h(crate::style::Length::from(px(1.)))
    }
    fn min_h_full(self) -> Self {
        self.min_h(crate::style::Length::from(relative(1.)))
    }
    fn min_h_auto(self) -> Self {
        self.min_h(crate::style::Length::Auto)
    }
    fn min_h_1_2(self) -> Self {
        self.min_h(crate::style::Length::from(relative(0.5)))
    }
    fn min_h_1_3(self) -> Self {
        self.min_h(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn min_h_2_3(self) -> Self {
        self.min_h(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn min_h_1_4(self) -> Self {
        self.min_h(crate::style::Length::from(relative(0.25)))
    }
    fn min_h_2_4(self) -> Self {
        self.min_h(crate::style::Length::from(relative(0.5)))
    }
    fn min_h_3_4(self) -> Self {
        self.min_h(crate::style::Length::from(relative(0.75)))
    }
    fn min_h_1_5(self) -> Self {
        self.min_h(crate::style::Length::from(relative(0.2)))
    }
    fn min_h_2_5(self) -> Self {
        self.min_h(crate::style::Length::from(relative(0.4)))
    }
    fn min_h_3_5(self) -> Self {
        self.min_h(crate::style::Length::from(relative(0.6)))
    }
    fn min_h_4_5(self) -> Self {
        self.min_h(crate::style::Length::from(relative(0.8)))
    }
    fn min_h_1_6(self) -> Self {
        self.min_h(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn min_h_5_6(self) -> Self {
        self.min_h(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn min_h_1_12(self) -> Self {
        self.min_h(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn max_w_0(self) -> Self {
        self.max_w(crate::style::Length::from(px(0.)))
    }
    fn max_w_0p5(self) -> Self {
        self.max_w(crate::style::Length::from(rems(0.125)))
    }
    fn max_w_1(self) -> Self {
        self.max_w(crate::style::Length::from(rems(0.25)))
    }
    fn max_w_1p5(self) -> Self {
        self.max_w(crate::style::Length::from(rems(0.375)))
    }
    fn max_w_2(self) -> Self {
        self.max_w(crate::style::Length::from(rems(0.5)))
    }
    fn max_w_2p5(self) -> Self {
        self.max_w(crate::style::Length::from(rems(0.625)))
    }
    fn max_w_3(self) -> Self {
        self.max_w(crate::style::Length::from(rems(0.75)))
    }
    fn max_w_3p5(self) -> Self {
        self.max_w(crate::style::Length::from(rems(0.875)))
    }
    fn max_w_4(self) -> Self {
        self.max_w(crate::style::Length::from(rems(1.)))
    }
    fn max_w_5(self) -> Self {
        self.max_w(crate::style::Length::from(rems(1.25)))
    }
    fn max_w_6(self) -> Self {
        self.max_w(crate::style::Length::from(rems(1.5)))
    }
    fn max_w_7(self) -> Self {
        self.max_w(crate::style::Length::from(rems(1.75)))
    }
    fn max_w_8(self) -> Self {
        self.max_w(crate::style::Length::from(rems(2.)))
    }
    fn max_w_9(self) -> Self {
        self.max_w(crate::style::Length::from(rems(2.25)))
    }
    fn max_w_10(self) -> Self {
        self.max_w(crate::style::Length::from(rems(2.5)))
    }
    fn max_w_11(self) -> Self {
        self.max_w(crate::style::Length::from(rems(2.75)))
    }
    fn max_w_12(self) -> Self {
        self.max_w(crate::style::Length::from(rems(3.)))
    }
    fn max_w_16(self) -> Self {
        self.max_w(crate::style::Length::from(rems(4.)))
    }
    fn max_w_20(self) -> Self {
        self.max_w(crate::style::Length::from(rems(5.)))
    }
    fn max_w_24(self) -> Self {
        self.max_w(crate::style::Length::from(rems(6.)))
    }
    fn max_w_32(self) -> Self {
        self.max_w(crate::style::Length::from(rems(8.)))
    }
    fn max_w_40(self) -> Self {
        self.max_w(crate::style::Length::from(rems(10.)))
    }
    fn max_w_48(self) -> Self {
        self.max_w(crate::style::Length::from(rems(12.)))
    }
    fn max_w_56(self) -> Self {
        self.max_w(crate::style::Length::from(rems(14.)))
    }
    fn max_w_64(self) -> Self {
        self.max_w(crate::style::Length::from(rems(16.)))
    }
    fn max_w_72(self) -> Self {
        self.max_w(crate::style::Length::from(rems(18.)))
    }
    fn max_w_80(self) -> Self {
        self.max_w(crate::style::Length::from(rems(20.)))
    }
    fn max_w_96(self) -> Self {
        self.max_w(crate::style::Length::from(rems(24.)))
    }
    fn max_w_112(self) -> Self {
        self.max_w(crate::style::Length::from(rems(28.)))
    }
    fn max_w_128(self) -> Self {
        self.max_w(crate::style::Length::from(rems(32.)))
    }
    fn max_w_px(self) -> Self {
        self.max_w(crate::style::Length::from(px(1.)))
    }
    fn max_w_full(self) -> Self {
        self.max_w(crate::style::Length::from(relative(1.)))
    }
    fn max_w_auto(self) -> Self {
        self.max_w(crate::style::Length::Auto)
    }
    fn max_w_1_2(self) -> Self {
        self.max_w(crate::style::Length::from(relative(0.5)))
    }
    fn max_w_1_3(self) -> Self {
        self.max_w(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn max_w_2_3(self) -> Self {
        self.max_w(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn max_w_1_4(self) -> Self {
        self.max_w(crate::style::Length::from(relative(0.25)))
    }
    fn max_w_2_4(self) -> Self {
        self.max_w(crate::style::Length::from(relative(0.5)))
    }
    fn max_w_3_4(self) -> Self {
        self.max_w(crate::style::Length::from(relative(0.75)))
    }
    fn max_w_1_5(self) -> Self {
        self.max_w(crate::style::Length::from(relative(0.2)))
    }
    fn max_w_2_5(self) -> Self {
        self.max_w(crate::style::Length::from(relative(0.4)))
    }
    fn max_w_3_5(self) -> Self {
        self.max_w(crate::style::Length::from(relative(0.6)))
    }
    fn max_w_4_5(self) -> Self {
        self.max_w(crate::style::Length::from(relative(0.8)))
    }
    fn max_w_1_6(self) -> Self {
        self.max_w(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn max_w_5_6(self) -> Self {
        self.max_w(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn max_w_1_12(self) -> Self {
        self.max_w(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn max_h_0(self) -> Self {
        self.max_h(crate::style::Length::from(px(0.)))
    }
    fn max_h_0p5(self) -> Self {
        self.max_h(crate::style::Length::from(rems(0.125)))
    }
    fn max_h_1(self) -> Self {
        self.max_h(crate::style::Length::from(rems(0.25)))
    }
    fn max_h_1p5(self) -> Self {
        self.max_h(crate::style::Length::from(rems(0.375)))
    }
    fn max_h_2(self) -> Self {
        self.max_h(crate::style::Length::from(rems(0.5)))
    }
    fn max_h_2p5(self) -> Self {
        self.max_h(crate::style::Length::from(rems(0.625)))
    }
    fn max_h_3(self) -> Self {
        self.max_h(crate::style::Length::from(rems(0.75)))
    }
    fn max_h_3p5(self) -> Self {
        self.max_h(crate::style::Length::from(rems(0.875)))
    }
    fn max_h_4(self) -> Self {
        self.max_h(crate::style::Length::from(rems(1.)))
    }
    fn max_h_5(self) -> Self {
        self.max_h(crate::style::Length::from(rems(1.25)))
    }
    fn max_h_6(self) -> Self {
        self.max_h(crate::style::Length::from(rems(1.5)))
    }
    fn max_h_7(self) -> Self {
        self.max_h(crate::style::Length::from(rems(1.75)))
    }
    fn max_h_8(self) -> Self {
        self.max_h(crate::style::Length::from(rems(2.)))
    }
    fn max_h_9(self) -> Self {
        self.max_h(crate::style::Length::from(rems(2.25)))
    }
    fn max_h_10(self) -> Self {
        self.max_h(crate::style::Length::from(rems(2.5)))
    }
    fn max_h_11(self) -> Self {
        self.max_h(crate::style::Length::from(rems(2.75)))
    }
    fn max_h_12(self) -> Self {
        self.max_h(crate::style::Length::from(rems(3.)))
    }
    fn max_h_16(self) -> Self {
        self.max_h(crate::style::Length::from(rems(4.)))
    }
    fn max_h_20(self) -> Self {
        self.max_h(crate::style::Length::from(rems(5.)))
    }
    fn max_h_24(self) -> Self {
        self.max_h(crate::style::Length::from(rems(6.)))
    }
    fn max_h_32(self) -> Self {
        self.max_h(crate::style::Length::from(rems(8.)))
    }
    fn max_h_40(self) -> Self {
        self.max_h(crate::style::Length::from(rems(10.)))
    }
    fn max_h_48(self) -> Self {
        self.max_h(crate::style::Length::from(rems(12.)))
    }
    fn max_h_56(self) -> Self {
        self.max_h(crate::style::Length::from(rems(14.)))
    }
    fn max_h_64(self) -> Self {
        self.max_h(crate::style::Length::from(rems(16.)))
    }
    fn max_h_72(self) -> Self {
        self.max_h(crate::style::Length::from(rems(18.)))
    }
    fn max_h_80(self) -> Self {
        self.max_h(crate::style::Length::from(rems(20.)))
    }
    fn max_h_96(self) -> Self {
        self.max_h(crate::style::Length::from(rems(24.)))
    }
    fn max_h_112(self) -> Self {
        self.max_h(crate::style::Length::from(rems(28.)))
    }
    fn max_h_128(self) -> Self {
        self.max_h(crate::style::Length::from(rems(32.)))
    }
    fn max_h_px(self) -> Self {
        self.max_h(crate::style::Length::from(px(1.)))
    }
    fn max_h_full(self) -> Self {
        self.max_h(crate::style::Length::from(relative(1.)))
    }
    fn max_h_auto(self) -> Self {
        self.max_h(crate::style::Length::Auto)
    }
    fn max_h_1_2(self) -> Self {
        self.max_h(crate::style::Length::from(relative(0.5)))
    }
    fn max_h_1_3(self) -> Self {
        self.max_h(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn max_h_2_3(self) -> Self {
        self.max_h(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn max_h_1_4(self) -> Self {
        self.max_h(crate::style::Length::from(relative(0.25)))
    }
    fn max_h_2_4(self) -> Self {
        self.max_h(crate::style::Length::from(relative(0.5)))
    }
    fn max_h_3_4(self) -> Self {
        self.max_h(crate::style::Length::from(relative(0.75)))
    }
    fn max_h_1_5(self) -> Self {
        self.max_h(crate::style::Length::from(relative(0.2)))
    }
    fn max_h_2_5(self) -> Self {
        self.max_h(crate::style::Length::from(relative(0.4)))
    }
    fn max_h_3_5(self) -> Self {
        self.max_h(crate::style::Length::from(relative(0.6)))
    }
    fn max_h_4_5(self) -> Self {
        self.max_h(crate::style::Length::from(relative(0.8)))
    }
    fn max_h_1_6(self) -> Self {
        self.max_h(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn max_h_5_6(self) -> Self {
        self.max_h(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn max_h_1_12(self) -> Self {
        self.max_h(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn m_0(self) -> Self {
        self.m(crate::style::Length::from(px(0.)))
    }
    fn m_0p5(self) -> Self {
        self.m(crate::style::Length::from(rems(0.125)))
    }
    fn m_1(self) -> Self {
        self.m(crate::style::Length::from(rems(0.25)))
    }
    fn m_1p5(self) -> Self {
        self.m(crate::style::Length::from(rems(0.375)))
    }
    fn m_2(self) -> Self {
        self.m(crate::style::Length::from(rems(0.5)))
    }
    fn m_2p5(self) -> Self {
        self.m(crate::style::Length::from(rems(0.625)))
    }
    fn m_3(self) -> Self {
        self.m(crate::style::Length::from(rems(0.75)))
    }
    fn m_3p5(self) -> Self {
        self.m(crate::style::Length::from(rems(0.875)))
    }
    fn m_4(self) -> Self {
        self.m(crate::style::Length::from(rems(1.)))
    }
    fn m_5(self) -> Self {
        self.m(crate::style::Length::from(rems(1.25)))
    }
    fn m_6(self) -> Self {
        self.m(crate::style::Length::from(rems(1.5)))
    }
    fn m_7(self) -> Self {
        self.m(crate::style::Length::from(rems(1.75)))
    }
    fn m_8(self) -> Self {
        self.m(crate::style::Length::from(rems(2.)))
    }
    fn m_9(self) -> Self {
        self.m(crate::style::Length::from(rems(2.25)))
    }
    fn m_10(self) -> Self {
        self.m(crate::style::Length::from(rems(2.5)))
    }
    fn m_11(self) -> Self {
        self.m(crate::style::Length::from(rems(2.75)))
    }
    fn m_12(self) -> Self {
        self.m(crate::style::Length::from(rems(3.)))
    }
    fn m_16(self) -> Self {
        self.m(crate::style::Length::from(rems(4.)))
    }
    fn m_20(self) -> Self {
        self.m(crate::style::Length::from(rems(5.)))
    }
    fn m_24(self) -> Self {
        self.m(crate::style::Length::from(rems(6.)))
    }
    fn m_32(self) -> Self {
        self.m(crate::style::Length::from(rems(8.)))
    }
    fn m_40(self) -> Self {
        self.m(crate::style::Length::from(rems(10.)))
    }
    fn m_48(self) -> Self {
        self.m(crate::style::Length::from(rems(12.)))
    }
    fn m_56(self) -> Self {
        self.m(crate::style::Length::from(rems(14.)))
    }
    fn m_64(self) -> Self {
        self.m(crate::style::Length::from(rems(16.)))
    }
    fn m_72(self) -> Self {
        self.m(crate::style::Length::from(rems(18.)))
    }
    fn m_80(self) -> Self {
        self.m(crate::style::Length::from(rems(20.)))
    }
    fn m_96(self) -> Self {
        self.m(crate::style::Length::from(rems(24.)))
    }
    fn m_112(self) -> Self {
        self.m(crate::style::Length::from(rems(28.)))
    }
    fn m_128(self) -> Self {
        self.m(crate::style::Length::from(rems(32.)))
    }
    fn m_px(self) -> Self {
        self.m(crate::style::Length::from(px(1.)))
    }
    fn m_full(self) -> Self {
        self.m(crate::style::Length::from(relative(1.)))
    }
    fn m_auto(self) -> Self {
        self.m(crate::style::Length::Auto)
    }
    fn m_1_2(self) -> Self {
        self.m(crate::style::Length::from(relative(0.5)))
    }
    fn m_1_3(self) -> Self {
        self.m(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn m_2_3(self) -> Self {
        self.m(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn m_1_4(self) -> Self {
        self.m(crate::style::Length::from(relative(0.25)))
    }
    fn m_2_4(self) -> Self {
        self.m(crate::style::Length::from(relative(0.5)))
    }
    fn m_3_4(self) -> Self {
        self.m(crate::style::Length::from(relative(0.75)))
    }
    fn m_1_5(self) -> Self {
        self.m(crate::style::Length::from(relative(0.2)))
    }
    fn m_2_5(self) -> Self {
        self.m(crate::style::Length::from(relative(0.4)))
    }
    fn m_3_5(self) -> Self {
        self.m(crate::style::Length::from(relative(0.6)))
    }
    fn m_4_5(self) -> Self {
        self.m(crate::style::Length::from(relative(0.8)))
    }
    fn m_1_6(self) -> Self {
        self.m(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn m_5_6(self) -> Self {
        self.m(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn m_1_12(self) -> Self {
        self.m(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn m_neg_0p5(self) -> Self {
        self.m(crate::style::Length::from(-(rems(0.125))))
    }
    fn m_neg_1(self) -> Self {
        self.m(crate::style::Length::from(-(rems(0.25))))
    }
    fn m_neg_1p5(self) -> Self {
        self.m(crate::style::Length::from(-(rems(0.375))))
    }
    fn m_neg_2(self) -> Self {
        self.m(crate::style::Length::from(-(rems(0.5))))
    }
    fn m_neg_2p5(self) -> Self {
        self.m(crate::style::Length::from(-(rems(0.625))))
    }
    fn m_neg_3(self) -> Self {
        self.m(crate::style::Length::from(-(rems(0.75))))
    }
    fn m_neg_3p5(self) -> Self {
        self.m(crate::style::Length::from(-(rems(0.875))))
    }
    fn m_neg_4(self) -> Self {
        self.m(crate::style::Length::from(-(rems(1.))))
    }
    fn m_neg_5(self) -> Self {
        self.m(crate::style::Length::from(-(rems(1.25))))
    }
    fn m_neg_6(self) -> Self {
        self.m(crate::style::Length::from(-(rems(1.5))))
    }
    fn m_neg_7(self) -> Self {
        self.m(crate::style::Length::from(-(rems(1.75))))
    }
    fn m_neg_8(self) -> Self {
        self.m(crate::style::Length::from(-(rems(2.))))
    }
    fn m_neg_9(self) -> Self {
        self.m(crate::style::Length::from(-(rems(2.25))))
    }
    fn m_neg_10(self) -> Self {
        self.m(crate::style::Length::from(-(rems(2.5))))
    }
    fn m_neg_11(self) -> Self {
        self.m(crate::style::Length::from(-(rems(2.75))))
    }
    fn m_neg_12(self) -> Self {
        self.m(crate::style::Length::from(-(rems(3.))))
    }
    fn m_neg_16(self) -> Self {
        self.m(crate::style::Length::from(-(rems(4.))))
    }
    fn m_neg_20(self) -> Self {
        self.m(crate::style::Length::from(-(rems(5.))))
    }
    fn m_neg_24(self) -> Self {
        self.m(crate::style::Length::from(-(rems(6.))))
    }
    fn m_neg_32(self) -> Self {
        self.m(crate::style::Length::from(-(rems(8.))))
    }
    fn m_neg_40(self) -> Self {
        self.m(crate::style::Length::from(-(rems(10.))))
    }
    fn m_neg_48(self) -> Self {
        self.m(crate::style::Length::from(-(rems(12.))))
    }
    fn m_neg_56(self) -> Self {
        self.m(crate::style::Length::from(-(rems(14.))))
    }
    fn m_neg_64(self) -> Self {
        self.m(crate::style::Length::from(-(rems(16.))))
    }
    fn m_neg_72(self) -> Self {
        self.m(crate::style::Length::from(-(rems(18.))))
    }
    fn m_neg_80(self) -> Self {
        self.m(crate::style::Length::from(-(rems(20.))))
    }
    fn m_neg_96(self) -> Self {
        self.m(crate::style::Length::from(-(rems(24.))))
    }
    fn m_neg_112(self) -> Self {
        self.m(crate::style::Length::from(-(rems(28.))))
    }
    fn m_neg_128(self) -> Self {
        self.m(crate::style::Length::from(-(rems(32.))))
    }
    fn m_neg_px(self) -> Self {
        self.m(crate::style::Length::from(-(px(1.))))
    }
    fn mt_0(self) -> Self {
        self.mt(crate::style::Length::from(px(0.)))
    }
    fn mt_0p5(self) -> Self {
        self.mt(crate::style::Length::from(rems(0.125)))
    }
    fn mt_1(self) -> Self {
        self.mt(crate::style::Length::from(rems(0.25)))
    }
    fn mt_1p5(self) -> Self {
        self.mt(crate::style::Length::from(rems(0.375)))
    }
    fn mt_2(self) -> Self {
        self.mt(crate::style::Length::from(rems(0.5)))
    }
    fn mt_2p5(self) -> Self {
        self.mt(crate::style::Length::from(rems(0.625)))
    }
    fn mt_3(self) -> Self {
        self.mt(crate::style::Length::from(rems(0.75)))
    }
    fn mt_3p5(self) -> Self {
        self.mt(crate::style::Length::from(rems(0.875)))
    }
    fn mt_4(self) -> Self {
        self.mt(crate::style::Length::from(rems(1.)))
    }
    fn mt_5(self) -> Self {
        self.mt(crate::style::Length::from(rems(1.25)))
    }
    fn mt_6(self) -> Self {
        self.mt(crate::style::Length::from(rems(1.5)))
    }
    fn mt_7(self) -> Self {
        self.mt(crate::style::Length::from(rems(1.75)))
    }
    fn mt_8(self) -> Self {
        self.mt(crate::style::Length::from(rems(2.)))
    }
    fn mt_9(self) -> Self {
        self.mt(crate::style::Length::from(rems(2.25)))
    }
    fn mt_10(self) -> Self {
        self.mt(crate::style::Length::from(rems(2.5)))
    }
    fn mt_11(self) -> Self {
        self.mt(crate::style::Length::from(rems(2.75)))
    }
    fn mt_12(self) -> Self {
        self.mt(crate::style::Length::from(rems(3.)))
    }
    fn mt_16(self) -> Self {
        self.mt(crate::style::Length::from(rems(4.)))
    }
    fn mt_20(self) -> Self {
        self.mt(crate::style::Length::from(rems(5.)))
    }
    fn mt_24(self) -> Self {
        self.mt(crate::style::Length::from(rems(6.)))
    }
    fn mt_32(self) -> Self {
        self.mt(crate::style::Length::from(rems(8.)))
    }
    fn mt_40(self) -> Self {
        self.mt(crate::style::Length::from(rems(10.)))
    }
    fn mt_48(self) -> Self {
        self.mt(crate::style::Length::from(rems(12.)))
    }
    fn mt_56(self) -> Self {
        self.mt(crate::style::Length::from(rems(14.)))
    }
    fn mt_64(self) -> Self {
        self.mt(crate::style::Length::from(rems(16.)))
    }
    fn mt_72(self) -> Self {
        self.mt(crate::style::Length::from(rems(18.)))
    }
    fn mt_80(self) -> Self {
        self.mt(crate::style::Length::from(rems(20.)))
    }
    fn mt_96(self) -> Self {
        self.mt(crate::style::Length::from(rems(24.)))
    }
    fn mt_112(self) -> Self {
        self.mt(crate::style::Length::from(rems(28.)))
    }
    fn mt_128(self) -> Self {
        self.mt(crate::style::Length::from(rems(32.)))
    }
    fn mt_px(self) -> Self {
        self.mt(crate::style::Length::from(px(1.)))
    }
    fn mt_full(self) -> Self {
        self.mt(crate::style::Length::from(relative(1.)))
    }
    fn mt_auto(self) -> Self {
        self.mt(crate::style::Length::Auto)
    }
    fn mt_1_2(self) -> Self {
        self.mt(crate::style::Length::from(relative(0.5)))
    }
    fn mt_1_3(self) -> Self {
        self.mt(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn mt_2_3(self) -> Self {
        self.mt(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn mt_1_4(self) -> Self {
        self.mt(crate::style::Length::from(relative(0.25)))
    }
    fn mt_2_4(self) -> Self {
        self.mt(crate::style::Length::from(relative(0.5)))
    }
    fn mt_3_4(self) -> Self {
        self.mt(crate::style::Length::from(relative(0.75)))
    }
    fn mt_1_5(self) -> Self {
        self.mt(crate::style::Length::from(relative(0.2)))
    }
    fn mt_2_5(self) -> Self {
        self.mt(crate::style::Length::from(relative(0.4)))
    }
    fn mt_3_5(self) -> Self {
        self.mt(crate::style::Length::from(relative(0.6)))
    }
    fn mt_4_5(self) -> Self {
        self.mt(crate::style::Length::from(relative(0.8)))
    }
    fn mt_1_6(self) -> Self {
        self.mt(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn mt_5_6(self) -> Self {
        self.mt(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn mt_1_12(self) -> Self {
        self.mt(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn mt_neg_0p5(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(0.125))))
    }
    fn mt_neg_1(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(0.25))))
    }
    fn mt_neg_1p5(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(0.375))))
    }
    fn mt_neg_2(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(0.5))))
    }
    fn mt_neg_2p5(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(0.625))))
    }
    fn mt_neg_3(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(0.75))))
    }
    fn mt_neg_3p5(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(0.875))))
    }
    fn mt_neg_4(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(1.))))
    }
    fn mt_neg_5(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(1.25))))
    }
    fn mt_neg_6(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(1.5))))
    }
    fn mt_neg_7(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(1.75))))
    }
    fn mt_neg_8(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(2.))))
    }
    fn mt_neg_9(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(2.25))))
    }
    fn mt_neg_10(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(2.5))))
    }
    fn mt_neg_11(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(2.75))))
    }
    fn mt_neg_12(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(3.))))
    }
    fn mt_neg_16(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(4.))))
    }
    fn mt_neg_20(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(5.))))
    }
    fn mt_neg_24(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(6.))))
    }
    fn mt_neg_32(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(8.))))
    }
    fn mt_neg_40(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(10.))))
    }
    fn mt_neg_48(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(12.))))
    }
    fn mt_neg_56(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(14.))))
    }
    fn mt_neg_64(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(16.))))
    }
    fn mt_neg_72(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(18.))))
    }
    fn mt_neg_80(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(20.))))
    }
    fn mt_neg_96(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(24.))))
    }
    fn mt_neg_112(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(28.))))
    }
    fn mt_neg_128(self) -> Self {
        self.mt(crate::style::Length::from(-(rems(32.))))
    }
    fn mt_neg_px(self) -> Self {
        self.mt(crate::style::Length::from(-(px(1.))))
    }
    fn mb_0(self) -> Self {
        self.mb(crate::style::Length::from(px(0.)))
    }
    fn mb_0p5(self) -> Self {
        self.mb(crate::style::Length::from(rems(0.125)))
    }
    fn mb_1(self) -> Self {
        self.mb(crate::style::Length::from(rems(0.25)))
    }
    fn mb_1p5(self) -> Self {
        self.mb(crate::style::Length::from(rems(0.375)))
    }
    fn mb_2(self) -> Self {
        self.mb(crate::style::Length::from(rems(0.5)))
    }
    fn mb_2p5(self) -> Self {
        self.mb(crate::style::Length::from(rems(0.625)))
    }
    fn mb_3(self) -> Self {
        self.mb(crate::style::Length::from(rems(0.75)))
    }
    fn mb_3p5(self) -> Self {
        self.mb(crate::style::Length::from(rems(0.875)))
    }
    fn mb_4(self) -> Self {
        self.mb(crate::style::Length::from(rems(1.)))
    }
    fn mb_5(self) -> Self {
        self.mb(crate::style::Length::from(rems(1.25)))
    }
    fn mb_6(self) -> Self {
        self.mb(crate::style::Length::from(rems(1.5)))
    }
    fn mb_7(self) -> Self {
        self.mb(crate::style::Length::from(rems(1.75)))
    }
    fn mb_8(self) -> Self {
        self.mb(crate::style::Length::from(rems(2.)))
    }
    fn mb_9(self) -> Self {
        self.mb(crate::style::Length::from(rems(2.25)))
    }
    fn mb_10(self) -> Self {
        self.mb(crate::style::Length::from(rems(2.5)))
    }
    fn mb_11(self) -> Self {
        self.mb(crate::style::Length::from(rems(2.75)))
    }
    fn mb_12(self) -> Self {
        self.mb(crate::style::Length::from(rems(3.)))
    }
    fn mb_16(self) -> Self {
        self.mb(crate::style::Length::from(rems(4.)))
    }
    fn mb_20(self) -> Self {
        self.mb(crate::style::Length::from(rems(5.)))
    }
    fn mb_24(self) -> Self {
        self.mb(crate::style::Length::from(rems(6.)))
    }
    fn mb_32(self) -> Self {
        self.mb(crate::style::Length::from(rems(8.)))
    }
    fn mb_40(self) -> Self {
        self.mb(crate::style::Length::from(rems(10.)))
    }
    fn mb_48(self) -> Self {
        self.mb(crate::style::Length::from(rems(12.)))
    }
    fn mb_56(self) -> Self {
        self.mb(crate::style::Length::from(rems(14.)))
    }
    fn mb_64(self) -> Self {
        self.mb(crate::style::Length::from(rems(16.)))
    }
    fn mb_72(self) -> Self {
        self.mb(crate::style::Length::from(rems(18.)))
    }
    fn mb_80(self) -> Self {
        self.mb(crate::style::Length::from(rems(20.)))
    }
    fn mb_96(self) -> Self {
        self.mb(crate::style::Length::from(rems(24.)))
    }
    fn mb_112(self) -> Self {
        self.mb(crate::style::Length::from(rems(28.)))
    }
    fn mb_128(self) -> Self {
        self.mb(crate::style::Length::from(rems(32.)))
    }
    fn mb_px(self) -> Self {
        self.mb(crate::style::Length::from(px(1.)))
    }
    fn mb_full(self) -> Self {
        self.mb(crate::style::Length::from(relative(1.)))
    }
    fn mb_auto(self) -> Self {
        self.mb(crate::style::Length::Auto)
    }
    fn mb_1_2(self) -> Self {
        self.mb(crate::style::Length::from(relative(0.5)))
    }
    fn mb_1_3(self) -> Self {
        self.mb(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn mb_2_3(self) -> Self {
        self.mb(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn mb_1_4(self) -> Self {
        self.mb(crate::style::Length::from(relative(0.25)))
    }
    fn mb_2_4(self) -> Self {
        self.mb(crate::style::Length::from(relative(0.5)))
    }
    fn mb_3_4(self) -> Self {
        self.mb(crate::style::Length::from(relative(0.75)))
    }
    fn mb_1_5(self) -> Self {
        self.mb(crate::style::Length::from(relative(0.2)))
    }
    fn mb_2_5(self) -> Self {
        self.mb(crate::style::Length::from(relative(0.4)))
    }
    fn mb_3_5(self) -> Self {
        self.mb(crate::style::Length::from(relative(0.6)))
    }
    fn mb_4_5(self) -> Self {
        self.mb(crate::style::Length::from(relative(0.8)))
    }
    fn mb_1_6(self) -> Self {
        self.mb(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn mb_5_6(self) -> Self {
        self.mb(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn mb_1_12(self) -> Self {
        self.mb(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn mb_neg_0p5(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(0.125))))
    }
    fn mb_neg_1(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(0.25))))
    }
    fn mb_neg_1p5(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(0.375))))
    }
    fn mb_neg_2(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(0.5))))
    }
    fn mb_neg_2p5(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(0.625))))
    }
    fn mb_neg_3(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(0.75))))
    }
    fn mb_neg_3p5(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(0.875))))
    }
    fn mb_neg_4(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(1.))))
    }
    fn mb_neg_5(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(1.25))))
    }
    fn mb_neg_6(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(1.5))))
    }
    fn mb_neg_7(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(1.75))))
    }
    fn mb_neg_8(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(2.))))
    }
    fn mb_neg_9(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(2.25))))
    }
    fn mb_neg_10(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(2.5))))
    }
    fn mb_neg_11(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(2.75))))
    }
    fn mb_neg_12(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(3.))))
    }
    fn mb_neg_16(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(4.))))
    }
    fn mb_neg_20(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(5.))))
    }
    fn mb_neg_24(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(6.))))
    }
    fn mb_neg_32(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(8.))))
    }
    fn mb_neg_40(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(10.))))
    }
    fn mb_neg_48(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(12.))))
    }
    fn mb_neg_56(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(14.))))
    }
    fn mb_neg_64(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(16.))))
    }
    fn mb_neg_72(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(18.))))
    }
    fn mb_neg_80(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(20.))))
    }
    fn mb_neg_96(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(24.))))
    }
    fn mb_neg_112(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(28.))))
    }
    fn mb_neg_128(self) -> Self {
        self.mb(crate::style::Length::from(-(rems(32.))))
    }
    fn mb_neg_px(self) -> Self {
        self.mb(crate::style::Length::from(-(px(1.))))
    }
    fn ml_0(self) -> Self {
        self.ml(crate::style::Length::from(px(0.)))
    }
    fn ml_0p5(self) -> Self {
        self.ml(crate::style::Length::from(rems(0.125)))
    }
    fn ml_1(self) -> Self {
        self.ml(crate::style::Length::from(rems(0.25)))
    }
    fn ml_1p5(self) -> Self {
        self.ml(crate::style::Length::from(rems(0.375)))
    }
    fn ml_2(self) -> Self {
        self.ml(crate::style::Length::from(rems(0.5)))
    }
    fn ml_2p5(self) -> Self {
        self.ml(crate::style::Length::from(rems(0.625)))
    }
    fn ml_3(self) -> Self {
        self.ml(crate::style::Length::from(rems(0.75)))
    }
    fn ml_3p5(self) -> Self {
        self.ml(crate::style::Length::from(rems(0.875)))
    }
    fn ml_4(self) -> Self {
        self.ml(crate::style::Length::from(rems(1.)))
    }
    fn ml_5(self) -> Self {
        self.ml(crate::style::Length::from(rems(1.25)))
    }
    fn ml_6(self) -> Self {
        self.ml(crate::style::Length::from(rems(1.5)))
    }
    fn ml_7(self) -> Self {
        self.ml(crate::style::Length::from(rems(1.75)))
    }
    fn ml_8(self) -> Self {
        self.ml(crate::style::Length::from(rems(2.)))
    }
    fn ml_9(self) -> Self {
        self.ml(crate::style::Length::from(rems(2.25)))
    }
    fn ml_10(self) -> Self {
        self.ml(crate::style::Length::from(rems(2.5)))
    }
    fn ml_11(self) -> Self {
        self.ml(crate::style::Length::from(rems(2.75)))
    }
    fn ml_12(self) -> Self {
        self.ml(crate::style::Length::from(rems(3.)))
    }
    fn ml_16(self) -> Self {
        self.ml(crate::style::Length::from(rems(4.)))
    }
    fn ml_20(self) -> Self {
        self.ml(crate::style::Length::from(rems(5.)))
    }
    fn ml_24(self) -> Self {
        self.ml(crate::style::Length::from(rems(6.)))
    }
    fn ml_32(self) -> Self {
        self.ml(crate::style::Length::from(rems(8.)))
    }
    fn ml_40(self) -> Self {
        self.ml(crate::style::Length::from(rems(10.)))
    }
    fn ml_48(self) -> Self {
        self.ml(crate::style::Length::from(rems(12.)))
    }
    fn ml_56(self) -> Self {
        self.ml(crate::style::Length::from(rems(14.)))
    }
    fn ml_64(self) -> Self {
        self.ml(crate::style::Length::from(rems(16.)))
    }
    fn ml_72(self) -> Self {
        self.ml(crate::style::Length::from(rems(18.)))
    }
    fn ml_80(self) -> Self {
        self.ml(crate::style::Length::from(rems(20.)))
    }
    fn ml_96(self) -> Self {
        self.ml(crate::style::Length::from(rems(24.)))
    }
    fn ml_112(self) -> Self {
        self.ml(crate::style::Length::from(rems(28.)))
    }
    fn ml_128(self) -> Self {
        self.ml(crate::style::Length::from(rems(32.)))
    }
    fn ml_px(self) -> Self {
        self.ml(crate::style::Length::from(px(1.)))
    }
    fn ml_full(self) -> Self {
        self.ml(crate::style::Length::from(relative(1.)))
    }
    fn ml_auto(self) -> Self {
        self.ml(crate::style::Length::Auto)
    }
    fn ml_1_2(self) -> Self {
        self.ml(crate::style::Length::from(relative(0.5)))
    }
    fn ml_1_3(self) -> Self {
        self.ml(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn ml_2_3(self) -> Self {
        self.ml(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn ml_1_4(self) -> Self {
        self.ml(crate::style::Length::from(relative(0.25)))
    }
    fn ml_2_4(self) -> Self {
        self.ml(crate::style::Length::from(relative(0.5)))
    }
    fn ml_3_4(self) -> Self {
        self.ml(crate::style::Length::from(relative(0.75)))
    }
    fn ml_1_5(self) -> Self {
        self.ml(crate::style::Length::from(relative(0.2)))
    }
    fn ml_2_5(self) -> Self {
        self.ml(crate::style::Length::from(relative(0.4)))
    }
    fn ml_3_5(self) -> Self {
        self.ml(crate::style::Length::from(relative(0.6)))
    }
    fn ml_4_5(self) -> Self {
        self.ml(crate::style::Length::from(relative(0.8)))
    }
    fn ml_1_6(self) -> Self {
        self.ml(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn ml_5_6(self) -> Self {
        self.ml(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn ml_1_12(self) -> Self {
        self.ml(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn ml_neg_0p5(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(0.125))))
    }
    fn ml_neg_1(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(0.25))))
    }
    fn ml_neg_1p5(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(0.375))))
    }
    fn ml_neg_2(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(0.5))))
    }
    fn ml_neg_2p5(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(0.625))))
    }
    fn ml_neg_3(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(0.75))))
    }
    fn ml_neg_3p5(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(0.875))))
    }
    fn ml_neg_4(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(1.))))
    }
    fn ml_neg_5(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(1.25))))
    }
    fn ml_neg_6(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(1.5))))
    }
    fn ml_neg_7(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(1.75))))
    }
    fn ml_neg_8(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(2.))))
    }
    fn ml_neg_9(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(2.25))))
    }
    fn ml_neg_10(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(2.5))))
    }
    fn ml_neg_11(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(2.75))))
    }
    fn ml_neg_12(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(3.))))
    }
    fn ml_neg_16(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(4.))))
    }
    fn ml_neg_20(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(5.))))
    }
    fn ml_neg_24(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(6.))))
    }
    fn ml_neg_32(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(8.))))
    }
    fn ml_neg_40(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(10.))))
    }
    fn ml_neg_48(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(12.))))
    }
    fn ml_neg_56(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(14.))))
    }
    fn ml_neg_64(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(16.))))
    }
    fn ml_neg_72(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(18.))))
    }
    fn ml_neg_80(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(20.))))
    }
    fn ml_neg_96(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(24.))))
    }
    fn ml_neg_112(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(28.))))
    }
    fn ml_neg_128(self) -> Self {
        self.ml(crate::style::Length::from(-(rems(32.))))
    }
    fn ml_neg_px(self) -> Self {
        self.ml(crate::style::Length::from(-(px(1.))))
    }
    fn mr_0(self) -> Self {
        self.mr(crate::style::Length::from(px(0.)))
    }
    fn mr_0p5(self) -> Self {
        self.mr(crate::style::Length::from(rems(0.125)))
    }
    fn mr_1(self) -> Self {
        self.mr(crate::style::Length::from(rems(0.25)))
    }
    fn mr_1p5(self) -> Self {
        self.mr(crate::style::Length::from(rems(0.375)))
    }
    fn mr_2(self) -> Self {
        self.mr(crate::style::Length::from(rems(0.5)))
    }
    fn mr_2p5(self) -> Self {
        self.mr(crate::style::Length::from(rems(0.625)))
    }
    fn mr_3(self) -> Self {
        self.mr(crate::style::Length::from(rems(0.75)))
    }
    fn mr_3p5(self) -> Self {
        self.mr(crate::style::Length::from(rems(0.875)))
    }
    fn mr_4(self) -> Self {
        self.mr(crate::style::Length::from(rems(1.)))
    }
    fn mr_5(self) -> Self {
        self.mr(crate::style::Length::from(rems(1.25)))
    }
    fn mr_6(self) -> Self {
        self.mr(crate::style::Length::from(rems(1.5)))
    }
    fn mr_7(self) -> Self {
        self.mr(crate::style::Length::from(rems(1.75)))
    }
    fn mr_8(self) -> Self {
        self.mr(crate::style::Length::from(rems(2.)))
    }
    fn mr_9(self) -> Self {
        self.mr(crate::style::Length::from(rems(2.25)))
    }
    fn mr_10(self) -> Self {
        self.mr(crate::style::Length::from(rems(2.5)))
    }
    fn mr_11(self) -> Self {
        self.mr(crate::style::Length::from(rems(2.75)))
    }
    fn mr_12(self) -> Self {
        self.mr(crate::style::Length::from(rems(3.)))
    }
    fn mr_16(self) -> Self {
        self.mr(crate::style::Length::from(rems(4.)))
    }
    fn mr_20(self) -> Self {
        self.mr(crate::style::Length::from(rems(5.)))
    }
    fn mr_24(self) -> Self {
        self.mr(crate::style::Length::from(rems(6.)))
    }
    fn mr_32(self) -> Self {
        self.mr(crate::style::Length::from(rems(8.)))
    }
    fn mr_40(self) -> Self {
        self.mr(crate::style::Length::from(rems(10.)))
    }
    fn mr_48(self) -> Self {
        self.mr(crate::style::Length::from(rems(12.)))
    }
    fn mr_56(self) -> Self {
        self.mr(crate::style::Length::from(rems(14.)))
    }
    fn mr_64(self) -> Self {
        self.mr(crate::style::Length::from(rems(16.)))
    }
    fn mr_72(self) -> Self {
        self.mr(crate::style::Length::from(rems(18.)))
    }
    fn mr_80(self) -> Self {
        self.mr(crate::style::Length::from(rems(20.)))
    }
    fn mr_96(self) -> Self {
        self.mr(crate::style::Length::from(rems(24.)))
    }
    fn mr_112(self) -> Self {
        self.mr(crate::style::Length::from(rems(28.)))
    }
    fn mr_128(self) -> Self {
        self.mr(crate::style::Length::from(rems(32.)))
    }
    fn mr_px(self) -> Self {
        self.mr(crate::style::Length::from(px(1.)))
    }
    fn mr_full(self) -> Self {
        self.mr(crate::style::Length::from(relative(1.)))
    }
    fn mr_auto(self) -> Self {
        self.mr(crate::style::Length::Auto)
    }
    fn mr_1_2(self) -> Self {
        self.mr(crate::style::Length::from(relative(0.5)))
    }
    fn mr_1_3(self) -> Self {
        self.mr(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn mr_2_3(self) -> Self {
        self.mr(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn mr_1_4(self) -> Self {
        self.mr(crate::style::Length::from(relative(0.25)))
    }
    fn mr_2_4(self) -> Self {
        self.mr(crate::style::Length::from(relative(0.5)))
    }
    fn mr_3_4(self) -> Self {
        self.mr(crate::style::Length::from(relative(0.75)))
    }
    fn mr_1_5(self) -> Self {
        self.mr(crate::style::Length::from(relative(0.2)))
    }
    fn mr_2_5(self) -> Self {
        self.mr(crate::style::Length::from(relative(0.4)))
    }
    fn mr_3_5(self) -> Self {
        self.mr(crate::style::Length::from(relative(0.6)))
    }
    fn mr_4_5(self) -> Self {
        self.mr(crate::style::Length::from(relative(0.8)))
    }
    fn mr_1_6(self) -> Self {
        self.mr(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn mr_5_6(self) -> Self {
        self.mr(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn mr_1_12(self) -> Self {
        self.mr(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn mr_neg_0p5(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(0.125))))
    }
    fn mr_neg_1(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(0.25))))
    }
    fn mr_neg_1p5(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(0.375))))
    }
    fn mr_neg_2(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(0.5))))
    }
    fn mr_neg_2p5(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(0.625))))
    }
    fn mr_neg_3(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(0.75))))
    }
    fn mr_neg_3p5(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(0.875))))
    }
    fn mr_neg_4(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(1.))))
    }
    fn mr_neg_5(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(1.25))))
    }
    fn mr_neg_6(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(1.5))))
    }
    fn mr_neg_7(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(1.75))))
    }
    fn mr_neg_8(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(2.))))
    }
    fn mr_neg_9(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(2.25))))
    }
    fn mr_neg_10(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(2.5))))
    }
    fn mr_neg_11(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(2.75))))
    }
    fn mr_neg_12(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(3.))))
    }
    fn mr_neg_16(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(4.))))
    }
    fn mr_neg_20(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(5.))))
    }
    fn mr_neg_24(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(6.))))
    }
    fn mr_neg_32(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(8.))))
    }
    fn mr_neg_40(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(10.))))
    }
    fn mr_neg_48(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(12.))))
    }
    fn mr_neg_56(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(14.))))
    }
    fn mr_neg_64(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(16.))))
    }
    fn mr_neg_72(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(18.))))
    }
    fn mr_neg_80(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(20.))))
    }
    fn mr_neg_96(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(24.))))
    }
    fn mr_neg_112(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(28.))))
    }
    fn mr_neg_128(self) -> Self {
        self.mr(crate::style::Length::from(-(rems(32.))))
    }
    fn mr_neg_px(self) -> Self {
        self.mr(crate::style::Length::from(-(px(1.))))
    }
    fn mx_0(self) -> Self {
        self.mx(crate::style::Length::from(px(0.)))
    }
    fn mx_0p5(self) -> Self {
        self.mx(crate::style::Length::from(rems(0.125)))
    }
    fn mx_1(self) -> Self {
        self.mx(crate::style::Length::from(rems(0.25)))
    }
    fn mx_1p5(self) -> Self {
        self.mx(crate::style::Length::from(rems(0.375)))
    }
    fn mx_2(self) -> Self {
        self.mx(crate::style::Length::from(rems(0.5)))
    }
    fn mx_2p5(self) -> Self {
        self.mx(crate::style::Length::from(rems(0.625)))
    }
    fn mx_3(self) -> Self {
        self.mx(crate::style::Length::from(rems(0.75)))
    }
    fn mx_3p5(self) -> Self {
        self.mx(crate::style::Length::from(rems(0.875)))
    }
    fn mx_4(self) -> Self {
        self.mx(crate::style::Length::from(rems(1.)))
    }
    fn mx_5(self) -> Self {
        self.mx(crate::style::Length::from(rems(1.25)))
    }
    fn mx_6(self) -> Self {
        self.mx(crate::style::Length::from(rems(1.5)))
    }
    fn mx_7(self) -> Self {
        self.mx(crate::style::Length::from(rems(1.75)))
    }
    fn mx_8(self) -> Self {
        self.mx(crate::style::Length::from(rems(2.)))
    }
    fn mx_9(self) -> Self {
        self.mx(crate::style::Length::from(rems(2.25)))
    }
    fn mx_10(self) -> Self {
        self.mx(crate::style::Length::from(rems(2.5)))
    }
    fn mx_11(self) -> Self {
        self.mx(crate::style::Length::from(rems(2.75)))
    }
    fn mx_12(self) -> Self {
        self.mx(crate::style::Length::from(rems(3.)))
    }
    fn mx_16(self) -> Self {
        self.mx(crate::style::Length::from(rems(4.)))
    }
    fn mx_20(self) -> Self {
        self.mx(crate::style::Length::from(rems(5.)))
    }
    fn mx_24(self) -> Self {
        self.mx(crate::style::Length::from(rems(6.)))
    }
    fn mx_32(self) -> Self {
        self.mx(crate::style::Length::from(rems(8.)))
    }
    fn mx_40(self) -> Self {
        self.mx(crate::style::Length::from(rems(10.)))
    }
    fn mx_48(self) -> Self {
        self.mx(crate::style::Length::from(rems(12.)))
    }
    fn mx_56(self) -> Self {
        self.mx(crate::style::Length::from(rems(14.)))
    }
    fn mx_64(self) -> Self {
        self.mx(crate::style::Length::from(rems(16.)))
    }
    fn mx_72(self) -> Self {
        self.mx(crate::style::Length::from(rems(18.)))
    }
    fn mx_80(self) -> Self {
        self.mx(crate::style::Length::from(rems(20.)))
    }
    fn mx_96(self) -> Self {
        self.mx(crate::style::Length::from(rems(24.)))
    }
    fn mx_112(self) -> Self {
        self.mx(crate::style::Length::from(rems(28.)))
    }
    fn mx_128(self) -> Self {
        self.mx(crate::style::Length::from(rems(32.)))
    }
    fn mx_px(self) -> Self {
        self.mx(crate::style::Length::from(px(1.)))
    }
    fn mx_full(self) -> Self {
        self.mx(crate::style::Length::from(relative(1.)))
    }
    fn mx_auto(self) -> Self {
        self.mx(crate::style::Length::Auto)
    }
    fn mx_1_2(self) -> Self {
        self.mx(crate::style::Length::from(relative(0.5)))
    }
    fn mx_1_3(self) -> Self {
        self.mx(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn mx_2_3(self) -> Self {
        self.mx(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn mx_1_4(self) -> Self {
        self.mx(crate::style::Length::from(relative(0.25)))
    }
    fn mx_2_4(self) -> Self {
        self.mx(crate::style::Length::from(relative(0.5)))
    }
    fn mx_3_4(self) -> Self {
        self.mx(crate::style::Length::from(relative(0.75)))
    }
    fn mx_1_5(self) -> Self {
        self.mx(crate::style::Length::from(relative(0.2)))
    }
    fn mx_2_5(self) -> Self {
        self.mx(crate::style::Length::from(relative(0.4)))
    }
    fn mx_3_5(self) -> Self {
        self.mx(crate::style::Length::from(relative(0.6)))
    }
    fn mx_4_5(self) -> Self {
        self.mx(crate::style::Length::from(relative(0.8)))
    }
    fn mx_1_6(self) -> Self {
        self.mx(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn mx_5_6(self) -> Self {
        self.mx(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn mx_1_12(self) -> Self {
        self.mx(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn mx_neg_0p5(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(0.125))))
    }
    fn mx_neg_1(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(0.25))))
    }
    fn mx_neg_1p5(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(0.375))))
    }
    fn mx_neg_2(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(0.5))))
    }
    fn mx_neg_2p5(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(0.625))))
    }
    fn mx_neg_3(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(0.75))))
    }
    fn mx_neg_3p5(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(0.875))))
    }
    fn mx_neg_4(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(1.))))
    }
    fn mx_neg_5(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(1.25))))
    }
    fn mx_neg_6(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(1.5))))
    }
    fn mx_neg_7(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(1.75))))
    }
    fn mx_neg_8(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(2.))))
    }
    fn mx_neg_9(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(2.25))))
    }
    fn mx_neg_10(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(2.5))))
    }
    fn mx_neg_11(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(2.75))))
    }
    fn mx_neg_12(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(3.))))
    }
    fn mx_neg_16(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(4.))))
    }
    fn mx_neg_20(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(5.))))
    }
    fn mx_neg_24(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(6.))))
    }
    fn mx_neg_32(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(8.))))
    }
    fn mx_neg_40(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(10.))))
    }
    fn mx_neg_48(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(12.))))
    }
    fn mx_neg_56(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(14.))))
    }
    fn mx_neg_64(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(16.))))
    }
    fn mx_neg_72(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(18.))))
    }
    fn mx_neg_80(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(20.))))
    }
    fn mx_neg_96(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(24.))))
    }
    fn mx_neg_112(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(28.))))
    }
    fn mx_neg_128(self) -> Self {
        self.mx(crate::style::Length::from(-(rems(32.))))
    }
    fn mx_neg_px(self) -> Self {
        self.mx(crate::style::Length::from(-(px(1.))))
    }
    fn my_0(self) -> Self {
        self.my(crate::style::Length::from(px(0.)))
    }
    fn my_0p5(self) -> Self {
        self.my(crate::style::Length::from(rems(0.125)))
    }
    fn my_1(self) -> Self {
        self.my(crate::style::Length::from(rems(0.25)))
    }
    fn my_1p5(self) -> Self {
        self.my(crate::style::Length::from(rems(0.375)))
    }
    fn my_2(self) -> Self {
        self.my(crate::style::Length::from(rems(0.5)))
    }
    fn my_2p5(self) -> Self {
        self.my(crate::style::Length::from(rems(0.625)))
    }
    fn my_3(self) -> Self {
        self.my(crate::style::Length::from(rems(0.75)))
    }
    fn my_3p5(self) -> Self {
        self.my(crate::style::Length::from(rems(0.875)))
    }
    fn my_4(self) -> Self {
        self.my(crate::style::Length::from(rems(1.)))
    }
    fn my_5(self) -> Self {
        self.my(crate::style::Length::from(rems(1.25)))
    }
    fn my_6(self) -> Self {
        self.my(crate::style::Length::from(rems(1.5)))
    }
    fn my_7(self) -> Self {
        self.my(crate::style::Length::from(rems(1.75)))
    }
    fn my_8(self) -> Self {
        self.my(crate::style::Length::from(rems(2.)))
    }
    fn my_9(self) -> Self {
        self.my(crate::style::Length::from(rems(2.25)))
    }
    fn my_10(self) -> Self {
        self.my(crate::style::Length::from(rems(2.5)))
    }
    fn my_11(self) -> Self {
        self.my(crate::style::Length::from(rems(2.75)))
    }
    fn my_12(self) -> Self {
        self.my(crate::style::Length::from(rems(3.)))
    }
    fn my_16(self) -> Self {
        self.my(crate::style::Length::from(rems(4.)))
    }
    fn my_20(self) -> Self {
        self.my(crate::style::Length::from(rems(5.)))
    }
    fn my_24(self) -> Self {
        self.my(crate::style::Length::from(rems(6.)))
    }
    fn my_32(self) -> Self {
        self.my(crate::style::Length::from(rems(8.)))
    }
    fn my_40(self) -> Self {
        self.my(crate::style::Length::from(rems(10.)))
    }
    fn my_48(self) -> Self {
        self.my(crate::style::Length::from(rems(12.)))
    }
    fn my_56(self) -> Self {
        self.my(crate::style::Length::from(rems(14.)))
    }
    fn my_64(self) -> Self {
        self.my(crate::style::Length::from(rems(16.)))
    }
    fn my_72(self) -> Self {
        self.my(crate::style::Length::from(rems(18.)))
    }
    fn my_80(self) -> Self {
        self.my(crate::style::Length::from(rems(20.)))
    }
    fn my_96(self) -> Self {
        self.my(crate::style::Length::from(rems(24.)))
    }
    fn my_112(self) -> Self {
        self.my(crate::style::Length::from(rems(28.)))
    }
    fn my_128(self) -> Self {
        self.my(crate::style::Length::from(rems(32.)))
    }
    fn my_px(self) -> Self {
        self.my(crate::style::Length::from(px(1.)))
    }
    fn my_full(self) -> Self {
        self.my(crate::style::Length::from(relative(1.)))
    }
    fn my_auto(self) -> Self {
        self.my(crate::style::Length::Auto)
    }
    fn my_1_2(self) -> Self {
        self.my(crate::style::Length::from(relative(0.5)))
    }
    fn my_1_3(self) -> Self {
        self.my(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn my_2_3(self) -> Self {
        self.my(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn my_1_4(self) -> Self {
        self.my(crate::style::Length::from(relative(0.25)))
    }
    fn my_2_4(self) -> Self {
        self.my(crate::style::Length::from(relative(0.5)))
    }
    fn my_3_4(self) -> Self {
        self.my(crate::style::Length::from(relative(0.75)))
    }
    fn my_1_5(self) -> Self {
        self.my(crate::style::Length::from(relative(0.2)))
    }
    fn my_2_5(self) -> Self {
        self.my(crate::style::Length::from(relative(0.4)))
    }
    fn my_3_5(self) -> Self {
        self.my(crate::style::Length::from(relative(0.6)))
    }
    fn my_4_5(self) -> Self {
        self.my(crate::style::Length::from(relative(0.8)))
    }
    fn my_1_6(self) -> Self {
        self.my(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn my_5_6(self) -> Self {
        self.my(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn my_1_12(self) -> Self {
        self.my(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn my_neg_0p5(self) -> Self {
        self.my(crate::style::Length::from(-(rems(0.125))))
    }
    fn my_neg_1(self) -> Self {
        self.my(crate::style::Length::from(-(rems(0.25))))
    }
    fn my_neg_1p5(self) -> Self {
        self.my(crate::style::Length::from(-(rems(0.375))))
    }
    fn my_neg_2(self) -> Self {
        self.my(crate::style::Length::from(-(rems(0.5))))
    }
    fn my_neg_2p5(self) -> Self {
        self.my(crate::style::Length::from(-(rems(0.625))))
    }
    fn my_neg_3(self) -> Self {
        self.my(crate::style::Length::from(-(rems(0.75))))
    }
    fn my_neg_3p5(self) -> Self {
        self.my(crate::style::Length::from(-(rems(0.875))))
    }
    fn my_neg_4(self) -> Self {
        self.my(crate::style::Length::from(-(rems(1.))))
    }
    fn my_neg_5(self) -> Self {
        self.my(crate::style::Length::from(-(rems(1.25))))
    }
    fn my_neg_6(self) -> Self {
        self.my(crate::style::Length::from(-(rems(1.5))))
    }
    fn my_neg_7(self) -> Self {
        self.my(crate::style::Length::from(-(rems(1.75))))
    }
    fn my_neg_8(self) -> Self {
        self.my(crate::style::Length::from(-(rems(2.))))
    }
    fn my_neg_9(self) -> Self {
        self.my(crate::style::Length::from(-(rems(2.25))))
    }
    fn my_neg_10(self) -> Self {
        self.my(crate::style::Length::from(-(rems(2.5))))
    }
    fn my_neg_11(self) -> Self {
        self.my(crate::style::Length::from(-(rems(2.75))))
    }
    fn my_neg_12(self) -> Self {
        self.my(crate::style::Length::from(-(rems(3.))))
    }
    fn my_neg_16(self) -> Self {
        self.my(crate::style::Length::from(-(rems(4.))))
    }
    fn my_neg_20(self) -> Self {
        self.my(crate::style::Length::from(-(rems(5.))))
    }
    fn my_neg_24(self) -> Self {
        self.my(crate::style::Length::from(-(rems(6.))))
    }
    fn my_neg_32(self) -> Self {
        self.my(crate::style::Length::from(-(rems(8.))))
    }
    fn my_neg_40(self) -> Self {
        self.my(crate::style::Length::from(-(rems(10.))))
    }
    fn my_neg_48(self) -> Self {
        self.my(crate::style::Length::from(-(rems(12.))))
    }
    fn my_neg_56(self) -> Self {
        self.my(crate::style::Length::from(-(rems(14.))))
    }
    fn my_neg_64(self) -> Self {
        self.my(crate::style::Length::from(-(rems(16.))))
    }
    fn my_neg_72(self) -> Self {
        self.my(crate::style::Length::from(-(rems(18.))))
    }
    fn my_neg_80(self) -> Self {
        self.my(crate::style::Length::from(-(rems(20.))))
    }
    fn my_neg_96(self) -> Self {
        self.my(crate::style::Length::from(-(rems(24.))))
    }
    fn my_neg_112(self) -> Self {
        self.my(crate::style::Length::from(-(rems(28.))))
    }
    fn my_neg_128(self) -> Self {
        self.my(crate::style::Length::from(-(rems(32.))))
    }
    fn my_neg_px(self) -> Self {
        self.my(crate::style::Length::from(-(px(1.))))
    }
    fn top_0(self) -> Self {
        self.top(crate::style::Length::from(px(0.)))
    }
    fn top_0p5(self) -> Self {
        self.top(crate::style::Length::from(rems(0.125)))
    }
    fn top_1(self) -> Self {
        self.top(crate::style::Length::from(rems(0.25)))
    }
    fn top_1p5(self) -> Self {
        self.top(crate::style::Length::from(rems(0.375)))
    }
    fn top_2(self) -> Self {
        self.top(crate::style::Length::from(rems(0.5)))
    }
    fn top_2p5(self) -> Self {
        self.top(crate::style::Length::from(rems(0.625)))
    }
    fn top_3(self) -> Self {
        self.top(crate::style::Length::from(rems(0.75)))
    }
    fn top_3p5(self) -> Self {
        self.top(crate::style::Length::from(rems(0.875)))
    }
    fn top_4(self) -> Self {
        self.top(crate::style::Length::from(rems(1.)))
    }
    fn top_5(self) -> Self {
        self.top(crate::style::Length::from(rems(1.25)))
    }
    fn top_6(self) -> Self {
        self.top(crate::style::Length::from(rems(1.5)))
    }
    fn top_7(self) -> Self {
        self.top(crate::style::Length::from(rems(1.75)))
    }
    fn top_8(self) -> Self {
        self.top(crate::style::Length::from(rems(2.)))
    }
    fn top_9(self) -> Self {
        self.top(crate::style::Length::from(rems(2.25)))
    }
    fn top_10(self) -> Self {
        self.top(crate::style::Length::from(rems(2.5)))
    }
    fn top_11(self) -> Self {
        self.top(crate::style::Length::from(rems(2.75)))
    }
    fn top_12(self) -> Self {
        self.top(crate::style::Length::from(rems(3.)))
    }
    fn top_16(self) -> Self {
        self.top(crate::style::Length::from(rems(4.)))
    }
    fn top_20(self) -> Self {
        self.top(crate::style::Length::from(rems(5.)))
    }
    fn top_24(self) -> Self {
        self.top(crate::style::Length::from(rems(6.)))
    }
    fn top_32(self) -> Self {
        self.top(crate::style::Length::from(rems(8.)))
    }
    fn top_40(self) -> Self {
        self.top(crate::style::Length::from(rems(10.)))
    }
    fn top_48(self) -> Self {
        self.top(crate::style::Length::from(rems(12.)))
    }
    fn top_56(self) -> Self {
        self.top(crate::style::Length::from(rems(14.)))
    }
    fn top_64(self) -> Self {
        self.top(crate::style::Length::from(rems(16.)))
    }
    fn top_72(self) -> Self {
        self.top(crate::style::Length::from(rems(18.)))
    }
    fn top_80(self) -> Self {
        self.top(crate::style::Length::from(rems(20.)))
    }
    fn top_96(self) -> Self {
        self.top(crate::style::Length::from(rems(24.)))
    }
    fn top_112(self) -> Self {
        self.top(crate::style::Length::from(rems(28.)))
    }
    fn top_128(self) -> Self {
        self.top(crate::style::Length::from(rems(32.)))
    }
    fn top_px(self) -> Self {
        self.top(crate::style::Length::from(px(1.)))
    }
    fn top_full(self) -> Self {
        self.top(crate::style::Length::from(relative(1.)))
    }
    fn top_auto(self) -> Self {
        self.top(crate::style::Length::Auto)
    }
    fn top_1_2(self) -> Self {
        self.top(crate::style::Length::from(relative(0.5)))
    }
    fn top_1_3(self) -> Self {
        self.top(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn top_2_3(self) -> Self {
        self.top(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn top_1_4(self) -> Self {
        self.top(crate::style::Length::from(relative(0.25)))
    }
    fn top_2_4(self) -> Self {
        self.top(crate::style::Length::from(relative(0.5)))
    }
    fn top_3_4(self) -> Self {
        self.top(crate::style::Length::from(relative(0.75)))
    }
    fn top_1_5(self) -> Self {
        self.top(crate::style::Length::from(relative(0.2)))
    }
    fn top_2_5(self) -> Self {
        self.top(crate::style::Length::from(relative(0.4)))
    }
    fn top_3_5(self) -> Self {
        self.top(crate::style::Length::from(relative(0.6)))
    }
    fn top_4_5(self) -> Self {
        self.top(crate::style::Length::from(relative(0.8)))
    }
    fn top_1_6(self) -> Self {
        self.top(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn top_5_6(self) -> Self {
        self.top(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn top_1_12(self) -> Self {
        self.top(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn top_neg_0p5(self) -> Self {
        self.top(crate::style::Length::from(-(rems(0.125))))
    }
    fn top_neg_1(self) -> Self {
        self.top(crate::style::Length::from(-(rems(0.25))))
    }
    fn top_neg_1p5(self) -> Self {
        self.top(crate::style::Length::from(-(rems(0.375))))
    }
    fn top_neg_2(self) -> Self {
        self.top(crate::style::Length::from(-(rems(0.5))))
    }
    fn top_neg_2p5(self) -> Self {
        self.top(crate::style::Length::from(-(rems(0.625))))
    }
    fn top_neg_3(self) -> Self {
        self.top(crate::style::Length::from(-(rems(0.75))))
    }
    fn top_neg_3p5(self) -> Self {
        self.top(crate::style::Length::from(-(rems(0.875))))
    }
    fn top_neg_4(self) -> Self {
        self.top(crate::style::Length::from(-(rems(1.))))
    }
    fn top_neg_5(self) -> Self {
        self.top(crate::style::Length::from(-(rems(1.25))))
    }
    fn top_neg_6(self) -> Self {
        self.top(crate::style::Length::from(-(rems(1.5))))
    }
    fn top_neg_7(self) -> Self {
        self.top(crate::style::Length::from(-(rems(1.75))))
    }
    fn top_neg_8(self) -> Self {
        self.top(crate::style::Length::from(-(rems(2.))))
    }
    fn top_neg_9(self) -> Self {
        self.top(crate::style::Length::from(-(rems(2.25))))
    }
    fn top_neg_10(self) -> Self {
        self.top(crate::style::Length::from(-(rems(2.5))))
    }
    fn top_neg_11(self) -> Self {
        self.top(crate::style::Length::from(-(rems(2.75))))
    }
    fn top_neg_12(self) -> Self {
        self.top(crate::style::Length::from(-(rems(3.))))
    }
    fn top_neg_16(self) -> Self {
        self.top(crate::style::Length::from(-(rems(4.))))
    }
    fn top_neg_20(self) -> Self {
        self.top(crate::style::Length::from(-(rems(5.))))
    }
    fn top_neg_24(self) -> Self {
        self.top(crate::style::Length::from(-(rems(6.))))
    }
    fn top_neg_32(self) -> Self {
        self.top(crate::style::Length::from(-(rems(8.))))
    }
    fn top_neg_40(self) -> Self {
        self.top(crate::style::Length::from(-(rems(10.))))
    }
    fn top_neg_48(self) -> Self {
        self.top(crate::style::Length::from(-(rems(12.))))
    }
    fn top_neg_56(self) -> Self {
        self.top(crate::style::Length::from(-(rems(14.))))
    }
    fn top_neg_64(self) -> Self {
        self.top(crate::style::Length::from(-(rems(16.))))
    }
    fn top_neg_72(self) -> Self {
        self.top(crate::style::Length::from(-(rems(18.))))
    }
    fn top_neg_80(self) -> Self {
        self.top(crate::style::Length::from(-(rems(20.))))
    }
    fn top_neg_96(self) -> Self {
        self.top(crate::style::Length::from(-(rems(24.))))
    }
    fn top_neg_112(self) -> Self {
        self.top(crate::style::Length::from(-(rems(28.))))
    }
    fn top_neg_128(self) -> Self {
        self.top(crate::style::Length::from(-(rems(32.))))
    }
    fn top_neg_px(self) -> Self {
        self.top(crate::style::Length::from(-(px(1.))))
    }
    fn bottom_0(self) -> Self {
        self.bottom(crate::style::Length::from(px(0.)))
    }
    fn bottom_0p5(self) -> Self {
        self.bottom(crate::style::Length::from(rems(0.125)))
    }
    fn bottom_1(self) -> Self {
        self.bottom(crate::style::Length::from(rems(0.25)))
    }
    fn bottom_1p5(self) -> Self {
        self.bottom(crate::style::Length::from(rems(0.375)))
    }
    fn bottom_2(self) -> Self {
        self.bottom(crate::style::Length::from(rems(0.5)))
    }
    fn bottom_2p5(self) -> Self {
        self.bottom(crate::style::Length::from(rems(0.625)))
    }
    fn bottom_3(self) -> Self {
        self.bottom(crate::style::Length::from(rems(0.75)))
    }
    fn bottom_3p5(self) -> Self {
        self.bottom(crate::style::Length::from(rems(0.875)))
    }
    fn bottom_4(self) -> Self {
        self.bottom(crate::style::Length::from(rems(1.)))
    }
    fn bottom_5(self) -> Self {
        self.bottom(crate::style::Length::from(rems(1.25)))
    }
    fn bottom_6(self) -> Self {
        self.bottom(crate::style::Length::from(rems(1.5)))
    }
    fn bottom_7(self) -> Self {
        self.bottom(crate::style::Length::from(rems(1.75)))
    }
    fn bottom_8(self) -> Self {
        self.bottom(crate::style::Length::from(rems(2.)))
    }
    fn bottom_9(self) -> Self {
        self.bottom(crate::style::Length::from(rems(2.25)))
    }
    fn bottom_10(self) -> Self {
        self.bottom(crate::style::Length::from(rems(2.5)))
    }
    fn bottom_11(self) -> Self {
        self.bottom(crate::style::Length::from(rems(2.75)))
    }
    fn bottom_12(self) -> Self {
        self.bottom(crate::style::Length::from(rems(3.)))
    }
    fn bottom_16(self) -> Self {
        self.bottom(crate::style::Length::from(rems(4.)))
    }
    fn bottom_20(self) -> Self {
        self.bottom(crate::style::Length::from(rems(5.)))
    }
    fn bottom_24(self) -> Self {
        self.bottom(crate::style::Length::from(rems(6.)))
    }
    fn bottom_32(self) -> Self {
        self.bottom(crate::style::Length::from(rems(8.)))
    }
    fn bottom_40(self) -> Self {
        self.bottom(crate::style::Length::from(rems(10.)))
    }
    fn bottom_48(self) -> Self {
        self.bottom(crate::style::Length::from(rems(12.)))
    }
    fn bottom_56(self) -> Self {
        self.bottom(crate::style::Length::from(rems(14.)))
    }
    fn bottom_64(self) -> Self {
        self.bottom(crate::style::Length::from(rems(16.)))
    }
    fn bottom_72(self) -> Self {
        self.bottom(crate::style::Length::from(rems(18.)))
    }
    fn bottom_80(self) -> Self {
        self.bottom(crate::style::Length::from(rems(20.)))
    }
    fn bottom_96(self) -> Self {
        self.bottom(crate::style::Length::from(rems(24.)))
    }
    fn bottom_112(self) -> Self {
        self.bottom(crate::style::Length::from(rems(28.)))
    }
    fn bottom_128(self) -> Self {
        self.bottom(crate::style::Length::from(rems(32.)))
    }
    fn bottom_px(self) -> Self {
        self.bottom(crate::style::Length::from(px(1.)))
    }
    fn bottom_full(self) -> Self {
        self.bottom(crate::style::Length::from(relative(1.)))
    }
    fn bottom_auto(self) -> Self {
        self.bottom(crate::style::Length::Auto)
    }
    fn bottom_1_2(self) -> Self {
        self.bottom(crate::style::Length::from(relative(0.5)))
    }
    fn bottom_1_3(self) -> Self {
        self.bottom(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn bottom_2_3(self) -> Self {
        self.bottom(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn bottom_1_4(self) -> Self {
        self.bottom(crate::style::Length::from(relative(0.25)))
    }
    fn bottom_2_4(self) -> Self {
        self.bottom(crate::style::Length::from(relative(0.5)))
    }
    fn bottom_3_4(self) -> Self {
        self.bottom(crate::style::Length::from(relative(0.75)))
    }
    fn bottom_1_5(self) -> Self {
        self.bottom(crate::style::Length::from(relative(0.2)))
    }
    fn bottom_2_5(self) -> Self {
        self.bottom(crate::style::Length::from(relative(0.4)))
    }
    fn bottom_3_5(self) -> Self {
        self.bottom(crate::style::Length::from(relative(0.6)))
    }
    fn bottom_4_5(self) -> Self {
        self.bottom(crate::style::Length::from(relative(0.8)))
    }
    fn bottom_1_6(self) -> Self {
        self.bottom(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn bottom_5_6(self) -> Self {
        self.bottom(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn bottom_1_12(self) -> Self {
        self.bottom(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn bottom_neg_0p5(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(0.125))))
    }
    fn bottom_neg_1(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(0.25))))
    }
    fn bottom_neg_1p5(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(0.375))))
    }
    fn bottom_neg_2(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(0.5))))
    }
    fn bottom_neg_2p5(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(0.625))))
    }
    fn bottom_neg_3(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(0.75))))
    }
    fn bottom_neg_3p5(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(0.875))))
    }
    fn bottom_neg_4(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(1.))))
    }
    fn bottom_neg_5(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(1.25))))
    }
    fn bottom_neg_6(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(1.5))))
    }
    fn bottom_neg_7(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(1.75))))
    }
    fn bottom_neg_8(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(2.))))
    }
    fn bottom_neg_9(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(2.25))))
    }
    fn bottom_neg_10(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(2.5))))
    }
    fn bottom_neg_11(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(2.75))))
    }
    fn bottom_neg_12(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(3.))))
    }
    fn bottom_neg_16(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(4.))))
    }
    fn bottom_neg_20(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(5.))))
    }
    fn bottom_neg_24(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(6.))))
    }
    fn bottom_neg_32(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(8.))))
    }
    fn bottom_neg_40(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(10.))))
    }
    fn bottom_neg_48(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(12.))))
    }
    fn bottom_neg_56(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(14.))))
    }
    fn bottom_neg_64(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(16.))))
    }
    fn bottom_neg_72(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(18.))))
    }
    fn bottom_neg_80(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(20.))))
    }
    fn bottom_neg_96(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(24.))))
    }
    fn bottom_neg_112(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(28.))))
    }
    fn bottom_neg_128(self) -> Self {
        self.bottom(crate::style::Length::from(-(rems(32.))))
    }
    fn bottom_neg_px(self) -> Self {
        self.bottom(crate::style::Length::from(-(px(1.))))
    }
    fn left_0(self) -> Self {
        self.left(crate::style::Length::from(px(0.)))
    }
    fn left_0p5(self) -> Self {
        self.left(crate::style::Length::from(rems(0.125)))
    }
    fn left_1(self) -> Self {
        self.left(crate::style::Length::from(rems(0.25)))
    }
    fn left_1p5(self) -> Self {
        self.left(crate::style::Length::from(rems(0.375)))
    }
    fn left_2(self) -> Self {
        self.left(crate::style::Length::from(rems(0.5)))
    }
    fn left_2p5(self) -> Self {
        self.left(crate::style::Length::from(rems(0.625)))
    }
    fn left_3(self) -> Self {
        self.left(crate::style::Length::from(rems(0.75)))
    }
    fn left_3p5(self) -> Self {
        self.left(crate::style::Length::from(rems(0.875)))
    }
    fn left_4(self) -> Self {
        self.left(crate::style::Length::from(rems(1.)))
    }
    fn left_5(self) -> Self {
        self.left(crate::style::Length::from(rems(1.25)))
    }
    fn left_6(self) -> Self {
        self.left(crate::style::Length::from(rems(1.5)))
    }
    fn left_7(self) -> Self {
        self.left(crate::style::Length::from(rems(1.75)))
    }
    fn left_8(self) -> Self {
        self.left(crate::style::Length::from(rems(2.)))
    }
    fn left_9(self) -> Self {
        self.left(crate::style::Length::from(rems(2.25)))
    }
    fn left_10(self) -> Self {
        self.left(crate::style::Length::from(rems(2.5)))
    }
    fn left_11(self) -> Self {
        self.left(crate::style::Length::from(rems(2.75)))
    }
    fn left_12(self) -> Self {
        self.left(crate::style::Length::from(rems(3.)))
    }
    fn left_16(self) -> Self {
        self.left(crate::style::Length::from(rems(4.)))
    }
    fn left_20(self) -> Self {
        self.left(crate::style::Length::from(rems(5.)))
    }
    fn left_24(self) -> Self {
        self.left(crate::style::Length::from(rems(6.)))
    }
    fn left_32(self) -> Self {
        self.left(crate::style::Length::from(rems(8.)))
    }
    fn left_40(self) -> Self {
        self.left(crate::style::Length::from(rems(10.)))
    }
    fn left_48(self) -> Self {
        self.left(crate::style::Length::from(rems(12.)))
    }
    fn left_56(self) -> Self {
        self.left(crate::style::Length::from(rems(14.)))
    }
    fn left_64(self) -> Self {
        self.left(crate::style::Length::from(rems(16.)))
    }
    fn left_72(self) -> Self {
        self.left(crate::style::Length::from(rems(18.)))
    }
    fn left_80(self) -> Self {
        self.left(crate::style::Length::from(rems(20.)))
    }
    fn left_96(self) -> Self {
        self.left(crate::style::Length::from(rems(24.)))
    }
    fn left_112(self) -> Self {
        self.left(crate::style::Length::from(rems(28.)))
    }
    fn left_128(self) -> Self {
        self.left(crate::style::Length::from(rems(32.)))
    }
    fn left_px(self) -> Self {
        self.left(crate::style::Length::from(px(1.)))
    }
    fn left_full(self) -> Self {
        self.left(crate::style::Length::from(relative(1.)))
    }
    fn left_auto(self) -> Self {
        self.left(crate::style::Length::Auto)
    }
    fn left_1_2(self) -> Self {
        self.left(crate::style::Length::from(relative(0.5)))
    }
    fn left_1_3(self) -> Self {
        self.left(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn left_2_3(self) -> Self {
        self.left(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn left_1_4(self) -> Self {
        self.left(crate::style::Length::from(relative(0.25)))
    }
    fn left_2_4(self) -> Self {
        self.left(crate::style::Length::from(relative(0.5)))
    }
    fn left_3_4(self) -> Self {
        self.left(crate::style::Length::from(relative(0.75)))
    }
    fn left_1_5(self) -> Self {
        self.left(crate::style::Length::from(relative(0.2)))
    }
    fn left_2_5(self) -> Self {
        self.left(crate::style::Length::from(relative(0.4)))
    }
    fn left_3_5(self) -> Self {
        self.left(crate::style::Length::from(relative(0.6)))
    }
    fn left_4_5(self) -> Self {
        self.left(crate::style::Length::from(relative(0.8)))
    }
    fn left_1_6(self) -> Self {
        self.left(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn left_5_6(self) -> Self {
        self.left(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn left_1_12(self) -> Self {
        self.left(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn left_neg_0p5(self) -> Self {
        self.left(crate::style::Length::from(-(rems(0.125))))
    }
    fn left_neg_1(self) -> Self {
        self.left(crate::style::Length::from(-(rems(0.25))))
    }
    fn left_neg_1p5(self) -> Self {
        self.left(crate::style::Length::from(-(rems(0.375))))
    }
    fn left_neg_2(self) -> Self {
        self.left(crate::style::Length::from(-(rems(0.5))))
    }
    fn left_neg_2p5(self) -> Self {
        self.left(crate::style::Length::from(-(rems(0.625))))
    }
    fn left_neg_3(self) -> Self {
        self.left(crate::style::Length::from(-(rems(0.75))))
    }
    fn left_neg_3p5(self) -> Self {
        self.left(crate::style::Length::from(-(rems(0.875))))
    }
    fn left_neg_4(self) -> Self {
        self.left(crate::style::Length::from(-(rems(1.))))
    }
    fn left_neg_5(self) -> Self {
        self.left(crate::style::Length::from(-(rems(1.25))))
    }
    fn left_neg_6(self) -> Self {
        self.left(crate::style::Length::from(-(rems(1.5))))
    }
    fn left_neg_7(self) -> Self {
        self.left(crate::style::Length::from(-(rems(1.75))))
    }
    fn left_neg_8(self) -> Self {
        self.left(crate::style::Length::from(-(rems(2.))))
    }
    fn left_neg_9(self) -> Self {
        self.left(crate::style::Length::from(-(rems(2.25))))
    }
    fn left_neg_10(self) -> Self {
        self.left(crate::style::Length::from(-(rems(2.5))))
    }
    fn left_neg_11(self) -> Self {
        self.left(crate::style::Length::from(-(rems(2.75))))
    }
    fn left_neg_12(self) -> Self {
        self.left(crate::style::Length::from(-(rems(3.))))
    }
    fn left_neg_16(self) -> Self {
        self.left(crate::style::Length::from(-(rems(4.))))
    }
    fn left_neg_20(self) -> Self {
        self.left(crate::style::Length::from(-(rems(5.))))
    }
    fn left_neg_24(self) -> Self {
        self.left(crate::style::Length::from(-(rems(6.))))
    }
    fn left_neg_32(self) -> Self {
        self.left(crate::style::Length::from(-(rems(8.))))
    }
    fn left_neg_40(self) -> Self {
        self.left(crate::style::Length::from(-(rems(10.))))
    }
    fn left_neg_48(self) -> Self {
        self.left(crate::style::Length::from(-(rems(12.))))
    }
    fn left_neg_56(self) -> Self {
        self.left(crate::style::Length::from(-(rems(14.))))
    }
    fn left_neg_64(self) -> Self {
        self.left(crate::style::Length::from(-(rems(16.))))
    }
    fn left_neg_72(self) -> Self {
        self.left(crate::style::Length::from(-(rems(18.))))
    }
    fn left_neg_80(self) -> Self {
        self.left(crate::style::Length::from(-(rems(20.))))
    }
    fn left_neg_96(self) -> Self {
        self.left(crate::style::Length::from(-(rems(24.))))
    }
    fn left_neg_112(self) -> Self {
        self.left(crate::style::Length::from(-(rems(28.))))
    }
    fn left_neg_128(self) -> Self {
        self.left(crate::style::Length::from(-(rems(32.))))
    }
    fn left_neg_px(self) -> Self {
        self.left(crate::style::Length::from(-(px(1.))))
    }
    fn right_0(self) -> Self {
        self.right(crate::style::Length::from(px(0.)))
    }
    fn right_0p5(self) -> Self {
        self.right(crate::style::Length::from(rems(0.125)))
    }
    fn right_1(self) -> Self {
        self.right(crate::style::Length::from(rems(0.25)))
    }
    fn right_1p5(self) -> Self {
        self.right(crate::style::Length::from(rems(0.375)))
    }
    fn right_2(self) -> Self {
        self.right(crate::style::Length::from(rems(0.5)))
    }
    fn right_2p5(self) -> Self {
        self.right(crate::style::Length::from(rems(0.625)))
    }
    fn right_3(self) -> Self {
        self.right(crate::style::Length::from(rems(0.75)))
    }
    fn right_3p5(self) -> Self {
        self.right(crate::style::Length::from(rems(0.875)))
    }
    fn right_4(self) -> Self {
        self.right(crate::style::Length::from(rems(1.)))
    }
    fn right_5(self) -> Self {
        self.right(crate::style::Length::from(rems(1.25)))
    }
    fn right_6(self) -> Self {
        self.right(crate::style::Length::from(rems(1.5)))
    }
    fn right_7(self) -> Self {
        self.right(crate::style::Length::from(rems(1.75)))
    }
    fn right_8(self) -> Self {
        self.right(crate::style::Length::from(rems(2.)))
    }
    fn right_9(self) -> Self {
        self.right(crate::style::Length::from(rems(2.25)))
    }
    fn right_10(self) -> Self {
        self.right(crate::style::Length::from(rems(2.5)))
    }
    fn right_11(self) -> Self {
        self.right(crate::style::Length::from(rems(2.75)))
    }
    fn right_12(self) -> Self {
        self.right(crate::style::Length::from(rems(3.)))
    }
    fn right_16(self) -> Self {
        self.right(crate::style::Length::from(rems(4.)))
    }
    fn right_20(self) -> Self {
        self.right(crate::style::Length::from(rems(5.)))
    }
    fn right_24(self) -> Self {
        self.right(crate::style::Length::from(rems(6.)))
    }
    fn right_32(self) -> Self {
        self.right(crate::style::Length::from(rems(8.)))
    }
    fn right_40(self) -> Self {
        self.right(crate::style::Length::from(rems(10.)))
    }
    fn right_48(self) -> Self {
        self.right(crate::style::Length::from(rems(12.)))
    }
    fn right_56(self) -> Self {
        self.right(crate::style::Length::from(rems(14.)))
    }
    fn right_64(self) -> Self {
        self.right(crate::style::Length::from(rems(16.)))
    }
    fn right_72(self) -> Self {
        self.right(crate::style::Length::from(rems(18.)))
    }
    fn right_80(self) -> Self {
        self.right(crate::style::Length::from(rems(20.)))
    }
    fn right_96(self) -> Self {
        self.right(crate::style::Length::from(rems(24.)))
    }
    fn right_112(self) -> Self {
        self.right(crate::style::Length::from(rems(28.)))
    }
    fn right_128(self) -> Self {
        self.right(crate::style::Length::from(rems(32.)))
    }
    fn right_px(self) -> Self {
        self.right(crate::style::Length::from(px(1.)))
    }
    fn right_full(self) -> Self {
        self.right(crate::style::Length::from(relative(1.)))
    }
    fn right_auto(self) -> Self {
        self.right(crate::style::Length::Auto)
    }
    fn right_1_2(self) -> Self {
        self.right(crate::style::Length::from(relative(0.5)))
    }
    fn right_1_3(self) -> Self {
        self.right(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn right_2_3(self) -> Self {
        self.right(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn right_1_4(self) -> Self {
        self.right(crate::style::Length::from(relative(0.25)))
    }
    fn right_2_4(self) -> Self {
        self.right(crate::style::Length::from(relative(0.5)))
    }
    fn right_3_4(self) -> Self {
        self.right(crate::style::Length::from(relative(0.75)))
    }
    fn right_1_5(self) -> Self {
        self.right(crate::style::Length::from(relative(0.2)))
    }
    fn right_2_5(self) -> Self {
        self.right(crate::style::Length::from(relative(0.4)))
    }
    fn right_3_5(self) -> Self {
        self.right(crate::style::Length::from(relative(0.6)))
    }
    fn right_4_5(self) -> Self {
        self.right(crate::style::Length::from(relative(0.8)))
    }
    fn right_1_6(self) -> Self {
        self.right(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn right_5_6(self) -> Self {
        self.right(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn right_1_12(self) -> Self {
        self.right(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn right_neg_0p5(self) -> Self {
        self.right(crate::style::Length::from(-(rems(0.125))))
    }
    fn right_neg_1(self) -> Self {
        self.right(crate::style::Length::from(-(rems(0.25))))
    }
    fn right_neg_1p5(self) -> Self {
        self.right(crate::style::Length::from(-(rems(0.375))))
    }
    fn right_neg_2(self) -> Self {
        self.right(crate::style::Length::from(-(rems(0.5))))
    }
    fn right_neg_2p5(self) -> Self {
        self.right(crate::style::Length::from(-(rems(0.625))))
    }
    fn right_neg_3(self) -> Self {
        self.right(crate::style::Length::from(-(rems(0.75))))
    }
    fn right_neg_3p5(self) -> Self {
        self.right(crate::style::Length::from(-(rems(0.875))))
    }
    fn right_neg_4(self) -> Self {
        self.right(crate::style::Length::from(-(rems(1.))))
    }
    fn right_neg_5(self) -> Self {
        self.right(crate::style::Length::from(-(rems(1.25))))
    }
    fn right_neg_6(self) -> Self {
        self.right(crate::style::Length::from(-(rems(1.5))))
    }
    fn right_neg_7(self) -> Self {
        self.right(crate::style::Length::from(-(rems(1.75))))
    }
    fn right_neg_8(self) -> Self {
        self.right(crate::style::Length::from(-(rems(2.))))
    }
    fn right_neg_9(self) -> Self {
        self.right(crate::style::Length::from(-(rems(2.25))))
    }
    fn right_neg_10(self) -> Self {
        self.right(crate::style::Length::from(-(rems(2.5))))
    }
    fn right_neg_11(self) -> Self {
        self.right(crate::style::Length::from(-(rems(2.75))))
    }
    fn right_neg_12(self) -> Self {
        self.right(crate::style::Length::from(-(rems(3.))))
    }
    fn right_neg_16(self) -> Self {
        self.right(crate::style::Length::from(-(rems(4.))))
    }
    fn right_neg_20(self) -> Self {
        self.right(crate::style::Length::from(-(rems(5.))))
    }
    fn right_neg_24(self) -> Self {
        self.right(crate::style::Length::from(-(rems(6.))))
    }
    fn right_neg_32(self) -> Self {
        self.right(crate::style::Length::from(-(rems(8.))))
    }
    fn right_neg_40(self) -> Self {
        self.right(crate::style::Length::from(-(rems(10.))))
    }
    fn right_neg_48(self) -> Self {
        self.right(crate::style::Length::from(-(rems(12.))))
    }
    fn right_neg_56(self) -> Self {
        self.right(crate::style::Length::from(-(rems(14.))))
    }
    fn right_neg_64(self) -> Self {
        self.right(crate::style::Length::from(-(rems(16.))))
    }
    fn right_neg_72(self) -> Self {
        self.right(crate::style::Length::from(-(rems(18.))))
    }
    fn right_neg_80(self) -> Self {
        self.right(crate::style::Length::from(-(rems(20.))))
    }
    fn right_neg_96(self) -> Self {
        self.right(crate::style::Length::from(-(rems(24.))))
    }
    fn right_neg_112(self) -> Self {
        self.right(crate::style::Length::from(-(rems(28.))))
    }
    fn right_neg_128(self) -> Self {
        self.right(crate::style::Length::from(-(rems(32.))))
    }
    fn right_neg_px(self) -> Self {
        self.right(crate::style::Length::from(-(px(1.))))
    }
    fn inset_0(self) -> Self {
        self.inset(crate::style::Length::from(px(0.)))
    }
    fn inset_0p5(self) -> Self {
        self.inset(crate::style::Length::from(rems(0.125)))
    }
    fn inset_1(self) -> Self {
        self.inset(crate::style::Length::from(rems(0.25)))
    }
    fn inset_1p5(self) -> Self {
        self.inset(crate::style::Length::from(rems(0.375)))
    }
    fn inset_2(self) -> Self {
        self.inset(crate::style::Length::from(rems(0.5)))
    }
    fn inset_2p5(self) -> Self {
        self.inset(crate::style::Length::from(rems(0.625)))
    }
    fn inset_3(self) -> Self {
        self.inset(crate::style::Length::from(rems(0.75)))
    }
    fn inset_3p5(self) -> Self {
        self.inset(crate::style::Length::from(rems(0.875)))
    }
    fn inset_4(self) -> Self {
        self.inset(crate::style::Length::from(rems(1.)))
    }
    fn inset_5(self) -> Self {
        self.inset(crate::style::Length::from(rems(1.25)))
    }
    fn inset_6(self) -> Self {
        self.inset(crate::style::Length::from(rems(1.5)))
    }
    fn inset_7(self) -> Self {
        self.inset(crate::style::Length::from(rems(1.75)))
    }
    fn inset_8(self) -> Self {
        self.inset(crate::style::Length::from(rems(2.)))
    }
    fn inset_9(self) -> Self {
        self.inset(crate::style::Length::from(rems(2.25)))
    }
    fn inset_10(self) -> Self {
        self.inset(crate::style::Length::from(rems(2.5)))
    }
    fn inset_11(self) -> Self {
        self.inset(crate::style::Length::from(rems(2.75)))
    }
    fn inset_12(self) -> Self {
        self.inset(crate::style::Length::from(rems(3.)))
    }
    fn inset_16(self) -> Self {
        self.inset(crate::style::Length::from(rems(4.)))
    }
    fn inset_20(self) -> Self {
        self.inset(crate::style::Length::from(rems(5.)))
    }
    fn inset_24(self) -> Self {
        self.inset(crate::style::Length::from(rems(6.)))
    }
    fn inset_32(self) -> Self {
        self.inset(crate::style::Length::from(rems(8.)))
    }
    fn inset_40(self) -> Self {
        self.inset(crate::style::Length::from(rems(10.)))
    }
    fn inset_48(self) -> Self {
        self.inset(crate::style::Length::from(rems(12.)))
    }
    fn inset_56(self) -> Self {
        self.inset(crate::style::Length::from(rems(14.)))
    }
    fn inset_64(self) -> Self {
        self.inset(crate::style::Length::from(rems(16.)))
    }
    fn inset_72(self) -> Self {
        self.inset(crate::style::Length::from(rems(18.)))
    }
    fn inset_80(self) -> Self {
        self.inset(crate::style::Length::from(rems(20.)))
    }
    fn inset_96(self) -> Self {
        self.inset(crate::style::Length::from(rems(24.)))
    }
    fn inset_112(self) -> Self {
        self.inset(crate::style::Length::from(rems(28.)))
    }
    fn inset_128(self) -> Self {
        self.inset(crate::style::Length::from(rems(32.)))
    }
    fn inset_px(self) -> Self {
        self.inset(crate::style::Length::from(px(1.)))
    }
    fn inset_full(self) -> Self {
        self.inset(crate::style::Length::from(relative(1.)))
    }
    fn inset_auto(self) -> Self {
        self.inset(crate::style::Length::Auto)
    }
    fn inset_1_2(self) -> Self {
        self.inset(crate::style::Length::from(relative(0.5)))
    }
    fn inset_1_3(self) -> Self {
        self.inset(crate::style::Length::from(relative(0.3333333333333333)))
    }
    fn inset_2_3(self) -> Self {
        self.inset(crate::style::Length::from(relative(0.6666666666666666)))
    }
    fn inset_1_4(self) -> Self {
        self.inset(crate::style::Length::from(relative(0.25)))
    }
    fn inset_2_4(self) -> Self {
        self.inset(crate::style::Length::from(relative(0.5)))
    }
    fn inset_3_4(self) -> Self {
        self.inset(crate::style::Length::from(relative(0.75)))
    }
    fn inset_1_5(self) -> Self {
        self.inset(crate::style::Length::from(relative(0.2)))
    }
    fn inset_2_5(self) -> Self {
        self.inset(crate::style::Length::from(relative(0.4)))
    }
    fn inset_3_5(self) -> Self {
        self.inset(crate::style::Length::from(relative(0.6)))
    }
    fn inset_4_5(self) -> Self {
        self.inset(crate::style::Length::from(relative(0.8)))
    }
    fn inset_1_6(self) -> Self {
        self.inset(crate::style::Length::from(relative(0.16666666666666666)))
    }
    fn inset_5_6(self) -> Self {
        self.inset(crate::style::Length::from(relative(0.8333333333333334)))
    }
    fn inset_1_12(self) -> Self {
        self.inset(crate::style::Length::from(relative(0.08333333333333333)))
    }
    fn inset_neg_0p5(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(0.125))))
    }
    fn inset_neg_1(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(0.25))))
    }
    fn inset_neg_1p5(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(0.375))))
    }
    fn inset_neg_2(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(0.5))))
    }
    fn inset_neg_2p5(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(0.625))))
    }
    fn inset_neg_3(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(0.75))))
    }
    fn inset_neg_3p5(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(0.875))))
    }
    fn inset_neg_4(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(1.))))
    }
    fn inset_neg_5(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(1.25))))
    }
    fn inset_neg_6(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(1.5))))
    }
    fn inset_neg_7(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(1.75))))
    }
    fn inset_neg_8(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(2.))))
    }
    fn inset_neg_9(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(2.25))))
    }
    fn inset_neg_10(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(2.5))))
    }
    fn inset_neg_11(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(2.75))))
    }
    fn inset_neg_12(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(3.))))
    }
    fn inset_neg_16(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(4.))))
    }
    fn inset_neg_20(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(5.))))
    }
    fn inset_neg_24(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(6.))))
    }
    fn inset_neg_32(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(8.))))
    }
    fn inset_neg_40(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(10.))))
    }
    fn inset_neg_48(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(12.))))
    }
    fn inset_neg_56(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(14.))))
    }
    fn inset_neg_64(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(16.))))
    }
    fn inset_neg_72(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(18.))))
    }
    fn inset_neg_80(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(20.))))
    }
    fn inset_neg_96(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(24.))))
    }
    fn inset_neg_112(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(28.))))
    }
    fn inset_neg_128(self) -> Self {
        self.inset(crate::style::Length::from(-(rems(32.))))
    }
    fn inset_neg_px(self) -> Self {
        self.inset(crate::style::Length::from(-(px(1.))))
    }
    fn p_0(self) -> Self {
        self.p(crate::style::DefiniteLength::from(px(0.)))
    }
    fn p_0p5(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(0.125)))
    }
    fn p_1(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(0.25)))
    }
    fn p_1p5(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(0.375)))
    }
    fn p_2(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(0.5)))
    }
    fn p_2p5(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(0.625)))
    }
    fn p_3(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(0.75)))
    }
    fn p_3p5(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(0.875)))
    }
    fn p_4(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(1.)))
    }
    fn p_5(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(1.25)))
    }
    fn p_6(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(1.5)))
    }
    fn p_7(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(1.75)))
    }
    fn p_8(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(2.)))
    }
    fn p_9(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(2.25)))
    }
    fn p_10(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(2.5)))
    }
    fn p_11(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(2.75)))
    }
    fn p_12(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(3.)))
    }
    fn p_16(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(4.)))
    }
    fn p_20(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(5.)))
    }
    fn p_24(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(6.)))
    }
    fn p_32(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(8.)))
    }
    fn p_40(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(10.)))
    }
    fn p_48(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(12.)))
    }
    fn p_56(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(14.)))
    }
    fn p_64(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(16.)))
    }
    fn p_72(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(18.)))
    }
    fn p_80(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(20.)))
    }
    fn p_96(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(24.)))
    }
    fn p_112(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(28.)))
    }
    fn p_128(self) -> Self {
        self.p(crate::style::DefiniteLength::from(rems(32.)))
    }
    fn p_px(self) -> Self {
        self.p(crate::style::DefiniteLength::from(px(1.)))
    }
    fn pt_0(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(px(0.)))
    }
    fn pt_0p5(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(0.125)))
    }
    fn pt_1(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(0.25)))
    }
    fn pt_1p5(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(0.375)))
    }
    fn pt_2(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(0.5)))
    }
    fn pt_2p5(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(0.625)))
    }
    fn pt_3(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(0.75)))
    }
    fn pt_3p5(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(0.875)))
    }
    fn pt_4(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(1.)))
    }
    fn pt_5(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(1.25)))
    }
    fn pt_6(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(1.5)))
    }
    fn pt_7(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(1.75)))
    }
    fn pt_8(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(2.)))
    }
    fn pt_9(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(2.25)))
    }
    fn pt_10(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(2.5)))
    }
    fn pt_11(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(2.75)))
    }
    fn pt_12(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(3.)))
    }
    fn pt_16(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(4.)))
    }
    fn pt_20(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(5.)))
    }
    fn pt_24(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(6.)))
    }
    fn pt_32(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(8.)))
    }
    fn pt_40(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(10.)))
    }
    fn pt_48(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(12.)))
    }
    fn pt_56(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(14.)))
    }
    fn pt_64(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(16.)))
    }
    fn pt_72(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(18.)))
    }
    fn pt_80(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(20.)))
    }
    fn pt_96(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(24.)))
    }
    fn pt_112(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(28.)))
    }
    fn pt_128(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(rems(32.)))
    }
    fn pt_px(self) -> Self {
        self.pt(crate::style::DefiniteLength::from(px(1.)))
    }
    fn pb_0(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(px(0.)))
    }
    fn pb_0p5(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(0.125)))
    }
    fn pb_1(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(0.25)))
    }
    fn pb_1p5(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(0.375)))
    }
    fn pb_2(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(0.5)))
    }
    fn pb_2p5(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(0.625)))
    }
    fn pb_3(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(0.75)))
    }
    fn pb_3p5(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(0.875)))
    }
    fn pb_4(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(1.)))
    }
    fn pb_5(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(1.25)))
    }
    fn pb_6(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(1.5)))
    }
    fn pb_7(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(1.75)))
    }
    fn pb_8(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(2.)))
    }
    fn pb_9(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(2.25)))
    }
    fn pb_10(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(2.5)))
    }
    fn pb_11(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(2.75)))
    }
    fn pb_12(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(3.)))
    }
    fn pb_16(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(4.)))
    }
    fn pb_20(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(5.)))
    }
    fn pb_24(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(6.)))
    }
    fn pb_32(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(8.)))
    }
    fn pb_40(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(10.)))
    }
    fn pb_48(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(12.)))
    }
    fn pb_56(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(14.)))
    }
    fn pb_64(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(16.)))
    }
    fn pb_72(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(18.)))
    }
    fn pb_80(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(20.)))
    }
    fn pb_96(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(24.)))
    }
    fn pb_112(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(28.)))
    }
    fn pb_128(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(rems(32.)))
    }
    fn pb_px(self) -> Self {
        self.pb(crate::style::DefiniteLength::from(px(1.)))
    }
    fn pl_0(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(px(0.)))
    }
    fn pl_0p5(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(0.125)))
    }
    fn pl_1(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(0.25)))
    }
    fn pl_1p5(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(0.375)))
    }
    fn pl_2(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(0.5)))
    }
    fn pl_2p5(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(0.625)))
    }
    fn pl_3(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(0.75)))
    }
    fn pl_3p5(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(0.875)))
    }
    fn pl_4(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(1.)))
    }
    fn pl_5(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(1.25)))
    }
    fn pl_6(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(1.5)))
    }
    fn pl_7(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(1.75)))
    }
    fn pl_8(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(2.)))
    }
    fn pl_9(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(2.25)))
    }
    fn pl_10(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(2.5)))
    }
    fn pl_11(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(2.75)))
    }
    fn pl_12(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(3.)))
    }
    fn pl_16(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(4.)))
    }
    fn pl_20(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(5.)))
    }
    fn pl_24(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(6.)))
    }
    fn pl_32(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(8.)))
    }
    fn pl_40(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(10.)))
    }
    fn pl_48(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(12.)))
    }
    fn pl_56(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(14.)))
    }
    fn pl_64(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(16.)))
    }
    fn pl_72(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(18.)))
    }
    fn pl_80(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(20.)))
    }
    fn pl_96(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(24.)))
    }
    fn pl_112(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(28.)))
    }
    fn pl_128(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(rems(32.)))
    }
    fn pl_px(self) -> Self {
        self.pl(crate::style::DefiniteLength::from(px(1.)))
    }
    fn pr_0(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(px(0.)))
    }
    fn pr_0p5(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(0.125)))
    }
    fn pr_1(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(0.25)))
    }
    fn pr_1p5(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(0.375)))
    }
    fn pr_2(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(0.5)))
    }
    fn pr_2p5(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(0.625)))
    }
    fn pr_3(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(0.75)))
    }
    fn pr_3p5(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(0.875)))
    }
    fn pr_4(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(1.)))
    }
    fn pr_5(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(1.25)))
    }
    fn pr_6(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(1.5)))
    }
    fn pr_7(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(1.75)))
    }
    fn pr_8(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(2.)))
    }
    fn pr_9(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(2.25)))
    }
    fn pr_10(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(2.5)))
    }
    fn pr_11(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(2.75)))
    }
    fn pr_12(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(3.)))
    }
    fn pr_16(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(4.)))
    }
    fn pr_20(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(5.)))
    }
    fn pr_24(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(6.)))
    }
    fn pr_32(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(8.)))
    }
    fn pr_40(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(10.)))
    }
    fn pr_48(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(12.)))
    }
    fn pr_56(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(14.)))
    }
    fn pr_64(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(16.)))
    }
    fn pr_72(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(18.)))
    }
    fn pr_80(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(20.)))
    }
    fn pr_96(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(24.)))
    }
    fn pr_112(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(28.)))
    }
    fn pr_128(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(rems(32.)))
    }
    fn pr_px(self) -> Self {
        self.pr(crate::style::DefiniteLength::from(px(1.)))
    }
    fn px_0(self) -> Self {
        self.px(crate::style::DefiniteLength::from(px(0.)))
    }
    fn px_0p5(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(0.125)))
    }
    fn px_1(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(0.25)))
    }
    fn px_1p5(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(0.375)))
    }
    fn px_2(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(0.5)))
    }
    fn px_2p5(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(0.625)))
    }
    fn px_3(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(0.75)))
    }
    fn px_3p5(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(0.875)))
    }
    fn px_4(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(1.)))
    }
    fn px_5(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(1.25)))
    }
    fn px_6(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(1.5)))
    }
    fn px_7(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(1.75)))
    }
    fn px_8(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(2.)))
    }
    fn px_9(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(2.25)))
    }
    fn px_10(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(2.5)))
    }
    fn px_11(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(2.75)))
    }
    fn px_12(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(3.)))
    }
    fn px_16(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(4.)))
    }
    fn px_20(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(5.)))
    }
    fn px_24(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(6.)))
    }
    fn px_32(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(8.)))
    }
    fn px_40(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(10.)))
    }
    fn px_48(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(12.)))
    }
    fn px_56(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(14.)))
    }
    fn px_64(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(16.)))
    }
    fn px_72(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(18.)))
    }
    fn px_80(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(20.)))
    }
    fn px_96(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(24.)))
    }
    fn px_112(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(28.)))
    }
    fn px_128(self) -> Self {
        self.px(crate::style::DefiniteLength::from(rems(32.)))
    }
    fn px_px(self) -> Self {
        self.px(crate::style::DefiniteLength::from(px(1.)))
    }
    fn py_0(self) -> Self {
        self.py(crate::style::DefiniteLength::from(px(0.)))
    }
    fn py_0p5(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(0.125)))
    }
    fn py_1(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(0.25)))
    }
    fn py_1p5(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(0.375)))
    }
    fn py_2(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(0.5)))
    }
    fn py_2p5(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(0.625)))
    }
    fn py_3(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(0.75)))
    }
    fn py_3p5(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(0.875)))
    }
    fn py_4(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(1.)))
    }
    fn py_5(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(1.25)))
    }
    fn py_6(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(1.5)))
    }
    fn py_7(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(1.75)))
    }
    fn py_8(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(2.)))
    }
    fn py_9(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(2.25)))
    }
    fn py_10(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(2.5)))
    }
    fn py_11(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(2.75)))
    }
    fn py_12(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(3.)))
    }
    fn py_16(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(4.)))
    }
    fn py_20(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(5.)))
    }
    fn py_24(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(6.)))
    }
    fn py_32(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(8.)))
    }
    fn py_40(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(10.)))
    }
    fn py_48(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(12.)))
    }
    fn py_56(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(14.)))
    }
    fn py_64(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(16.)))
    }
    fn py_72(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(18.)))
    }
    fn py_80(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(20.)))
    }
    fn py_96(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(24.)))
    }
    fn py_112(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(28.)))
    }
    fn py_128(self) -> Self {
        self.py(crate::style::DefiniteLength::from(rems(32.)))
    }
    fn py_px(self) -> Self {
        self.py(crate::style::DefiniteLength::from(px(1.)))
    }
    fn gap_0(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(px(0.)))
    }
    fn gap_0p5(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(0.125)))
    }
    fn gap_1(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(0.25)))
    }
    fn gap_1p5(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(0.375)))
    }
    fn gap_2(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(0.5)))
    }
    fn gap_2p5(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(0.625)))
    }
    fn gap_3(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(0.75)))
    }
    fn gap_3p5(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(0.875)))
    }
    fn gap_4(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(1.)))
    }
    fn gap_5(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(1.25)))
    }
    fn gap_6(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(1.5)))
    }
    fn gap_7(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(1.75)))
    }
    fn gap_8(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(2.)))
    }
    fn gap_9(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(2.25)))
    }
    fn gap_10(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(2.5)))
    }
    fn gap_11(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(2.75)))
    }
    fn gap_12(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(3.)))
    }
    fn gap_16(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(4.)))
    }
    fn gap_20(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(5.)))
    }
    fn gap_24(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(6.)))
    }
    fn gap_32(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(8.)))
    }
    fn gap_40(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(10.)))
    }
    fn gap_48(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(12.)))
    }
    fn gap_56(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(14.)))
    }
    fn gap_64(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(16.)))
    }
    fn gap_72(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(18.)))
    }
    fn gap_80(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(20.)))
    }
    fn gap_96(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(24.)))
    }
    fn gap_112(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(28.)))
    }
    fn gap_128(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(rems(32.)))
    }
    fn gap_px(self) -> Self {
        self.gap(crate::style::DefiniteLength::from(px(1.)))
    }
    fn gap_full(self) -> Self {
        self.gap(relative(1.))
    }
    fn gap_x_0(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(px(0.)))
    }
    fn gap_x_0p5(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(0.125)))
    }
    fn gap_x_1(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(0.25)))
    }
    fn gap_x_1p5(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(0.375)))
    }
    fn gap_x_2(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(0.5)))
    }
    fn gap_x_2p5(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(0.625)))
    }
    fn gap_x_3(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(0.75)))
    }
    fn gap_x_3p5(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(0.875)))
    }
    fn gap_x_4(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(1.)))
    }
    fn gap_x_5(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(1.25)))
    }
    fn gap_x_6(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(1.5)))
    }
    fn gap_x_7(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(1.75)))
    }
    fn gap_x_8(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(2.)))
    }
    fn gap_x_9(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(2.25)))
    }
    fn gap_x_10(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(2.5)))
    }
    fn gap_x_11(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(2.75)))
    }
    fn gap_x_12(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(3.)))
    }
    fn gap_x_16(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(4.)))
    }
    fn gap_x_20(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(5.)))
    }
    fn gap_x_24(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(6.)))
    }
    fn gap_x_32(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(8.)))
    }
    fn gap_x_40(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(10.)))
    }
    fn gap_x_48(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(12.)))
    }
    fn gap_x_56(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(14.)))
    }
    fn gap_x_64(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(16.)))
    }
    fn gap_x_72(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(18.)))
    }
    fn gap_x_80(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(20.)))
    }
    fn gap_x_96(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(24.)))
    }
    fn gap_x_112(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(28.)))
    }
    fn gap_x_128(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(rems(32.)))
    }
    fn gap_x_px(self) -> Self {
        self.gap_x(crate::style::DefiniteLength::from(px(1.)))
    }
    fn gap_x_full(self) -> Self {
        self.gap_x(relative(1.))
    }
    fn gap_y_0(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(px(0.)))
    }
    fn gap_y_0p5(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(0.125)))
    }
    fn gap_y_1(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(0.25)))
    }
    fn gap_y_1p5(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(0.375)))
    }
    fn gap_y_2(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(0.5)))
    }
    fn gap_y_2p5(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(0.625)))
    }
    fn gap_y_3(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(0.75)))
    }
    fn gap_y_3p5(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(0.875)))
    }
    fn gap_y_4(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(1.)))
    }
    fn gap_y_5(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(1.25)))
    }
    fn gap_y_6(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(1.5)))
    }
    fn gap_y_7(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(1.75)))
    }
    fn gap_y_8(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(2.)))
    }
    fn gap_y_9(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(2.25)))
    }
    fn gap_y_10(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(2.5)))
    }
    fn gap_y_11(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(2.75)))
    }
    fn gap_y_12(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(3.)))
    }
    fn gap_y_16(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(4.)))
    }
    fn gap_y_20(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(5.)))
    }
    fn gap_y_24(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(6.)))
    }
    fn gap_y_32(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(8.)))
    }
    fn gap_y_40(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(10.)))
    }
    fn gap_y_48(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(12.)))
    }
    fn gap_y_56(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(14.)))
    }
    fn gap_y_64(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(16.)))
    }
    fn gap_y_72(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(18.)))
    }
    fn gap_y_80(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(20.)))
    }
    fn gap_y_96(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(24.)))
    }
    fn gap_y_112(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(28.)))
    }
    fn gap_y_128(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(rems(32.)))
    }
    fn gap_y_px(self) -> Self {
        self.gap_y(crate::style::DefiniteLength::from(px(1.)))
    }
    fn gap_y_full(self) -> Self {
        self.gap_y(relative(1.))
    }
    fn border_0(self) -> Self {
        self.border_w(crate::style::AbsoluteLength::from(px(0.)))
    }
    fn border_t_0(mut self) -> Self {
        self.style().border_widths.top = Some(crate::style::AbsoluteLength::from(px(0.)));
        self
    }
    fn border_b_0(mut self) -> Self {
        self.style().border_widths.bottom = Some(crate::style::AbsoluteLength::from(px(0.)));
        self
    }
    fn border_l_0(mut self) -> Self {
        self.style().border_widths.left = Some(crate::style::AbsoluteLength::from(px(0.)));
        self
    }
    fn border_r_0(mut self) -> Self {
        self.style().border_widths.right = Some(crate::style::AbsoluteLength::from(px(0.)));
        self
    }
    fn border_x_0(mut self) -> Self {
        let v = Some(crate::style::AbsoluteLength::from(px(0.)));
        self.style().border_widths.left = v;
        self.style().border_widths.right = v;
        self
    }
    fn border_y_0(mut self) -> Self {
        let v = Some(crate::style::AbsoluteLength::from(px(0.)));
        self.style().border_widths.top = v;
        self.style().border_widths.bottom = v;
        self
    }
    fn border_1(self) -> Self {
        self.border_w(crate::style::AbsoluteLength::from(px(1.)))
    }
    fn border_t_1(mut self) -> Self {
        self.style().border_widths.top = Some(crate::style::AbsoluteLength::from(px(1.)));
        self
    }
    fn border_b_1(mut self) -> Self {
        self.style().border_widths.bottom = Some(crate::style::AbsoluteLength::from(px(1.)));
        self
    }
    fn border_l_1(mut self) -> Self {
        self.style().border_widths.left = Some(crate::style::AbsoluteLength::from(px(1.)));
        self
    }
    fn border_r_1(mut self) -> Self {
        self.style().border_widths.right = Some(crate::style::AbsoluteLength::from(px(1.)));
        self
    }
    fn border_x_1(mut self) -> Self {
        let v = Some(crate::style::AbsoluteLength::from(px(1.)));
        self.style().border_widths.left = v;
        self.style().border_widths.right = v;
        self
    }
    fn border_y_1(mut self) -> Self {
        let v = Some(crate::style::AbsoluteLength::from(px(1.)));
        self.style().border_widths.top = v;
        self.style().border_widths.bottom = v;
        self
    }
    fn border_2(self) -> Self {
        self.border_w(crate::style::AbsoluteLength::from(px(2.)))
    }
    fn border_t_2(mut self) -> Self {
        self.style().border_widths.top = Some(crate::style::AbsoluteLength::from(px(2.)));
        self
    }
    fn border_b_2(mut self) -> Self {
        self.style().border_widths.bottom = Some(crate::style::AbsoluteLength::from(px(2.)));
        self
    }
    fn border_l_2(mut self) -> Self {
        self.style().border_widths.left = Some(crate::style::AbsoluteLength::from(px(2.)));
        self
    }
    fn border_r_2(mut self) -> Self {
        self.style().border_widths.right = Some(crate::style::AbsoluteLength::from(px(2.)));
        self
    }
    fn border_x_2(mut self) -> Self {
        let v = Some(crate::style::AbsoluteLength::from(px(2.)));
        self.style().border_widths.left = v;
        self.style().border_widths.right = v;
        self
    }
    fn border_y_2(mut self) -> Self {
        let v = Some(crate::style::AbsoluteLength::from(px(2.)));
        self.style().border_widths.top = v;
        self.style().border_widths.bottom = v;
        self
    }
    fn border_4(self) -> Self {
        self.border_w(crate::style::AbsoluteLength::from(px(4.)))
    }
    fn border_t_4(mut self) -> Self {
        self.style().border_widths.top = Some(crate::style::AbsoluteLength::from(px(4.)));
        self
    }
    fn border_b_4(mut self) -> Self {
        self.style().border_widths.bottom = Some(crate::style::AbsoluteLength::from(px(4.)));
        self
    }
    fn border_l_4(mut self) -> Self {
        self.style().border_widths.left = Some(crate::style::AbsoluteLength::from(px(4.)));
        self
    }
    fn border_r_4(mut self) -> Self {
        self.style().border_widths.right = Some(crate::style::AbsoluteLength::from(px(4.)));
        self
    }
    fn border_x_4(mut self) -> Self {
        let v = Some(crate::style::AbsoluteLength::from(px(4.)));
        self.style().border_widths.left = v;
        self.style().border_widths.right = v;
        self
    }
    fn border_y_4(mut self) -> Self {
        let v = Some(crate::style::AbsoluteLength::from(px(4.)));
        self.style().border_widths.top = v;
        self.style().border_widths.bottom = v;
        self
    }
    fn border_8(self) -> Self {
        self.border_w(crate::style::AbsoluteLength::from(px(8.)))
    }
    fn border_t_8(mut self) -> Self {
        self.style().border_widths.top = Some(crate::style::AbsoluteLength::from(px(8.)));
        self
    }
    fn border_b_8(mut self) -> Self {
        self.style().border_widths.bottom = Some(crate::style::AbsoluteLength::from(px(8.)));
        self
    }
    fn border_l_8(mut self) -> Self {
        self.style().border_widths.left = Some(crate::style::AbsoluteLength::from(px(8.)));
        self
    }
    fn border_r_8(mut self) -> Self {
        self.style().border_widths.right = Some(crate::style::AbsoluteLength::from(px(8.)));
        self
    }
    fn border_x_8(mut self) -> Self {
        let v = Some(crate::style::AbsoluteLength::from(px(8.)));
        self.style().border_widths.left = v;
        self.style().border_widths.right = v;
        self
    }
    fn border_y_8(mut self) -> Self {
        let v = Some(crate::style::AbsoluteLength::from(px(8.)));
        self.style().border_widths.top = v;
        self.style().border_widths.bottom = v;
        self
    }
    fn border(self, width: impl Into<AbsoluteLength>) -> Self {
        self.border_w(width)
    }
    fn border_t(mut self, width: impl Into<AbsoluteLength>) -> Self {
        self.style().border_widths.top = Some(width.into());
        self
    }
    fn border_b(mut self, width: impl Into<AbsoluteLength>) -> Self {
        self.style().border_widths.bottom = Some(width.into());
        self
    }
    fn border_l(mut self, width: impl Into<AbsoluteLength>) -> Self {
        self.style().border_widths.left = Some(width.into());
        self
    }
    fn border_r(mut self, width: impl Into<AbsoluteLength>) -> Self {
        self.style().border_widths.right = Some(width.into());
        self
    }
    fn border_x(self, width: impl Into<AbsoluteLength>) -> Self {
        let w = width.into();
        self.border_l(w).border_r(w)
    }
    fn border_y(self, width: impl Into<AbsoluteLength>) -> Self {
        let w = width.into();
        self.border_t(w).border_b(w)
    }
    fn rounded_none(self) -> Self {
        self.rounded(crate::style::AbsoluteLength::from(px(0.)))
    }
    fn rounded_t_none(self) -> Self {
        self.rounded_t(crate::style::AbsoluteLength::from(px(0.)))
    }
    fn rounded_b_none(self) -> Self {
        self.rounded_b(crate::style::AbsoluteLength::from(px(0.)))
    }
    fn rounded_l_none(self) -> Self {
        self.rounded_l(crate::style::AbsoluteLength::from(px(0.)))
    }
    fn rounded_r_none(self) -> Self {
        self.rounded_r(crate::style::AbsoluteLength::from(px(0.)))
    }
    fn rounded_tl_none(self) -> Self {
        self.rounded_tl(crate::style::AbsoluteLength::from(px(0.)))
    }
    fn rounded_tr_none(self) -> Self {
        self.rounded_tr(crate::style::AbsoluteLength::from(px(0.)))
    }
    fn rounded_bl_none(self) -> Self {
        self.rounded_bl(crate::style::AbsoluteLength::from(px(0.)))
    }
    fn rounded_br_none(self) -> Self {
        self.rounded_br(crate::style::AbsoluteLength::from(px(0.)))
    }
    fn rounded_xs(self) -> Self {
        self.rounded(crate::style::AbsoluteLength::from(rems(0.125)))
    }
    fn rounded_t_xs(self) -> Self {
        self.rounded_t(crate::style::AbsoluteLength::from(rems(0.125)))
    }
    fn rounded_b_xs(self) -> Self {
        self.rounded_b(crate::style::AbsoluteLength::from(rems(0.125)))
    }
    fn rounded_l_xs(self) -> Self {
        self.rounded_l(crate::style::AbsoluteLength::from(rems(0.125)))
    }
    fn rounded_r_xs(self) -> Self {
        self.rounded_r(crate::style::AbsoluteLength::from(rems(0.125)))
    }
    fn rounded_tl_xs(self) -> Self {
        self.rounded_tl(crate::style::AbsoluteLength::from(rems(0.125)))
    }
    fn rounded_tr_xs(self) -> Self {
        self.rounded_tr(crate::style::AbsoluteLength::from(rems(0.125)))
    }
    fn rounded_bl_xs(self) -> Self {
        self.rounded_bl(crate::style::AbsoluteLength::from(rems(0.125)))
    }
    fn rounded_br_xs(self) -> Self {
        self.rounded_br(crate::style::AbsoluteLength::from(rems(0.125)))
    }
    fn rounded_sm(self) -> Self {
        self.rounded(crate::style::AbsoluteLength::from(rems(0.25)))
    }
    fn rounded_t_sm(self) -> Self {
        self.rounded_t(crate::style::AbsoluteLength::from(rems(0.25)))
    }
    fn rounded_b_sm(self) -> Self {
        self.rounded_b(crate::style::AbsoluteLength::from(rems(0.25)))
    }
    fn rounded_l_sm(self) -> Self {
        self.rounded_l(crate::style::AbsoluteLength::from(rems(0.25)))
    }
    fn rounded_r_sm(self) -> Self {
        self.rounded_r(crate::style::AbsoluteLength::from(rems(0.25)))
    }
    fn rounded_tl_sm(self) -> Self {
        self.rounded_tl(crate::style::AbsoluteLength::from(rems(0.25)))
    }
    fn rounded_tr_sm(self) -> Self {
        self.rounded_tr(crate::style::AbsoluteLength::from(rems(0.25)))
    }
    fn rounded_bl_sm(self) -> Self {
        self.rounded_bl(crate::style::AbsoluteLength::from(rems(0.25)))
    }
    fn rounded_br_sm(self) -> Self {
        self.rounded_br(crate::style::AbsoluteLength::from(rems(0.25)))
    }
    fn rounded_md(self) -> Self {
        self.rounded(crate::style::AbsoluteLength::from(rems(0.375)))
    }
    fn rounded_t_md(self) -> Self {
        self.rounded_t(crate::style::AbsoluteLength::from(rems(0.375)))
    }
    fn rounded_b_md(self) -> Self {
        self.rounded_b(crate::style::AbsoluteLength::from(rems(0.375)))
    }
    fn rounded_l_md(self) -> Self {
        self.rounded_l(crate::style::AbsoluteLength::from(rems(0.375)))
    }
    fn rounded_r_md(self) -> Self {
        self.rounded_r(crate::style::AbsoluteLength::from(rems(0.375)))
    }
    fn rounded_tl_md(self) -> Self {
        self.rounded_tl(crate::style::AbsoluteLength::from(rems(0.375)))
    }
    fn rounded_tr_md(self) -> Self {
        self.rounded_tr(crate::style::AbsoluteLength::from(rems(0.375)))
    }
    fn rounded_bl_md(self) -> Self {
        self.rounded_bl(crate::style::AbsoluteLength::from(rems(0.375)))
    }
    fn rounded_br_md(self) -> Self {
        self.rounded_br(crate::style::AbsoluteLength::from(rems(0.375)))
    }
    fn rounded_lg(self) -> Self {
        self.rounded(crate::style::AbsoluteLength::from(rems(0.5)))
    }
    fn rounded_t_lg(self) -> Self {
        self.rounded_t(crate::style::AbsoluteLength::from(rems(0.5)))
    }
    fn rounded_b_lg(self) -> Self {
        self.rounded_b(crate::style::AbsoluteLength::from(rems(0.5)))
    }
    fn rounded_l_lg(self) -> Self {
        self.rounded_l(crate::style::AbsoluteLength::from(rems(0.5)))
    }
    fn rounded_r_lg(self) -> Self {
        self.rounded_r(crate::style::AbsoluteLength::from(rems(0.5)))
    }
    fn rounded_tl_lg(self) -> Self {
        self.rounded_tl(crate::style::AbsoluteLength::from(rems(0.5)))
    }
    fn rounded_tr_lg(self) -> Self {
        self.rounded_tr(crate::style::AbsoluteLength::from(rems(0.5)))
    }
    fn rounded_bl_lg(self) -> Self {
        self.rounded_bl(crate::style::AbsoluteLength::from(rems(0.5)))
    }
    fn rounded_br_lg(self) -> Self {
        self.rounded_br(crate::style::AbsoluteLength::from(rems(0.5)))
    }
    fn rounded_xl(self) -> Self {
        self.rounded(crate::style::AbsoluteLength::from(rems(0.75)))
    }
    fn rounded_t_xl(self) -> Self {
        self.rounded_t(crate::style::AbsoluteLength::from(rems(0.75)))
    }
    fn rounded_b_xl(self) -> Self {
        self.rounded_b(crate::style::AbsoluteLength::from(rems(0.75)))
    }
    fn rounded_l_xl(self) -> Self {
        self.rounded_l(crate::style::AbsoluteLength::from(rems(0.75)))
    }
    fn rounded_r_xl(self) -> Self {
        self.rounded_r(crate::style::AbsoluteLength::from(rems(0.75)))
    }
    fn rounded_tl_xl(self) -> Self {
        self.rounded_tl(crate::style::AbsoluteLength::from(rems(0.75)))
    }
    fn rounded_tr_xl(self) -> Self {
        self.rounded_tr(crate::style::AbsoluteLength::from(rems(0.75)))
    }
    fn rounded_bl_xl(self) -> Self {
        self.rounded_bl(crate::style::AbsoluteLength::from(rems(0.75)))
    }
    fn rounded_br_xl(self) -> Self {
        self.rounded_br(crate::style::AbsoluteLength::from(rems(0.75)))
    }
    fn rounded_2xl(self) -> Self {
        self.rounded(crate::style::AbsoluteLength::from(rems(1.)))
    }
    fn rounded_t_2xl(self) -> Self {
        self.rounded_t(crate::style::AbsoluteLength::from(rems(1.)))
    }
    fn rounded_b_2xl(self) -> Self {
        self.rounded_b(crate::style::AbsoluteLength::from(rems(1.)))
    }
    fn rounded_l_2xl(self) -> Self {
        self.rounded_l(crate::style::AbsoluteLength::from(rems(1.)))
    }
    fn rounded_r_2xl(self) -> Self {
        self.rounded_r(crate::style::AbsoluteLength::from(rems(1.)))
    }
    fn rounded_tl_2xl(self) -> Self {
        self.rounded_tl(crate::style::AbsoluteLength::from(rems(1.)))
    }
    fn rounded_tr_2xl(self) -> Self {
        self.rounded_tr(crate::style::AbsoluteLength::from(rems(1.)))
    }
    fn rounded_bl_2xl(self) -> Self {
        self.rounded_bl(crate::style::AbsoluteLength::from(rems(1.)))
    }
    fn rounded_br_2xl(self) -> Self {
        self.rounded_br(crate::style::AbsoluteLength::from(rems(1.)))
    }
    fn rounded_3xl(self) -> Self {
        self.rounded(crate::style::AbsoluteLength::from(rems(1.5)))
    }
    fn rounded_t_3xl(self) -> Self {
        self.rounded_t(crate::style::AbsoluteLength::from(rems(1.5)))
    }
    fn rounded_b_3xl(self) -> Self {
        self.rounded_b(crate::style::AbsoluteLength::from(rems(1.5)))
    }
    fn rounded_l_3xl(self) -> Self {
        self.rounded_l(crate::style::AbsoluteLength::from(rems(1.5)))
    }
    fn rounded_r_3xl(self) -> Self {
        self.rounded_r(crate::style::AbsoluteLength::from(rems(1.5)))
    }
    fn rounded_tl_3xl(self) -> Self {
        self.rounded_tl(crate::style::AbsoluteLength::from(rems(1.5)))
    }
    fn rounded_tr_3xl(self) -> Self {
        self.rounded_tr(crate::style::AbsoluteLength::from(rems(1.5)))
    }
    fn rounded_bl_3xl(self) -> Self {
        self.rounded_bl(crate::style::AbsoluteLength::from(rems(1.5)))
    }
    fn rounded_br_3xl(self) -> Self {
        self.rounded_br(crate::style::AbsoluteLength::from(rems(1.5)))
    }
    fn rounded_full(self) -> Self {
        self.rounded(crate::style::AbsoluteLength::from(px(9999.)))
    }
    fn rounded_t_full(self) -> Self {
        self.rounded_t(crate::style::AbsoluteLength::from(px(9999.)))
    }
    fn rounded_b_full(self) -> Self {
        self.rounded_b(crate::style::AbsoluteLength::from(px(9999.)))
    }
    fn rounded_l_full(self) -> Self {
        self.rounded_l(crate::style::AbsoluteLength::from(px(9999.)))
    }
    fn rounded_r_full(self) -> Self {
        self.rounded_r(crate::style::AbsoluteLength::from(px(9999.)))
    }
    fn rounded_tl_full(self) -> Self {
        self.rounded_tl(crate::style::AbsoluteLength::from(px(9999.)))
    }
    fn rounded_tr_full(self) -> Self {
        self.rounded_tr(crate::style::AbsoluteLength::from(px(9999.)))
    }
    fn rounded_bl_full(self) -> Self {
        self.rounded_bl(crate::style::AbsoluteLength::from(px(9999.)))
    }
    fn rounded_br_full(self) -> Self {
        self.rounded_br(crate::style::AbsoluteLength::from(px(9999.)))
    }
    fn text_xs(self) -> Self {
        self.text_size(crate::style::AbsoluteLength::from(rems(0.75)))
    }
    fn text_sm(self) -> Self {
        self.text_size(crate::style::AbsoluteLength::from(rems(0.875)))
    }
    fn text_base(self) -> Self {
        self.text_size(crate::style::AbsoluteLength::from(rems(1.)))
    }
    fn text_lg(self) -> Self {
        self.text_size(crate::style::AbsoluteLength::from(rems(1.125)))
    }
    fn text_xl(self) -> Self {
        self.text_size(crate::style::AbsoluteLength::from(rems(1.25)))
    }
    fn text_2xl(self) -> Self {
        self.text_size(crate::style::AbsoluteLength::from(rems(1.5)))
    }
    fn text_3xl(self) -> Self {
        self.text_size(crate::style::AbsoluteLength::from(rems(1.875)))
    }
    fn shadow_none(mut self) -> Self {
        let _sh = crate::style::shadow_preset;
        self.style().box_shadow = Some(vec![]);
        self
    }
    fn shadow_2xs(mut self) -> Self {
        let sh = crate::style::shadow_preset;
        self.style().box_shadow = Some(vec![sh(0., 1., 0., 0., 0.05)]);
        self
    }
    fn shadow_xs(mut self) -> Self {
        let sh = crate::style::shadow_preset;
        self.style().box_shadow = Some(vec![sh(0., 1., 2., 0., 0.05)]);
        self
    }
    fn shadow_sm(mut self) -> Self {
        let sh = crate::style::shadow_preset;
        self.style().box_shadow = Some(vec![sh(0., 1., 3., 0., 0.1), sh(0., 1., 2., -1., 0.1)]);
        self
    }
    fn shadow_md(mut self) -> Self {
        let sh = crate::style::shadow_preset;
        self.style().box_shadow = Some(vec![sh(0., 4., 6., -1., 0.1), sh(0., 2., 4., -2., 0.1)]);
        self
    }
    fn shadow_lg(mut self) -> Self {
        let sh = crate::style::shadow_preset;
        self.style().box_shadow = Some(vec![sh(0., 10., 15., -3., 0.1), sh(0., 4., 6., -4., 0.1)]);
        self
    }
    fn shadow_xl(mut self) -> Self {
        let sh = crate::style::shadow_preset;
        self.style().box_shadow = Some(vec![sh(0., 20., 25., -5., 0.1), sh(0., 8., 10., -6., 0.1)]);
        self
    }
    fn shadow_2xl(mut self) -> Self {
        let sh = crate::style::shadow_preset;
        self.style().box_shadow = Some(vec![sh(0., 25., 50., -12., 0.25)]);
        self
    }
    fn cursor_default(self) -> Self {
        self.cursor(CursorStyle::Arrow)
    }
    fn cursor_pointer(self) -> Self {
        self.cursor(CursorStyle::PointingHand)
    }
    fn cursor_text(self) -> Self {
        self.cursor(CursorStyle::IBeam)
    }
    fn cursor_move(self) -> Self {
        self.cursor(CursorStyle::ClosedHand)
    }
    fn cursor_not_allowed(self) -> Self {
        self.cursor(CursorStyle::OperationNotAllowed)
    }
    fn cursor_context_menu(self) -> Self {
        self.cursor(CursorStyle::ContextualMenu)
    }
    fn cursor_crosshair(self) -> Self {
        self.cursor(CursorStyle::Crosshair)
    }
    fn cursor_vertical_text(self) -> Self {
        self.cursor(CursorStyle::IBeamCursorForVerticalLayout)
    }
    fn cursor_alias(self) -> Self {
        self.cursor(CursorStyle::DragLink)
    }
    fn cursor_copy(self) -> Self {
        self.cursor(CursorStyle::DragCopy)
    }
    fn cursor_no_drop(self) -> Self {
        self.cursor(CursorStyle::OperationNotAllowed)
    }
    fn cursor_grab(self) -> Self {
        self.cursor(CursorStyle::OpenHand)
    }
    fn cursor_grabbing(self) -> Self {
        self.cursor(CursorStyle::ClosedHand)
    }
    fn cursor_ew_resize(self) -> Self {
        self.cursor(CursorStyle::ResizeLeftRight)
    }
    fn cursor_ns_resize(self) -> Self {
        self.cursor(CursorStyle::ResizeUpDown)
    }
    fn cursor_nesw_resize(self) -> Self {
        self.cursor(CursorStyle::ResizeUpRightDownLeft)
    }
    fn cursor_nwse_resize(self) -> Self {
        self.cursor(CursorStyle::ResizeUpLeftDownRight)
    }
    fn cursor_col_resize(self) -> Self {
        self.cursor(CursorStyle::ResizeColumn)
    }
    fn cursor_row_resize(self) -> Self {
        self.cursor(CursorStyle::ResizeRow)
    }
    fn cursor_n_resize(self) -> Self {
        self.cursor(CursorStyle::ResizeUp)
    }
    fn cursor_e_resize(self) -> Self {
        self.cursor(CursorStyle::ResizeRight)
    }
    fn cursor_s_resize(self) -> Self {
        self.cursor(CursorStyle::ResizeDown)
    }
    fn cursor_w_resize(self) -> Self {
        self.cursor(CursorStyle::ResizeLeft)
    }
    fn font_thin(self) -> Self {
        self.font_weight(FontWeight::THIN)
    }
    fn font_extralight(self) -> Self {
        self.font_weight(FontWeight::EXTRA_LIGHT)
    }
    fn font_light(self) -> Self {
        self.font_weight(FontWeight::LIGHT)
    }
    fn font_normal(self) -> Self {
        self.font_weight(FontWeight::NORMAL)
    }
    fn font_medium(self) -> Self {
        self.font_weight(FontWeight::MEDIUM)
    }
    fn font_semibold(self) -> Self {
        self.font_weight(FontWeight::SEMIBOLD)
    }
    fn font_bold(self) -> Self {
        self.font_weight(FontWeight::BOLD)
    }
    fn font_extrabold(self) -> Self {
        self.font_weight(FontWeight::EXTRA_BOLD)
    }
    fn font_black(self) -> Self {
        self.font_weight(FontWeight::BLACK)
    }
}

/// A GPUI shadow preset: offset, blur, spread, black at `alpha`.
pub(crate) fn shadow_preset(x: f32, y: f32, blur: f32, spread: f32, alpha: f32) -> BoxShadow {
    BoxShadow {
        color: crate::color::hsla(0., 0., 0., alpha),
        offset: crate::geometry::point(px(x), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
    }
}

impl Styled for StyleRefinement {
    fn style(&mut self) -> &mut StyleRefinement {
        self
    }
}
