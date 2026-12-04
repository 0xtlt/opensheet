//! Windows: the root view, focus, the hitboxes and listeners each frame
//! registers, keyboard and mouse dispatch, and the painting API custom
//! elements and canvases draw with.

use crate::action::{Action, KeyContext};
use crate::app::{App, AppContext, Context, Entity, EntityId, Result, Subscription, VisualContext};
use crate::color::Hsla;
use crate::elements::{AnyView, Render};
use crate::events::{
    DispatchPhase, KeyDownEvent, KeyUpEvent, KeystrokeEvent, Modifiers, ModifiersChangedEvent,
    MouseButton, PlatformInput,
};
use crate::geometry::{Bounds, ContentMask, Pixels, Point, Size, point, px, size};
use crate::paint::{PaintOp, PaintQuad, Path, RenderImage, TextOp};
use crate::shared::{ElementId, SharedString};
use crate::style::{CursorStyle, Style, TextStyle, TextStyleRefinement};
use crate::text::TextSystem;
use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::marker::PhantomData;
use std::ops::Range;
use std::rc::{Rc, Weak};
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Ids and handles

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct WindowId(pub(crate) u64);

impl WindowId {
    pub fn as_u64(&self) -> u64 {
        self.0
    }
}

impl From<u64> for WindowId {
    fn from(id: u64) -> Self {
        WindowId(id)
    }
}

/// A window of any root view type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AnyWindowHandle {
    id: WindowId,
    root_type: TypeId,
}

impl AnyWindowHandle {
    pub(crate) fn new(id: WindowId, root_type: TypeId) -> Self {
        AnyWindowHandle { id, root_type }
    }
    pub fn window_id(&self) -> WindowId {
        self.id
    }
    pub fn downcast<V: 'static>(&self) -> Option<WindowHandle<V>> {
        (self.root_type == TypeId::of::<V>() || self.root_type == TypeId::of::<()>())
            .then(|| WindowHandle::new(self.id))
    }
    pub fn update<C: AppContext, R>(
        self,
        cx: &mut C,
        f: impl FnOnce(AnyView, &mut Window, &mut App) -> R,
    ) -> Result<R> {
        cx.update_window(self, f)
    }
}

/// A window whose root view is a `V`.
pub struct WindowHandle<V> {
    id: WindowId,
    _p: PhantomData<fn() -> V>,
}

impl<V> Clone for WindowHandle<V> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<V> Copy for WindowHandle<V> {}
impl<V> PartialEq for WindowHandle<V> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl<V> Eq for WindowHandle<V> {}
impl<V> std::hash::Hash for WindowHandle<V> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state)
    }
}
impl<V> std::fmt::Debug for WindowHandle<V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WindowHandle({})", self.id.0)
    }
}

impl<V: 'static> WindowHandle<V> {
    pub(crate) fn new(id: WindowId) -> Self {
        WindowHandle {
            id,
            _p: PhantomData,
        }
    }
    pub fn window_id(&self) -> WindowId {
        self.id
    }
    pub fn root<C: AppContext>(&self, cx: &mut C) -> Result<Entity<V>> {
        cx.update_window(self.into(), |root, _, _| {
            root.downcast::<V>()
                .map_err(|_| crate::app::Error("another root view type".into()))
        })?
    }
    pub fn update<C: AppContext, R>(
        &self,
        cx: &mut C,
        f: impl FnOnce(&mut V, &mut Window, &mut Context<V>) -> R,
    ) -> Result<R> {
        cx.update_window(self.into(), |root, window, cx| {
            let view = root
                .downcast::<V>()
                .map_err(|_| crate::app::Error("another root view type".into()))?;
            Ok(view.update(cx, |v, cx| f(v, window, cx)))
        })?
    }
    pub fn read<'a>(&self, cx: &'a App) -> Result<&'a V> {
        let window = cx
            .windows
            .iter()
            .find(|(id, _)| *id == self.id)
            .and_then(|(_, w)| w.as_ref())
            .ok_or_else(|| crate::app::Error("the window is closed or busy".into()))?;
        let root = window
            .root
            .clone()
            .ok_or_else(|| crate::app::Error("no root view".into()))?;
        let view = root
            .downcast::<V>()
            .map_err(|_| crate::app::Error("another root view type".into()))?;
        // The entity outlives this borrow: the window holds it.
        let state: &V = view.read(cx);
        Ok(unsafe { &*(state as *const V) })
    }
    pub fn read_with<C: AppContext, R>(&self, cx: &C, f: impl FnOnce(&V, &App) -> R) -> Result<R>
    where
        C: std::ops::Deref<Target = App>,
    {
        let app: &App = cx;
        Ok(f(self.read(app)?, app))
    }
    pub fn is_active(&self, cx: &mut App) -> Option<bool> {
        Some(cx.active_window().map(|w| w.window_id()) == Some(self.id))
    }
}

impl<V: 'static> From<WindowHandle<V>> for AnyWindowHandle {
    fn from(h: WindowHandle<V>) -> Self {
        AnyWindowHandle::new(h.id, TypeId::of::<V>())
    }
}
impl<V: 'static> From<&WindowHandle<V>> for AnyWindowHandle {
    fn from(h: &WindowHandle<V>) -> Self {
        AnyWindowHandle::new(h.id, TypeId::of::<V>())
    }
}

/// Where a window opens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowBounds {
    Windowed(Bounds<Pixels>),
    Maximized(Bounds<Pixels>),
    Fullscreen(Bounds<Pixels>),
}

impl WindowBounds {
    pub fn get_bounds(&self) -> Bounds<Pixels> {
        match self {
            WindowBounds::Windowed(b)
            | WindowBounds::Maximized(b)
            | WindowBounds::Fullscreen(b) => *b,
        }
    }
}

/// A window's title bar.
#[derive(Clone, Debug, Default)]
pub struct TitlebarOptions {
    pub title: Option<SharedString>,
    pub appears_transparent: bool,
    pub traffic_light_position: Option<Point<Pixels>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowKind {
    #[default]
    Normal,
    PopUp,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowDecorations {
    #[default]
    Server,
    Client,
}

/// How to open a window.
#[derive(Clone, Debug)]
pub struct WindowOptions {
    pub window_bounds: Option<WindowBounds>,
    pub titlebar: Option<TitlebarOptions>,
    pub focus: bool,
    pub show: bool,
    pub kind: WindowKind,
    pub is_movable: bool,
    pub is_resizable: bool,
    pub is_minimizable: bool,
    pub display_id: Option<u32>,
    pub window_background: (),
    pub app_id: Option<String>,
    pub window_min_size: Option<Size<Pixels>>,
    pub window_decorations: Option<WindowDecorations>,
}

impl Default for WindowOptions {
    fn default() -> Self {
        WindowOptions {
            window_bounds: None,
            titlebar: Some(TitlebarOptions::default()),
            focus: true,
            show: true,
            kind: WindowKind::Normal,
            is_movable: true,
            is_resizable: true,
            is_minimizable: true,
            display_id: None,
            window_background: (),
            app_id: None,
            window_min_size: None,
            window_decorations: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Focus

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct FocusId(pub(crate) u64);

impl FocusId {
    pub fn is_focused(&self, window: &Window) -> bool {
        window.focus == Some(*self)
    }
    pub fn contains_focused(&self, window: &Window, _cx: &App) -> bool {
        window.focus_path().contains(self)
    }
    pub fn within_focused(&self, window: &Window, _cx: &App) -> bool {
        window
            .focus
            .is_some_and(|f| window.focus_path_of(f).contains(self))
    }
}

/// Something that can take the keyboard focus.
#[derive(Clone)]
pub struct FocusHandle {
    pub id: FocusId,
    tab_index: isize,
    tab_stop: bool,
}

impl PartialEq for FocusHandle {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for FocusHandle {}
impl std::fmt::Debug for FocusHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FocusHandle({})", self.id.0)
    }
}

impl FocusHandle {
    pub(crate) fn new(id: FocusId) -> Self {
        FocusHandle {
            id,
            tab_index: 0,
            tab_stop: false,
        }
    }
    pub fn tab_index(mut self, index: isize) -> Self {
        self.tab_index = index;
        self
    }
    pub fn tab_stop(mut self, stop: bool) -> Self {
        self.tab_stop = stop;
        self
    }
    pub fn focus(&self, window: &mut Window) {
        window.focus(self);
    }
    pub fn is_focused(&self, window: &Window) -> bool {
        self.id.is_focused(window)
    }
    /// Whether this handle or one inside it has the focus.
    pub fn contains_focused(&self, window: &Window, cx: &App) -> bool {
        self.id.contains_focused(window, cx)
    }
    /// Whether the focus is this handle or one around it.
    pub fn within_focused(&self, window: &Window, cx: &App) -> bool {
        self.id.within_focused(window, cx)
    }
    pub fn downgrade(&self) -> WeakFocusHandle {
        WeakFocusHandle {
            handle: self.clone(),
        }
    }
    pub fn dispatch_action(&self, action: &dyn Action, window: &mut Window, cx: &mut App) {
        let prev = window.focus;
        window.focus = Some(self.id);
        window.dispatch_action(action.boxed_clone(), cx);
        if window.focus == Some(self.id) {
            window.focus = prev;
        }
    }
}

#[derive(Clone, Debug)]
pub struct WeakFocusHandle {
    handle: FocusHandle,
}

impl WeakFocusHandle {
    pub fn upgrade(&self) -> Option<FocusHandle> {
        Some(self.handle.clone())
    }
}

/// A view that can take the focus.
pub trait Focusable: 'static {
    fn focus_handle(&self, cx: &App) -> FocusHandle;
}

impl<V: Focusable> Focusable for Entity<V> {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.read(cx).focus_handle(cx)
    }
}

// ---------------------------------------------------------------------------
// Hitboxes and layout ids

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct HitboxId(pub(crate) u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HitboxBehavior {
    #[default]
    Normal,
    BlockMouse,
    BlockMouseExceptScroll,
}

/// A region of the window that takes the mouse.
#[derive(Clone, Debug)]
pub struct Hitbox {
    pub id: HitboxId,
    pub bounds: Bounds<Pixels>,
    pub content_mask: ContentMask<Pixels>,
    pub behavior: HitboxBehavior,
}

impl Hitbox {
    pub fn is_hovered(&self, window: &Window) -> bool {
        window.hovered.contains(&self.id)
    }
    pub fn should_handle_scroll(&self, window: &Window) -> bool {
        window.hovered_for_scroll.contains(&self.id)
    }
    pub(crate) fn contains(&self, p: &Point<Pixels>) -> bool {
        self.bounds.contains(p) && self.content_mask.bounds.contains(p)
    }
}

/// A node of a custom element's layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LayoutId(pub(crate) usize);

pub(crate) enum LayoutNode {
    Styled {
        style: Style,
        children: Vec<LayoutId>,
        key: u64,
    },
    Built(prism::Element, u64),
    Measured {
        style: Style,
        measure: Box<
            dyn FnOnce(
                Size<Option<Pixels>>,
                Size<crate::style::AvailableSpace>,
                &mut Window,
                &mut App,
            ) -> Size<Pixels>,
        >,
        key: u64,
    },
    Taken,
}

// ---------------------------------------------------------------------------
// Text input

/// A selection in UTF-16 offsets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UTF16Selection {
    pub range: Range<usize>,
    pub reversed: bool,
}

/// An entity that edits text: what typed text, the character palette and
/// dictation go to.
pub trait EntityInputHandler: 'static + Sized {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String>;
    fn selected_text_range(
        &mut self,
        ignore_disabled_input: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection>;
    fn marked_text_range(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Range<usize>>;
    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>);
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    );
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    );
    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>>;
    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize>;
    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        true
    }
}

/// The input handler of an element showing an [`EntityInputHandler`].
pub struct ElementInputHandler<V> {
    view: Entity<V>,
    element_bounds: Bounds<Pixels>,
}

impl<V: EntityInputHandler> ElementInputHandler<V> {
    pub fn new(element_bounds: Bounds<Pixels>, view: Entity<V>) -> Self {
        ElementInputHandler {
            view,
            element_bounds,
        }
    }
}

/// What the window sends text input to.
pub trait InputHandler {
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut App,
    );
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut App,
    );
    fn unmark_text(&mut self, window: &mut Window, cx: &mut App);
    fn accepts_text_input(&mut self, window: &mut Window, cx: &mut App) -> bool;
    fn selected_text_range(&mut self, window: &mut Window, cx: &mut App) -> Option<UTF16Selection>;
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<String>;
}

impl<V: EntityInputHandler> InputHandler for ElementInputHandler<V> {
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.view
            .update(cx, |v, cx| v.replace_text_in_range(range, text, window, cx));
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.view.update(cx, |v, cx| {
            v.replace_and_mark_text_in_range(range, text, selected, window, cx)
        });
    }
    fn unmark_text(&mut self, window: &mut Window, cx: &mut App) {
        self.view.update(cx, |v, cx| v.unmark_text(window, cx));
    }
    fn accepts_text_input(&mut self, window: &mut Window, cx: &mut App) -> bool {
        self.view
            .update(cx, |v, cx| v.accepts_text_input(window, cx))
    }
    fn selected_text_range(&mut self, window: &mut Window, cx: &mut App) -> Option<UTF16Selection> {
        self.view
            .update(cx, |v, cx| v.selected_text_range(false, window, cx))
    }
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<String> {
        let mut adjusted = None;
        self.view.update(cx, |v, cx| {
            v.text_for_range(range, &mut adjusted, window, cx)
        })
    }
}

impl<V> ElementInputHandler<V> {
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.element_bounds
    }
}

// ---------------------------------------------------------------------------
// Frames

pub(crate) type MouseListener = Rc<dyn Fn(&dyn Any, DispatchPhase, &mut Window, &mut App)>;
pub(crate) type KeyListener = Rc<dyn Fn(&dyn Any, DispatchPhase, &mut Window, &mut App)>;
pub(crate) type ActionListener = Rc<dyn Fn(&dyn Any, DispatchPhase, &mut Window, &mut App)>;

#[derive(Default)]
pub(crate) struct DispatchNode {
    pub parent: Option<usize>,
    pub context: Option<KeyContext>,
    pub focus_id: Option<FocusId>,
    pub tab_stop: Option<(isize, FocusHandle)>,
    pub key_listeners: Vec<KeyListener>,
    pub action_listeners: Vec<(TypeId, ActionListener)>,
}

/// A layer drawn over the window (`deferred`, `anchored`): its element,
/// where it goes, and its priority.
pub(crate) struct Overlay {
    pub priority: usize,
    pub order: usize,
    pub origin: Point<Pixels>,
    pub size: Option<Size<Pixels>>,
    pub element: prism::Element,
}

/// What one render of the window registered.
#[derive(Default)]
pub(crate) struct Frame {
    pub hitboxes: Vec<Hitbox>,
    pub mouse_listeners: Vec<MouseListener>,
    pub dispatch: Vec<DispatchNode>,
    pub input_handler: Option<(FocusId, Box<dyn InputHandler>)>,
    pub overlays: Vec<Overlay>,
    pub groups: HashMap<SharedString, Vec<HitboxId>>,
    pub seen_keys: HashSet<u64>,
    pub cursor: Option<CursorStyle>,
    pub debug_bounds: HashMap<String, u64>,
    pub tooltip: Option<(HitboxId, Rc<dyn Fn(&mut Window, &mut App) -> AnyView>)>,
    pub drop_targets: Vec<(
        HitboxId,
        TypeId,
        Rc<dyn Fn(&dyn Any, &mut Window, &mut App)>,
    )>,
}

/// A scope while elements are built: the key of the element, its scroll
/// offset and clip.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scope {
    pub key: u64,
    pub scroll: Point<Pixels>,
    pub clip: Option<Bounds<Pixels>>,
    pub dispatch: usize,
    pub child_index: usize,
}

/// Prompts answered by the platform (or a test).
pub(crate) struct PromptRequest {
    pub level: PromptLevel,
    pub message: String,
    pub detail: Option<String>,
    pub answers: Vec<String>,
    pub tx: futures::channel::oneshot::Sender<usize>,
}

pub use crate::platform::PromptLevel;

/// A window.
pub struct Window {
    pub(crate) id: WindowId,
    pub(crate) root: Option<AnyView>,
    pub(crate) title: String,
    pub(crate) bounds: Bounds<Pixels>,
    pub(crate) min_size: Option<Size<Pixels>>,
    pub(crate) transparent_titlebar: bool,
    pub(crate) scale_factor: f32,
    pub(crate) mouse_position: Point<Pixels>,
    pub(crate) modifiers: Modifiers,
    pub(crate) pressed_button: Option<MouseButton>,
    pub(crate) focus: Option<FocusId>,
    pub(crate) focus_before_frame: Option<FocusId>,
    pub(crate) dirty: bool,
    pub(crate) removed: bool,
    pub(crate) activated_at: u64,
    pub(crate) active: bool,
    pub(crate) keyed_states: HashMap<(u64, TypeId), (crate::app::AnyEntity, bool)>,
    pub(crate) element_states: HashMap<(u64, TypeId), Box<dyn Any>>,
    pub(crate) frame: Frame,
    pub(crate) rendered: Frame,
    /// Each element's frame, as PrismSDK last laid it out.
    pub(crate) frames: Rc<RefCell<HashMap<u64, Bounds<Pixels>>>>,
    /// How far each scroll view (by key) is scrolled.
    pub(crate) scroll_offsets: Rc<RefCell<HashMap<u64, Point<Pixels>>>>,
    pub(crate) scopes: Vec<Scope>,
    pub(crate) paint_stack: Vec<Vec<PaintOp>>,
    pub(crate) element_offset: Point<Pixels>,
    pub(crate) content_masks: Vec<Bounds<Pixels>>,
    pub(crate) text_styles: Vec<TextStyleRefinement>,
    pub(crate) layout_nodes: Vec<LayoutNode>,
    /// The canvases and custom elements being built that place elements
    /// of their own (`AnyElement::layout_as_root` / `prepaint_at`).
    pub(crate) placing: Vec<crate::elements::Placing>,
    /// The sizes of the elements measured on their own, by content.
    pub(crate) measures: crate::elements::Measures,
    pub(crate) hovered: HashSet<HitboxId>,
    pub(crate) hovered_for_scroll: HashSet<HitboxId>,
    pub(crate) next_frame_callbacks: Vec<Box<dyn FnOnce(&mut Window, &mut App)>>,
    pub(crate) focus_listeners: Vec<(u64, Rc<dyn Fn(&mut Window, &mut App)>)>,
    pub(crate) should_close: Option<Rc<dyn Fn(&mut Window, &mut App) -> bool>>,
    pub(crate) default_prevented: bool,
    pub(crate) pending_click: Option<(u64, MouseButton, Point<Pixels>)>,
    pub(crate) pending_drag: Option<(u64, Point<Pixels>)>,
    pub(crate) tooltip_since: Option<(HitboxId, std::time::Instant)>,
    pub(crate) tooltip_timer: Option<crate::executor::Task<()>>,
    pub(crate) pending_prompts: Vec<PromptRequest>,
    pub(crate) needs_layout_pass: bool,
    pub(crate) click_count: usize,
    pub(crate) last_click: Option<(std::time::Instant, Point<Pixels>)>,
    pub(crate) title_changed: bool,
    pub(crate) hitbox_counter: u64,
    pub(crate) focus_counter: u64,
    pub(crate) overlay_priority: usize,
}

impl Window {
    pub(crate) fn new(id: WindowId, options: WindowOptions, _cx: &mut App) -> Self {
        let bounds = options
            .window_bounds
            .map(|b| b.get_bounds())
            .unwrap_or(Bounds {
                origin: Point::default(),
                size: size(px(1280.), px(800.)),
            });
        let title = options
            .titlebar
            .as_ref()
            .and_then(|t| t.title.as_ref().map(|t| t.to_string()))
            .unwrap_or_default();
        Window {
            id,
            root: None,
            title,
            bounds,
            min_size: options.window_min_size,
            transparent_titlebar: options
                .titlebar
                .as_ref()
                .is_some_and(|t| t.appears_transparent),
            scale_factor: 2.,
            mouse_position: Point::default(),
            modifiers: Modifiers::default(),
            pressed_button: None,
            focus: None,
            focus_before_frame: None,
            dirty: true,
            removed: false,
            activated_at: id.0,
            active: true,
            keyed_states: HashMap::new(),
            element_states: HashMap::new(),
            frame: Frame::default(),
            rendered: Frame::default(),
            frames: Rc::default(),
            scroll_offsets: Rc::default(),
            scopes: Vec::new(),
            paint_stack: Vec::new(),
            element_offset: Point::default(),
            content_masks: Vec::new(),
            text_styles: Vec::new(),
            layout_nodes: Vec::new(),
            placing: Vec::new(),
            measures: Default::default(),
            hovered: HashSet::new(),
            hovered_for_scroll: HashSet::new(),
            next_frame_callbacks: Vec::new(),
            focus_listeners: Vec::new(),
            should_close: None,
            default_prevented: false,
            pending_click: None,
            pending_drag: None,
            tooltip_since: None,
            tooltip_timer: None,
            pending_prompts: Vec::new(),
            needs_layout_pass: false,
            click_count: 0,
            last_click: None,
            title_changed: true,
            hitbox_counter: 0,
            focus_counter: 0,
            overlay_priority: 0,
        }
    }

    pub fn window_handle(&self) -> AnyWindowHandle {
        let ty = self
            .root
            .as_ref()
            .map(|r| r.entity_type())
            .unwrap_or(TypeId::of::<()>());
        AnyWindowHandle::new(self.id, ty)
    }

    // --- Rendering ---

    /// Asks for a new render.
    pub fn refresh(&mut self) {
        self.dirty = true;
        crate::host::request_frame();
    }

    pub fn on_next_frame(&mut self, f: impl FnOnce(&mut Window, &mut App) + 'static) {
        self.next_frame_callbacks.push(Box::new(f));
        self.refresh();
    }

    /// Runs `f` after the current frame's elements were built.
    pub fn defer(&mut self, cx: &mut App, f: impl FnOnce(&mut Window, &mut App) + 'static) {
        let id = self.id;
        cx.defer(move |cx| {
            cx.with_window(id, f);
        });
    }

    pub fn viewport_size(&self) -> Size<Pixels> {
        self.bounds.size
    }
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }
    pub fn window_bounds(&self) -> WindowBounds {
        WindowBounds::Windowed(self.bounds)
    }
    pub fn scale_factor(&self) -> f32 {
        self.scale_factor
    }
    pub fn rem_size(&self) -> Pixels {
        px(crate::REM_SIZE)
    }
    pub fn line_height(&self) -> Pixels {
        let style = self.text_style();
        style.line_height_in_pixels(self.rem_size())
    }
    pub fn text_style(&self) -> TextStyle {
        let mut style = TextStyle::default();
        for r in &self.text_styles {
            style.refine(r);
        }
        style
    }
    pub fn text_system(&self) -> &std::sync::Arc<TextSystem> {
        TextSystem::shared()
    }
    pub fn mouse_position(&self) -> Point<Pixels> {
        self.mouse_position
    }
    pub fn modifiers(&self) -> Modifiers {
        self.modifiers
    }
    pub fn is_window_active(&self) -> bool {
        self.active
    }
    pub fn appearance(&self) -> crate::platform::WindowAppearance {
        crate::platform::WindowAppearance::Light
    }
    pub fn set_window_title(&mut self, title: &str) {
        if self.title != title {
            self.title = title.to_string();
            self.title_changed = true;
            crate::host::request_frame();
        }
    }
    pub fn set_cursor_style(&mut self, style: CursorStyle, _hitbox: &Hitbox) {
        self.frame.cursor = Some(style);
    }
    pub fn activate_window(&mut self) {
        self.activated_at = crate::host::tick();
        crate::host::platform_op(crate::platform::PlatformOp::Activate(true));
    }
    pub fn remove_window(&mut self) {
        self.removed = true;
    }
    pub fn minimize_window(&mut self) {
        crate::host::platform_op(crate::platform::PlatformOp::Minimize);
    }
    pub fn zoom_window(&mut self) {
        crate::host::platform_op(crate::platform::PlatformOp::Zoom);
    }
    pub fn titlebar_double_click(&mut self) {
        self.zoom_window();
    }
    pub fn toggle_fullscreen(&mut self) {
        crate::host::platform_op(crate::platform::PlatformOp::ToggleFullscreen);
    }
    pub fn show_character_palette(&mut self) {
        crate::host::platform_op(crate::platform::PlatformOp::CharacterPalette);
    }
    pub fn on_window_should_close(
        &mut self,
        _cx: &App,
        f: impl Fn(&mut Window, &mut App) -> bool + 'static,
    ) {
        self.should_close = Some(Rc::new(f));
    }
    pub fn prevent_default(&mut self) {
        self.default_prevented = true;
    }
    pub fn default_prevented(&self) -> bool {
        self.default_prevented
    }
    pub fn current_view(&self) -> EntityId {
        self.root
            .as_ref()
            .map(|r| r.entity_id())
            .unwrap_or_default()
    }
    pub fn draw(&mut self, cx: &mut App) -> ArenaClearNeeded {
        let _ = crate::host::build_window(self, cx);
        ArenaClearNeeded
    }

    /// A modal question: resolves to the index of the answer chosen.
    pub fn prompt(
        &mut self,
        level: PromptLevel,
        message: &str,
        detail: Option<&str>,
        answers: &[impl Into<crate::platform::PromptButton> + Clone],
        cx: &mut App,
    ) -> futures::channel::oneshot::Receiver<usize> {
        let (tx, rx) = futures::channel::oneshot::channel();
        let answers: Vec<String> = answers
            .iter()
            .map(|a| a.clone().into().label().to_string())
            .collect();
        let request = PromptRequest {
            level,
            message: message.to_string(),
            detail: detail.map(str::to_string),
            answers,
            tx,
        };
        if cx.headless {
            self.pending_prompts.push(request);
        } else {
            cx.platform_ops
                .push(crate::platform::PlatformOp::Prompt(request));
        }
        rx
    }

    // --- Keyed state ---

    /// State kept for `key` from frame to frame.
    pub fn use_keyed_state<S: 'static>(
        &mut self,
        key: impl Into<ElementId>,
        cx: &mut App,
        init: impl FnOnce(&mut Self, &mut Context<S>) -> S,
    ) -> Entity<S> {
        let k = (key.into().hash64(), TypeId::of::<S>());
        if let Some((entity, seen)) = self.keyed_states.get_mut(&k) {
            *seen = true;
            if let Ok(e) = entity.clone().downcast::<S>() {
                return e;
            }
        }
        let entity = cx.new(|cx| init(self, cx));
        self.keyed_states
            .insert(k, (entity.clone().into_any(), true));
        entity
    }

    pub fn use_state<S: 'static>(
        &mut self,
        cx: &mut App,
        init: impl FnOnce(&mut Self, &mut Context<S>) -> S,
    ) -> Entity<S> {
        let key = self.current_key();
        self.use_keyed_state(ElementId::Integer(key), cx, init)
    }

    /// Element state kept by GPUI-style global ids.
    pub fn with_element_state<S: 'static, R>(
        &mut self,
        global_id: &crate::shared::GlobalElementId,
        f: impl FnOnce(Option<S>, &mut Self) -> (R, S),
    ) -> R {
        let k = (global_id.hash64(), TypeId::of::<S>());
        let state = self
            .element_states
            .remove(&k)
            .and_then(|s| s.downcast::<S>().ok())
            .map(|s| *s);
        let (r, s) = f(state, self);
        self.element_states.insert(k, Box::new(s));
        r
    }

    pub fn with_optional_element_state<S: 'static, R>(
        &mut self,
        global_id: Option<&crate::shared::GlobalElementId>,
        f: impl FnOnce(Option<Option<S>>, &mut Self) -> (R, Option<S>),
    ) -> R {
        match global_id {
            Some(id) => self.with_element_state(id, |s: Option<S>, w| {
                let (r, s) = f(Some(s), w);
                (r, s.expect("element state"))
            }),
            None => f(None, self).0,
        }
    }

    // --- Focus ---

    pub fn focus(&mut self, handle: &FocusHandle) {
        if self.focus != Some(handle.id) {
            self.focus = Some(handle.id);
            self.refresh();
            crate::host::app_effect(crate::app::Effect::FocusChanged(self.id));
        }
    }
    pub fn blur(&mut self) {
        if self.focus.take().is_some() {
            self.refresh();
            crate::host::app_effect(crate::app::Effect::FocusChanged(self.id));
        }
    }
    pub fn focused(&self, _cx: &App) -> Option<FocusHandle> {
        self.focus.map(FocusHandle::new)
    }
    pub fn focus_next(&mut self) {
        self.move_focus(1);
    }
    pub fn focus_prev(&mut self) {
        self.move_focus(-1);
    }
    fn move_focus(&mut self, by: isize) {
        let mut stops: Vec<(isize, usize, FocusHandle)> = self
            .rendered
            .dispatch
            .iter()
            .enumerate()
            .filter_map(|(i, n)| n.tab_stop.as_ref().map(|(ix, h)| (*ix, i, h.clone())))
            .collect();
        stops.sort_by_key(|(ix, i, _)| (*ix, *i));
        if stops.is_empty() {
            return;
        }
        let current = self
            .focus
            .and_then(|f| stops.iter().position(|(_, _, h)| h.id == f));
        let n = stops.len() as isize;
        let next = match current {
            Some(c) => (c as isize + by).rem_euclid(n),
            None if by > 0 => 0,
            None => n - 1,
        };
        let handle = stops[next as usize].2.clone();
        self.focus(&handle);
    }

    pub fn on_focus_in(
        &mut self,
        handle: &FocusHandle,
        cx: &mut App,
        f: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Subscription {
        let id = handle.id;
        let was = Rc::new(std::cell::Cell::new(handle.contains_focused(self, cx)));
        self.add_focus_listener(cx, move |window, cx| {
            let now = window.focus_path().contains(&id);
            if now && !was.get() {
                f(window, cx);
            }
            was.set(now);
        })
    }

    pub fn on_focus_out(
        &mut self,
        handle: &FocusHandle,
        cx: &mut App,
        f: impl Fn(crate::events::FocusOutEvent, &mut Window, &mut App) + 'static,
    ) -> Subscription {
        let id = handle.id;
        let was = Rc::new(std::cell::Cell::new(handle.contains_focused(self, cx)));
        self.add_focus_listener(cx, move |window, cx| {
            let now = window.focus_path().contains(&id);
            if !now && was.get() {
                f(
                    crate::events::FocusOutEvent {
                        blurred: FocusHandle::new(id),
                    },
                    window,
                    cx,
                );
            }
            was.set(now);
        })
    }

    pub fn on_blur(
        &mut self,
        handle: &FocusHandle,
        cx: &mut App,
        f: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Subscription {
        let id = handle.id;
        let was = Rc::new(std::cell::Cell::new(handle.is_focused(self)));
        self.add_focus_listener(cx, move |window, cx| {
            let now = window.focus == Some(id);
            if !now && was.get() {
                f(window, cx);
            }
            was.set(now);
        })
    }

    pub fn on_focus(
        &mut self,
        handle: &FocusHandle,
        cx: &mut App,
        f: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Subscription {
        let id = handle.id;
        let was = Rc::new(std::cell::Cell::new(handle.is_focused(self)));
        self.add_focus_listener(cx, move |window, cx| {
            let now = window.focus == Some(id);
            if now && !was.get() {
                f(window, cx);
            }
            was.set(now);
        })
    }

    fn add_focus_listener(
        &mut self,
        cx: &mut App,
        f: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Subscription {
        self.focus_counter += 1;
        let sub = self.focus_counter;
        self.focus_listeners.push((sub, Rc::new(f)));
        let window_id = self.id;
        let _ = cx;
        Subscription::new(move || {
            crate::host::app_defer(move |cx| {
                if let Some(slot) = cx.windows.iter_mut().find(|(id, _)| *id == window_id) {
                    if let Some(w) = slot.1.as_mut() {
                        w.focus_listeners.retain(|(s, _)| *s != sub);
                    }
                }
            });
        })
    }

    pub(crate) fn notify_focus_listeners(&mut self, cx: &mut App) {
        let listeners: Vec<_> = self
            .focus_listeners
            .iter()
            .map(|(_, f)| f.clone())
            .collect();
        for f in listeners {
            f(self, cx);
        }
    }

    /// The focus ids from the focused element up to the root.
    pub(crate) fn focus_path(&self) -> Vec<FocusId> {
        match self.focus {
            Some(f) => self.focus_path_of(f),
            None => Vec::new(),
        }
    }

    pub(crate) fn focus_path_of(&self, focus: FocusId) -> Vec<FocusId> {
        let frame = &self.rendered;
        let Some(mut node) = frame
            .dispatch
            .iter()
            .position(|n| n.focus_id == Some(focus))
        else {
            return vec![focus];
        };
        let mut path = Vec::new();
        loop {
            if let Some(f) = frame.dispatch[node].focus_id {
                path.push(f);
            }
            match frame.dispatch[node].parent {
                Some(p) => node = p,
                None => break,
            }
        }
        path
    }

    /// The dispatch path (root first) of the focused element.
    fn dispatch_path(&self) -> Vec<usize> {
        let frame = &self.rendered;
        if frame.dispatch.is_empty() {
            return Vec::new();
        }
        let start = self
            .focus
            .and_then(|f| frame.dispatch.iter().position(|n| n.focus_id == Some(f)))
            .unwrap_or(0);
        let mut path = vec![start];
        let mut node = start;
        while let Some(p) = frame.dispatch[node].parent {
            path.push(p);
            node = p;
        }
        path.reverse();
        path
    }

    /// The key contexts of the focused element, root first.
    pub fn context_stack(&self) -> Vec<KeyContext> {
        self.dispatch_path()
            .into_iter()
            .filter_map(|i| self.rendered.dispatch[i].context.clone())
            .collect()
    }

    // --- Actions and keys ---

    pub fn dispatch_action(&mut self, action: Box<dyn Action>, cx: &mut App) {
        let path = self.dispatch_path();
        let ty = action.action_type();
        // Capture, root first.
        cx.propagate_event = true;
        for &i in &path {
            let listeners: Vec<ActionListener> = self.rendered.dispatch[i]
                .action_listeners
                .iter()
                .filter(|(t, _)| *t == ty)
                .map(|(_, f)| f.clone())
                .collect();
            for f in listeners {
                f(action.as_any(), DispatchPhase::Capture, self, cx);
                if !cx.propagate_event {
                    return;
                }
            }
        }
        // Bubble, focused first.
        for &i in path.iter().rev() {
            let listeners: Vec<ActionListener> = self
                .rendered
                .dispatch
                .get(i)
                .map(|n| {
                    n.action_listeners
                        .iter()
                        .filter(|(t, _)| *t == ty)
                        .map(|(_, f)| f.clone())
                        .collect()
                })
                .unwrap_or_default();
            for f in listeners.into_iter().rev() {
                cx.propagate_event = false;
                f(action.as_any(), DispatchPhase::Bubble, self, cx);
                if !cx.propagate_event {
                    return;
                }
            }
        }
        cx.dispatch_global_action(&*action);
    }

    /// Whether an action would be handled where the focus is.
    pub fn is_action_available(&self, action: &dyn Action, cx: &App) -> bool {
        let ty = action.action_type();
        self.dispatch_path().into_iter().any(|i| {
            self.rendered.dispatch[i]
                .action_listeners
                .iter()
                .any(|(t, _)| *t == ty)
        }) || cx.global_action_listeners.contains_key(&ty)
    }

    /// The keystroke bound to `action` where the focus is, for menus and
    /// tooltips.
    pub fn keystroke_text_for(&self, action: &dyn Action) -> String {
        self.bindings_for_action(action)
            .first()
            .map(|b| {
                b.keystrokes()
                    .iter()
                    .map(|k| k.inner().unparse())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default()
    }

    pub fn bindings_for_action(&self, action: &dyn Action) -> Vec<crate::action::KeyBinding> {
        crate::host::keymap()
            .map(|k| {
                k.borrow()
                    .bindings()
                    .filter(|b| b.action().partial_eq(action))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Handles a key press: bindings first, then key listeners, then typed
    /// text.
    pub(crate) fn dispatch_key_down(&mut self, event: KeyDownEvent, cx: &mut App) -> bool {
        self.modifiers = event.keystroke.modifiers;
        let contexts = self.context_stack();
        let actions = cx.keymap.borrow().actions_for(&event.keystroke, &contexts);
        if debug_enabled() {
            eprintln!(
                "[prism-bridge] key {:?} contexts={:?} actions={:?} focus={:?} path={}",
                event.keystroke.key,
                contexts
                    .iter()
                    .map(|c| format!("{c:?}"))
                    .collect::<Vec<_>>(),
                actions
                    .iter()
                    .map(|a| (a.name(), self.is_action_available(&**a, cx)))
                    .collect::<Vec<_>>(),
                self.focus,
                self.dispatch_path().len(),
            );
        }
        let mut handled = false;
        // The first action some element (or the app) handles wins.
        for action in actions {
            if self.is_action_available(&*action, cx) {
                self.dispatch_action(action.boxed_clone(), cx);
                handled = true;
                let observers: Vec<_> = cx
                    .keystroke_observers
                    .iter()
                    .map(|(_, f)| f.clone())
                    .collect();
                let ev = KeystrokeEvent {
                    keystroke: event.keystroke.clone(),
                    action: Some(action),
                    context_stack: contexts.clone(),
                };
                for f in observers {
                    f(&ev, self, cx);
                }
                break;
            }
        }
        if handled {
            return true;
        }
        // Key listeners: capture root first, bubble focused first.
        let path = self.dispatch_path();
        cx.propagate_event = true;
        self.default_prevented = false;
        for &i in &path {
            let listeners: Vec<KeyListener> = self.rendered.dispatch[i].key_listeners.clone();
            for f in listeners {
                f(&event, DispatchPhase::Capture, self, cx);
                if !cx.propagate_event {
                    return true;
                }
            }
        }
        for &i in path.iter().rev() {
            let listeners: Vec<KeyListener> = self
                .rendered
                .dispatch
                .get(i)
                .map(|n| n.key_listeners.clone())
                .unwrap_or_default();
            for f in listeners {
                f(&event, DispatchPhase::Bubble, self, cx);
                if !cx.propagate_event {
                    return true;
                }
            }
        }
        let observers: Vec<_> = cx
            .keystroke_observers
            .iter()
            .map(|(_, f)| f.clone())
            .collect();
        let ev = KeystrokeEvent {
            keystroke: event.keystroke.clone(),
            action: None,
            context_stack: contexts,
        };
        for f in observers {
            f(&ev, self, cx);
        }
        // Typed text.
        let m = event.keystroke.modifiers;
        if !m.control && !m.platform && !self.default_prevented {
            if let Some(text) = event.keystroke.key_char.clone() {
                return self.input_text(&text, cx);
            }
        }
        false
    }

    pub(crate) fn dispatch_key_up(&mut self, event: KeyUpEvent, cx: &mut App) {
        let path = self.dispatch_path();
        cx.propagate_event = true;
        for &i in path.iter().rev() {
            let listeners: Vec<KeyListener> = self
                .rendered
                .dispatch
                .get(i)
                .map(|n| n.key_listeners.clone())
                .unwrap_or_default();
            for f in listeners {
                f(&event, DispatchPhase::Bubble, self, cx);
                if !cx.propagate_event {
                    return;
                }
            }
        }
    }

    pub(crate) fn dispatch_modifiers_changed(&mut self, modifiers: Modifiers, cx: &mut App) {
        if self.modifiers == modifiers {
            return;
        }
        self.modifiers = modifiers;
        let event = ModifiersChangedEvent {
            modifiers,
            capslock: Default::default(),
        };
        let path = self.dispatch_path();
        cx.propagate_event = true;
        for &i in path.iter().rev() {
            let listeners: Vec<KeyListener> = self
                .rendered
                .dispatch
                .get(i)
                .map(|n| n.key_listeners.clone())
                .unwrap_or_default();
            for f in listeners {
                f(&event, DispatchPhase::Bubble, self, cx);
            }
        }
        let listeners: Vec<MouseListener> = self.rendered.mouse_listeners.clone();
        for f in listeners.iter().rev() {
            f(&event, DispatchPhase::Bubble, self, cx);
        }
    }

    /// Sends typed text to the focused text input.
    pub(crate) fn input_text(&mut self, text: &str, cx: &mut App) -> bool {
        let Some((focus, mut handler)) = self.rendered.input_handler.take() else {
            return false;
        };
        let mut done = false;
        if self.focus == Some(focus) && handler.accepts_text_input(self, cx) {
            handler.replace_text_in_range(None, text, self, cx);
            done = true;
        }
        if self.rendered.input_handler.is_none() {
            self.rendered.input_handler = Some((focus, handler));
        }
        done
    }

    /// Marked (composing) text to the focused text input.
    pub(crate) fn input_marked_text(&mut self, text: &str, cx: &mut App) {
        let Some((focus, mut handler)) = self.rendered.input_handler.take() else {
            return;
        };
        if self.focus == Some(focus) {
            let len = text.encode_utf16().count();
            handler.replace_and_mark_text_in_range(None, text, Some(len..len), self, cx);
        }
        if self.rendered.input_handler.is_none() {
            self.rendered.input_handler = Some((focus, handler));
        }
    }

    pub fn handle_input(
        &mut self,
        focus_handle: &FocusHandle,
        handler: impl InputHandlerExt,
        _cx: &App,
    ) {
        if focus_handle.is_focused(self) {
            self.frame.input_handler = Some((focus_handle.id, handler.boxed()));
        }
    }

    // --- Mouse ---

    /// Recomputes which hitboxes the mouse is over; `true` if that changed.
    pub(crate) fn update_hover(&mut self) -> bool {
        let p = self.mouse_position;
        let mut hovered = HashSet::new();
        let mut for_scroll = HashSet::new();
        let mut blocked = false;
        for h in self.rendered.hitboxes.iter().rev() {
            if !h.contains(&p) {
                continue;
            }
            if !blocked {
                hovered.insert(h.id);
            }
            for_scroll.insert(h.id);
            match h.behavior {
                HitboxBehavior::Normal => {}
                HitboxBehavior::BlockMouse => break,
                HitboxBehavior::BlockMouseExceptScroll => blocked = true,
            }
        }
        let changed = hovered != self.hovered;
        self.hovered = hovered;
        self.hovered_for_scroll = for_scroll;
        changed
    }

    pub(crate) fn dispatch_mouse(&mut self, input: PlatformInput, cx: &mut App) {
        let position = match &input {
            PlatformInput::MouseDown(e) => e.position,
            PlatformInput::MouseUp(e) => e.position,
            PlatformInput::MouseMove(e) => e.position,
            PlatformInput::ScrollWheel(e) => e.position,
            PlatformInput::FileDrop(_, p) => *p,
            _ => self.mouse_position,
        };
        self.mouse_position = position;
        match &input {
            PlatformInput::MouseDown(e) => {
                self.modifiers = e.modifiers;
                self.pressed_button = Some(e.button);
            }
            PlatformInput::MouseUp(e) => {
                self.modifiers = e.modifiers;
                self.pressed_button = None;
            }
            PlatformInput::MouseMove(e) => self.modifiers = e.modifiers,
            PlatformInput::ScrollWheel(e) => self.modifiers = e.modifiers,
            _ => {}
        }
        if self.update_hover() {
            self.refresh();
        }
        let event: &dyn Any = match &input {
            PlatformInput::MouseDown(e) => e,
            PlatformInput::MouseUp(e) => e,
            PlatformInput::MouseMove(e) => e,
            PlatformInput::ScrollWheel(e) => e,
            PlatformInput::FileDrop(e, _) => e,
            _ => return,
        };
        let listeners: Vec<MouseListener> = self.rendered.mouse_listeners.clone();
        cx.propagate_event = true;
        for f in &listeners {
            f(event, DispatchPhase::Capture, self, cx);
            if !cx.propagate_event {
                break;
            }
        }
        if cx.propagate_event {
            for f in listeners.iter().rev() {
                f(event, DispatchPhase::Bubble, self, cx);
                if !cx.propagate_event {
                    break;
                }
            }
        }
        // A drag in progress follows the mouse; a release ends it.
        match &input {
            PlatformInput::MouseMove(_) if cx.active_drag.is_some() => self.refresh(),
            PlatformInput::MouseUp(_) if cx.active_drag.is_some() => {
                cx.active_drag = None;
                self.refresh();
            }
            _ => {}
        }
        if let PlatformInput::MouseUp(_) = &input {
            self.pending_drag = None;
        }
    }

    /// Calls `f` for every mouse event of type `E` this frame.
    pub fn on_mouse_event<E: 'static>(
        &mut self,
        f: impl Fn(&E, DispatchPhase, &mut Window, &mut App) + 'static,
    ) {
        self.frame
            .mouse_listeners
            .push(Rc::new(move |e: &dyn Any, phase, w, cx| {
                if let Some(e) = e.downcast_ref::<E>() {
                    f(e, phase, w, cx)
                }
            }));
    }

    /// Calls `f` for every key event of type `E` this frame, wherever the
    /// focus is.
    pub fn on_key_event<E: 'static>(
        &mut self,
        f: impl Fn(&E, DispatchPhase, &mut Window, &mut App) + 'static,
    ) {
        let node = self.scopes.last().map(|s| s.dispatch).unwrap_or(0);
        if let Some(n) = self.frame.dispatch.get_mut(node) {
            n.key_listeners
                .push(Rc::new(move |e: &dyn Any, phase, w, cx| {
                    if let Some(e) = e.downcast_ref::<E>() {
                        f(e, phase, w, cx)
                    }
                }));
        }
    }

    pub fn on_action(
        &mut self,
        action_type: TypeId,
        f: impl Fn(&dyn Any, DispatchPhase, &mut Window, &mut App) + 'static,
    ) {
        let node = self.scopes.last().map(|s| s.dispatch).unwrap_or(0);
        if let Some(n) = self.frame.dispatch.get_mut(node) {
            n.action_listeners.push((action_type, Rc::new(f)));
        }
    }

    pub fn insert_hitbox(&mut self, bounds: Bounds<Pixels>, behavior: HitboxBehavior) -> Hitbox {
        self.hitbox_counter += 1;
        let id = HitboxId(hash2(self.current_key(), self.hitbox_counter));
        let bounds = bounds + self.element_offset;
        let mask = self.content_masks.last().copied().unwrap_or(Bounds {
            origin: point(px(-1e6), px(-1e6)),
            size: size(px(2e6), px(2e6)),
        });
        let hitbox = Hitbox {
            id,
            bounds,
            content_mask: ContentMask { bounds: mask },
            behavior,
        };
        self.frame.hitboxes.push(hitbox.clone());
        hitbox
    }

    // --- Layout of custom elements ---

    pub fn request_layout(
        &mut self,
        style: Style,
        children: impl IntoIterator<Item = LayoutId>,
        _cx: &mut App,
    ) -> LayoutId {
        let key = hash2(self.current_key(), self.layout_nodes.len() as u64 + 1);
        self.layout_nodes.push(LayoutNode::Styled {
            style,
            children: children.into_iter().collect(),
            key,
        });
        LayoutId(self.layout_nodes.len() - 1)
    }

    /// A leaf sized by `measure` (called, as the element is built, with the
    /// width PrismSDK gave it last).
    pub fn request_measured_layout(
        &mut self,
        style: Style,
        measure: impl FnOnce(
            Size<Option<Pixels>>,
            Size<crate::style::AvailableSpace>,
            &mut Window,
            &mut App,
        ) -> Size<Pixels>
        + 'static,
    ) -> LayoutId {
        let key = hash2(self.current_key(), self.layout_nodes.len() as u64 + 1);
        self.layout_nodes.push(LayoutNode::Measured {
            style,
            measure: Box::new(measure),
            key,
        });
        LayoutId(self.layout_nodes.len() - 1)
    }

    /// Where a layout node of a custom element was laid out (window
    /// coordinates, as of the last layout).
    pub fn layout_bounds(&mut self, id: LayoutId) -> Bounds<Pixels> {
        let key = match self.layout_nodes.get(id.0) {
            Some(LayoutNode::Styled { key, .. })
            | Some(LayoutNode::Built(_, key))
            | Some(LayoutNode::Measured { key, .. }) => *key,
            _ => return Bounds::default(),
        };
        self.frame_of(key)
    }

    // --- Painting ---

    pub(crate) fn begin_paint(&mut self) {
        self.paint_stack.push(Vec::new());
    }
    pub(crate) fn end_paint(&mut self) -> Vec<PaintOp> {
        self.paint_stack.pop().unwrap_or_default()
    }
    fn push_op(&mut self, op: PaintOp) {
        if let Some(ops) = self.paint_stack.last_mut() {
            ops.push(op);
        }
    }

    pub fn paint_quad(&mut self, mut quad: PaintQuad) {
        quad.bounds = quad.bounds + self.element_offset;
        self.push_op(PaintOp::Quad(quad));
    }

    pub fn paint_path(
        &mut self,
        mut path: Path<Pixels>,
        color: impl Into<crate::color::Background>,
    ) {
        let off = self.element_offset;
        if off != Point::default() {
            path.offset(off);
        }
        self.push_op(PaintOp::Path(path, color.into()));
    }

    pub fn paint_image(
        &mut self,
        bounds: Bounds<Pixels>,
        corner_radii: crate::geometry::Corners<Pixels>,
        data: Arc<RenderImage>,
        _frame_index: usize,
        _grayscale: bool,
    ) -> Result<()> {
        let url = data.data_url().to_string();
        self.push_op(PaintOp::Image {
            bounds: bounds + self.element_offset,
            url,
            radius: corner_radii.top_left,
        });
        Ok(())
    }

    pub fn paint_svg(
        &mut self,
        bounds: Bounds<Pixels>,
        path: SharedString,
        _transformation: crate::geometry::TransformationMatrix,
        color: Hsla,
        cx: &App,
    ) -> Result<()> {
        let Some(bytes) = cx
            .asset_source
            .as_ref()
            .and_then(|a| a.load(&path).ok().flatten())
        else {
            return Ok(());
        };
        let scale = 2.;
        let url = cx
            .svg_renderer
            .tinted_png(
                &bytes,
                (bounds.size.width.0 * scale).ceil() as u32,
                (bounds.size.height.0 * scale).ceil() as u32,
                color,
            )
            .unwrap_or_default();
        self.push_op(PaintOp::Image {
            bounds: bounds + self.element_offset,
            url,
            radius: px(0.),
        });
        Ok(())
    }

    pub(crate) fn paint_text_run(&mut self, mut op: TextOp) {
        op.x += self.element_offset.x.0;
        op.baseline += self.element_offset.y.0;
        self.push_op(PaintOp::Text(op));
    }

    pub fn with_content_mask<R>(
        &mut self,
        mask: Option<ContentMask<Pixels>>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let Some(mask) = mask else {
            return f(self);
        };
        let b = mask.bounds + self.element_offset;
        let b = match self.content_masks.last() {
            Some(outer) => outer.intersect(&b),
            None => b,
        };
        self.content_masks.push(b);
        self.push_op(PaintOp::PushClip(b));
        let r = f(self);
        self.push_op(PaintOp::PopClip);
        self.content_masks.pop();
        r
    }

    pub fn content_mask(&self) -> ContentMask<Pixels> {
        ContentMask {
            bounds: self.content_masks.last().copied().unwrap_or(Bounds {
                origin: Point::default(),
                size: self.bounds.size,
            }),
        }
    }

    pub fn with_element_offset<R>(
        &mut self,
        offset: Point<Pixels>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let prev = self.element_offset;
        self.element_offset = prev + offset;
        let r = f(self);
        self.element_offset = prev;
        r
    }

    pub fn element_offset(&self) -> Point<Pixels> {
        self.element_offset
    }

    pub fn with_text_style<R>(
        &mut self,
        style: Option<TextStyleRefinement>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        match style {
            Some(s) => {
                self.text_styles.push(s);
                let r = f(self);
                self.text_styles.pop();
                r
            }
            None => f(self),
        }
    }

    // --- Frames of elements ---

    pub(crate) fn current_key(&self) -> u64 {
        self.scopes.last().map(|s| s.key).unwrap_or(0)
    }

    /// An element's last frame, in window coordinates (scrolling applied).
    /// Whether a size measured so far by the canvas or custom element being
    /// built (`AnyElement::layout_as_root`) was not known yet: PrismSDK lays
    /// elements out after they are built, so a new element is measured on
    /// the next frame. What is decided on such a measure is provisional.
    pub fn measures_pending(&self) -> bool {
        self.placing.last().is_some_and(|p| p.guessed())
    }

    pub(crate) fn frame_of(&self, key: u64) -> Bounds<Pixels> {
        let b = self.frames.borrow().get(&key).copied().unwrap_or_default();
        let scroll = self.scopes.last().map(|s| s.scroll).unwrap_or_default();
        Bounds {
            origin: b.origin - scroll,
            size: b.size,
        }
    }

    pub(crate) fn has_frame(&self, key: u64) -> bool {
        self.frames.borrow().contains_key(&key)
    }

    /// The listener for `entity`, like [`Context::listener`].
    pub fn listener_for<V: 'static, E: ?Sized>(
        &self,
        view: &Entity<V>,
        f: impl Fn(&mut V, &E, &mut Window, &mut Context<V>) + 'static,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        let view = view.downgrade();
        move |e: &E, window: &mut Window, cx: &mut App| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |v, cx| f(v, e, window, cx));
            }
        }
    }

    pub fn handler_for<V: 'static>(
        &self,
        view: &Entity<V>,
        f: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    ) -> impl Fn(&mut Window, &mut App) + 'static {
        let view = view.downgrade();
        move |window: &mut Window, cx: &mut App| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |v, cx| f(v, window, cx));
            }
        }
    }

    /// Replaces the root view.
    pub fn replace_root<V: Render>(
        &mut self,
        cx: &mut App,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) -> Entity<V> {
        let view = cx.new(|cx| build(self, cx));
        self.root = Some(AnyView::from(view.clone()));
        self.refresh();
        view
    }

    pub fn root<V: 'static>(&self) -> Option<Option<Entity<V>>> {
        self.root.clone().map(|r| r.downcast::<V>().ok())
    }

    pub(crate) fn build_tooltip(&mut self, _cx: &mut App) {}

    pub(crate) fn element_key_for(&self, id: Option<&ElementId>) -> u64 {
        let parent = self.current_key();
        match id {
            Some(id) => hash2(parent ^ 0x9E37_79B9_7F4A_7C15, id.hash64()),
            None => {
                let index = self.scopes.last().map(|s| s.child_index).unwrap_or(0);
                hash2(parent, index as u64)
            }
        }
    }
}

/// Input handlers an element can hand to the window.
pub trait InputHandlerExt {
    #[doc(hidden)]
    fn boxed(self) -> Box<dyn InputHandler>;
}

impl<V: EntityInputHandler> InputHandlerExt for ElementInputHandler<V> {
    fn boxed(self) -> Box<dyn InputHandler> {
        Box::new(self)
    }
}

pub(crate) fn hash2(a: u64, b: u64) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    a.hash(&mut h);
    b.hash(&mut h);
    h.finish()
}

impl VisualContext for Window {
    fn update_window_entity<T: 'static, R>(
        &mut self,
        _entity: &Entity<T>,
        _update: impl FnOnce(&mut T, &mut Window, &mut Context<T>) -> R,
    ) -> R {
        unreachable!("a window is not a context of its own")
    }
}

impl AppContext for Window {
    type Result<T> = T;
    fn new<T: 'static>(&mut self, _build: impl FnOnce(&mut Context<T>) -> T) -> Entity<T> {
        unreachable!("a window is not a context of its own")
    }
    fn update_entity<T: 'static, R>(
        &mut self,
        _handle: &Entity<T>,
        _update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> R {
        unreachable!("a window is not a context of its own")
    }
    fn read_entity<T: 'static, R>(
        &self,
        _handle: &Entity<T>,
        _read: impl FnOnce(&T, &App) -> R,
    ) -> R {
        unreachable!("a window is not a context of its own")
    }
    fn update_window<T, F>(&mut self, _window: AnyWindowHandle, _f: F) -> Result<T>
    where
        F: FnOnce(AnyView, &mut Window, &mut App) -> T,
    {
        unreachable!("a window is not a context of its own")
    }
    fn background_spawn<R>(
        &self,
        future: impl std::future::Future<Output = R> + Send + 'static,
    ) -> crate::executor::Task<R>
    where
        R: Send + 'static,
    {
        crate::executor::BackgroundExecutor::new().spawn(future)
    }
}

#[allow(unused)]
fn _assert_weak(_: Weak<()>) {}

/// Returned by [`Window::draw`], as GPUI's is: the frame needs no arena here.
#[must_use]
pub struct ArenaClearNeeded;

impl ArenaClearNeeded {
    pub fn clear(self) {}
}

/// `PRISM_BRIDGE_DEBUG` set: the bridge logs how it dispatches keys.
pub(crate) fn debug_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("PRISM_BRIDGE_DEBUG").is_some())
}
