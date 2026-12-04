//! Input events in GPUI's shape, made from PrismSDK's pointer, wheel and
//! key events by the host.

use crate::geometry::{Bounds, Pixels, Point, point, px};
use std::path::PathBuf;

/// Keys held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    /// ⌘ on macOS, the Windows key elsewhere.
    pub platform: bool,
    pub function: bool,
}

impl Modifiers {
    pub fn none() -> Modifiers {
        Default::default()
    }
    pub fn command() -> Modifiers {
        Modifiers {
            platform: cfg!(target_os = "macos"),
            control: !cfg!(target_os = "macos"),
            ..Default::default()
        }
    }
    pub fn secondary_key() -> Modifiers {
        Self::command()
    }
    pub fn command_shift() -> Modifiers {
        Modifiers {
            shift: true,
            ..Self::command()
        }
    }
    pub fn control() -> Modifiers {
        Modifiers {
            control: true,
            ..Default::default()
        }
    }
    pub fn alt() -> Modifiers {
        Modifiers {
            alt: true,
            ..Default::default()
        }
    }
    pub fn shift() -> Modifiers {
        Modifiers {
            shift: true,
            ..Default::default()
        }
    }
    pub fn control_shift() -> Modifiers {
        Modifiers {
            control: true,
            shift: true,
            ..Default::default()
        }
    }
    pub fn modified(&self) -> bool {
        self.control || self.alt || self.shift || self.platform || self.function
    }
    pub fn secondary(&self) -> bool {
        if cfg!(target_os = "macos") {
            self.platform
        } else {
            self.control
        }
    }
    pub fn number_of_modifiers(&self) -> u8 {
        self.control as u8
            + self.alt as u8
            + self.shift as u8
            + self.platform as u8
            + self.function as u8
    }
    pub fn is_subset_of(&self, other: &Modifiers) -> bool {
        (!self.control || other.control)
            && (!self.alt || other.alt)
            && (!self.shift || other.shift)
            && (!self.platform || other.platform)
            && (!self.function || other.function)
    }

    pub(crate) fn from_prism(m: prism::Modifiers) -> Modifiers {
        Modifiers {
            control: m.control,
            alt: m.alt,
            shift: m.shift,
            platform: m.meta,
            function: false,
        }
    }
}

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MouseButton {
    #[default]
    Left,
    Right,
    Middle,
    Navigate(NavigationDirection),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NavigationDirection {
    Back,
    Forward,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MouseDownEvent {
    pub button: MouseButton,
    pub position: Point<Pixels>,
    pub modifiers: Modifiers,
    pub click_count: usize,
    pub first_mouse: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MouseUpEvent {
    pub button: MouseButton,
    pub position: Point<Pixels>,
    pub modifiers: Modifiers,
    pub click_count: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MouseMoveEvent {
    pub position: Point<Pixels>,
    pub pressed_button: Option<MouseButton>,
    pub modifiers: Modifiers,
}

impl MouseMoveEvent {
    pub fn dragging(&self) -> bool {
        self.pressed_button == Some(MouseButton::Left)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MouseExitEvent {
    pub position: Point<Pixels>,
    pub pressed_button: Option<MouseButton>,
    pub modifiers: Modifiers,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollDelta {
    Pixels(Point<Pixels>),
    Lines(Point<f32>),
}

impl Default for ScrollDelta {
    fn default() -> Self {
        ScrollDelta::Pixels(Point::default())
    }
}

impl ScrollDelta {
    pub fn precise(&self) -> bool {
        matches!(self, ScrollDelta::Pixels(_))
    }
    pub fn pixel_delta(&self, line_height: Pixels) -> Point<Pixels> {
        match self {
            ScrollDelta::Pixels(p) => *p,
            ScrollDelta::Lines(l) => point(line_height * l.x, line_height * l.y),
        }
    }
    pub fn coalesce(self, other: ScrollDelta) -> ScrollDelta {
        match (self, other) {
            (ScrollDelta::Pixels(a), ScrollDelta::Pixels(b)) => ScrollDelta::Pixels(a + b),
            (ScrollDelta::Lines(a), ScrollDelta::Lines(b)) => ScrollDelta::Lines(a + b),
            (_, b) => b,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TouchPhase {
    Started,
    #[default]
    Moved,
    Ended,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScrollWheelEvent {
    pub position: Point<Pixels>,
    pub delta: ScrollDelta,
    pub modifiers: Modifiers,
    pub touch_phase: TouchPhase,
}

/// A key and the keys held with it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Keystroke {
    pub modifiers: Modifiers,
    /// GPUI's name of the key: `a`, `enter`, `left`, `f2`, `space`…
    pub key: String,
    /// What the key types, if anything.
    pub key_char: Option<String>,
}

impl Keystroke {
    /// `"cmd-shift-z"` → the keystroke.
    pub fn parse(source: &str) -> Result<Keystroke, String> {
        let mut modifiers = Modifiers::default();
        let mut key = None;
        let mut parts = source.split('-').peekable();
        let mut pending_dash = false;
        while let Some(part) = parts.next() {
            if part.is_empty() {
                // "ctrl--": the key is '-'.
                if pending_dash || parts.peek().is_none() {
                    key = Some("-".to_string());
                }
                pending_dash = true;
                continue;
            }
            let last = parts.peek().is_none();
            match part {
                "ctrl" if !last => modifiers.control = true,
                "alt" | "option" if !last => modifiers.alt = true,
                "shift" if !last => modifiers.shift = true,
                "cmd" | "super" | "win" if !last => modifiers.platform = true,
                "fn" if !last => modifiers.function = true,
                "secondary" if !last => {
                    if cfg!(target_os = "macos") {
                        modifiers.platform = true
                    } else {
                        modifiers.control = true
                    }
                }
                k => key = Some(k.to_string()),
            }
        }
        let key = key.ok_or_else(|| format!("no key in keystroke {source:?}"))?;
        Ok(Keystroke {
            modifiers,
            key_char: None,
            key,
        })
    }

    /// The keystroke written back: `"cmd-shift-z"`.
    pub fn unparse(&self) -> String {
        let mut s = String::new();
        if self.modifiers.control {
            s.push_str("ctrl-");
        }
        if self.modifiers.alt {
            s.push_str("alt-");
        }
        if self.modifiers.shift {
            s.push_str("shift-");
        }
        if self.modifiers.platform {
            s.push_str("cmd-");
        }
        if self.modifiers.function {
            s.push_str("fn-");
        }
        s.push_str(&self.key);
        s
    }

    /// Whether this keystroke, as typed, triggers `binding` (a keystroke
    /// parsed from a key binding).
    pub(crate) fn matches(&self, binding: &Keystroke) -> bool {
        if self.modifiers.control != binding.modifiers.control
            || self.modifiers.alt != binding.modifiers.alt
            || self.modifiers.platform != binding.modifiers.platform
            || self.modifiers.function != binding.modifiers.function
        {
            return false;
        }
        if self.key == binding.key && self.modifiers.shift == binding.modifiers.shift {
            return true;
        }
        // "ctrl-shift-=" typed on a layout where shift-= is '+', or a
        // binding written with the shifted character itself.
        if let Some(ch) = &self.key_char
            && !binding.modifiers.shift
            && *ch == binding.key
        {
            return true;
        }
        false
    }

    /// The keystroke for a PrismSDK key event.
    pub(crate) fn from_prism(e: &prism::KeyEvent) -> Keystroke {
        let modifiers = Modifiers::from_prism(e.modifiers);
        let named = match e.key.as_str() {
            "Escape" => Some("escape"),
            "Enter" => Some("enter"),
            "Tab" => Some("tab"),
            "Backspace" => Some("backspace"),
            "Delete" => Some("delete"),
            "ArrowUp" => Some("up"),
            "ArrowDown" => Some("down"),
            "ArrowLeft" => Some("left"),
            "ArrowRight" => Some("right"),
            "Home" => Some("home"),
            "End" => Some("end"),
            "PageUp" => Some("pageup"),
            "PageDown" => Some("pagedown"),
            " " => Some("space"),
            "ContextMenu" => Some("menu"),
            _ => None,
        };
        if let Some(k) = named {
            let key_char = (k == "space" && !modifiers.control && !modifiers.platform)
                .then(|| " ".to_string());
            return Keystroke {
                modifiers,
                key: k.to_string(),
                key_char,
            };
        }
        if let Some(n) = e.key.strip_prefix('F')
            && let Ok(n) = n.parse::<u8>()
        {
            return Keystroke {
                modifiers,
                key: format!("f{n}"),
                key_char: None,
            };
        }
        let typed = e.key.clone();
        let key = typed.to_lowercase();
        let types = !modifiers.control && !modifiers.platform && typed.chars().count() == 1;
        Keystroke {
            modifiers,
            key,
            key_char: types.then_some(typed),
        }
    }
}

impl std::fmt::Display for Keystroke {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.unparse())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyDownEvent {
    pub keystroke: Keystroke,
    pub is_held: bool,
    pub prefer_character_input: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyUpEvent {
    pub keystroke: Keystroke,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModifiersChangedEvent {
    pub modifiers: Modifiers,
    pub capslock: Capslock,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capslock {
    pub on: bool,
}

/// A press and release on the same element.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MouseClickEvent {
    pub down: MouseDownEvent,
    pub up: MouseUpEvent,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyboardClickEvent {
    pub keystroke: Keystroke,
    pub bounds: Bounds<Pixels>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClickEvent {
    Mouse(MouseClickEvent),
    Keyboard(KeyboardClickEvent),
}

impl Default for ClickEvent {
    fn default() -> Self {
        ClickEvent::Mouse(MouseClickEvent::default())
    }
}

impl ClickEvent {
    pub fn modifiers(&self) -> Modifiers {
        match self {
            ClickEvent::Mouse(m) => m.up.modifiers,
            ClickEvent::Keyboard(k) => k.keystroke.modifiers,
        }
    }
    pub fn position(&self) -> Point<Pixels> {
        match self {
            ClickEvent::Mouse(m) => m.up.position,
            ClickEvent::Keyboard(k) => k.bounds.center(),
        }
    }
    pub fn click_count(&self) -> usize {
        match self {
            ClickEvent::Mouse(m) => m.up.click_count,
            ClickEvent::Keyboard(_) => 1,
        }
    }
    pub fn mouse_button(&self) -> Option<MouseButton> {
        match self {
            ClickEvent::Mouse(m) => Some(m.up.button),
            ClickEvent::Keyboard(_) => None,
        }
    }
    pub fn standard_click(&self) -> bool {
        match self {
            ClickEvent::Mouse(m) => m.up.button == MouseButton::Left,
            ClickEvent::Keyboard(_) => true,
        }
    }
    pub fn is_right_click(&self) -> bool {
        self.mouse_button() == Some(MouseButton::Right)
    }
    pub fn is_middle_click(&self) -> bool {
        self.mouse_button() == Some(MouseButton::Middle)
    }
    pub fn is_keyboard(&self) -> bool {
        matches!(self, ClickEvent::Keyboard(_))
    }
    pub fn first_focus(&self) -> bool {
        false
    }
    /// The press (a keyboard click has none: a default one).
    pub fn down(&self) -> MouseDownEvent {
        match self {
            ClickEvent::Mouse(m) => m.down.clone(),
            ClickEvent::Keyboard(_) => MouseDownEvent::default(),
        }
    }
    pub fn up(&self) -> MouseUpEvent {
        match self {
            ClickEvent::Mouse(m) => m.up.clone(),
            ClickEvent::Keyboard(_) => MouseUpEvent::default(),
        }
    }
}

/// The phase of an event's dispatch: from the root down (capture), then
/// from the target up (bubble).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DispatchPhase {
    #[default]
    Bubble,
    Capture,
}

impl DispatchPhase {
    pub fn bubble(self) -> bool {
        self == DispatchPhase::Bubble
    }
    pub fn capture(self) -> bool {
        self == DispatchPhase::Capture
    }
}

/// Files dropped from the system.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExternalPaths(pub Vec<PathBuf>);

impl ExternalPaths {
    pub fn paths(&self) -> &[PathBuf] {
        &self.0
    }
}

/// A drag moving over an element (`on_drag_move`).
pub struct DragMoveEvent<T> {
    pub event: MouseMoveEvent,
    pub bounds: Bounds<Pixels>,
    pub(crate) drag: std::rc::Rc<dyn std::any::Any>,
    pub(crate) _marker: std::marker::PhantomData<T>,
}

impl<T: 'static> DragMoveEvent<T> {
    pub fn drag<'a>(&'a self, _cx: &'a crate::App) -> &'a T {
        self.drag.downcast_ref::<T>().expect("the dragged value")
    }
}

/// Mouse events as one type (`on_mouse_event`).
pub trait MouseEvent: Clone + 'static {
    fn position(&self) -> Point<Pixels>;
}
impl MouseEvent for MouseDownEvent {
    fn position(&self) -> Point<Pixels> {
        self.position
    }
}
impl MouseEvent for MouseUpEvent {
    fn position(&self) -> Point<Pixels> {
        self.position
    }
}
impl MouseEvent for MouseMoveEvent {
    fn position(&self) -> Point<Pixels> {
        self.position
    }
}
impl MouseEvent for ScrollWheelEvent {
    fn position(&self) -> Point<Pixels> {
        self.position
    }
}

/// Every input event, as the window dispatches it.
#[derive(Clone, Debug)]
pub enum PlatformInput {
    MouseDown(MouseDownEvent),
    MouseUp(MouseUpEvent),
    MouseMove(MouseMoveEvent),
    ScrollWheel(ScrollWheelEvent),
    KeyDown(KeyDownEvent),
    KeyUp(KeyUpEvent),
    ModifiersChanged(ModifiersChangedEvent),
    FileDrop(ExternalPaths, Point<Pixels>),
}

macro_rules! platform_input_from {
    ($($event:ident => $variant:ident),*) => {$(
        impl From<$event> for PlatformInput {
            fn from(event: $event) -> Self {
                PlatformInput::$variant(event)
            }
        }
    )*};
}
platform_input_from!(
    MouseDownEvent => MouseDown,
    MouseUpEvent => MouseUp,
    MouseMoveEvent => MouseMove,
    ScrollWheelEvent => ScrollWheel,
    KeyDownEvent => KeyDown,
    KeyUpEvent => KeyUp,
    ModifiersChangedEvent => ModifiersChanged
);

impl PlatformInput {
    pub(crate) fn position(&self) -> Option<Point<Pixels>> {
        match self {
            PlatformInput::MouseDown(e) => Some(e.position),
            PlatformInput::MouseUp(e) => Some(e.position),
            PlatformInput::MouseMove(e) => Some(e.position),
            PlatformInput::ScrollWheel(e) => Some(e.position),
            PlatformInput::FileDrop(_, p) => Some(*p),
            _ => None,
        }
    }
}

pub(crate) fn zero_point() -> Point<Pixels> {
    point(px(0.), px(0.))
}

/// A keystroke the window handled, and the action it ran.
#[derive(Debug)]
pub struct KeystrokeEvent {
    pub keystroke: Keystroke,
    pub action: Option<Box<dyn crate::action::Action>>,
    pub context_stack: Vec<crate::action::KeyContext>,
}

/// The focus left an element.
#[derive(Clone, Debug)]
pub struct FocusOutEvent {
    pub blurred: crate::window::FocusHandle,
}
