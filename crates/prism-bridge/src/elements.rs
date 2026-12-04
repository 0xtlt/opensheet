//! Elements: views (`Render`), components (`RenderOnce`), `div` and its
//! interactivity, text, SVG icons, images, canvases, and the layers drawn
//! over the window (`deferred`, `anchored`). Each one builds a PrismSDK
//! element; the mouse and keyboard handlers it declares are registered with
//! the window, which hit-tests them against the frames PrismSDK laid out.

use crate::action::{Action, KeyContext};
use crate::app::{AnyEntity, App, Context, Entity, EntityId};
use crate::events::{
    ClickEvent, DispatchPhase, DragMoveEvent, KeyDownEvent, KeyUpEvent, ModifiersChangedEvent,
    MouseButton, MouseClickEvent, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ScrollWheelEvent,
};
use crate::geometry::{Bounds, Corner, Pixels, Point, Size, point, px, size};
use crate::paint::{Image, PaintOp, RenderImage};
use crate::shared::{ElementId, GlobalElementId, InspectorElementId, SharedString};
use crate::style::{StyleRefinement, Styled, TextStyleRefinement};
use crate::window::{
    FocusHandle, Hitbox, HitboxBehavior, HitboxId, LayoutId, LayoutNode, Overlay, Scope, Window,
    hash2,
};
use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Traits

/// A stateful view.
pub trait Render: 'static + Sized {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement;
}

/// A component, rendered once into elements.
pub trait RenderOnce: 'static {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement;
}

/// What can become an element.
pub trait IntoElement: Sized {
    type Element: Element;
    fn into_element(self) -> Self::Element;
    fn into_any_element(self) -> AnyElement {
        AnyElement::new(self.into_element())
    }
}

/// An element: laid out, prepainted and painted. Custom elements implement
/// the three phases; the bridge lays their nodes out with PrismSDK and
/// paints with the bounds it reported last.
pub trait Element: 'static + IntoElement {
    type RequestLayoutState: 'static;
    type PrepaintState: 'static;

    fn id(&self) -> Option<ElementId>;
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>>;
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState);
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState;
    #[allow(clippy::too_many_arguments)]
    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    );

    /// Builds the PrismSDK element (the bridge's own elements override it).
    #[doc(hidden)]
    fn build(&mut self, window: &mut Window, cx: &mut App) -> prism::Element {
        build_custom(self, window, cx)
    }
}

/// Lays a custom element out (its `request_layout` nodes become PrismSDK
/// containers) and paints it into a vector drawing over them.
fn build_custom<E: Element + ?Sized>(
    element: &mut E,
    window: &mut Window,
    cx: &mut App,
) -> prism::Element {
    let key = window.current_key();
    let global_id = element.id().map(|id| GlobalElementId(vec![id]));
    let first_node = window.layout_nodes.len();
    let (layout_id, mut request_state) =
        element.request_layout(global_id.as_ref(), None, window, cx);
    let bounds = window.frame_of(key);
    begin_placing(window, key, bounds.origin);
    let mut prepaint_state = element.prepaint(
        global_id.as_ref(),
        None,
        bounds,
        &mut request_state,
        window,
        cx,
    );
    window.begin_paint();
    element.paint(
        global_id.as_ref(),
        None,
        bounds,
        &mut request_state,
        &mut prepaint_state,
        window,
        cx,
    );
    let ops = window.end_paint();
    let placed = end_placing(window);
    let node = take_layout(window, cx, layout_id, Some(key));
    window.layout_nodes.truncate(first_node);
    let mut n = into_node(node);
    n.children.extend(placed);
    if !ops.is_empty() && bounds.size.width.0 > 0. {
        n.children.push(drawing_layer(&ops, bounds));
    }
    track_frame(&mut n, key, window);
    prism::Element::Node(n)
}

/// A custom element's layout node (and its children) as a PrismSDK
/// element; the root one keeps the element's own key.
fn take_layout(
    window: &mut Window,
    cx: &mut App,
    id: LayoutId,
    root_key: Option<u64>,
) -> prism::Element {
    let node = std::mem::replace(&mut window.layout_nodes[id.0], LayoutNode::Taken);
    match node {
        LayoutNode::Styled {
            style,
            children,
            key,
        } => {
            let refinement = StyleRefinement::from(style);
            let mut n = into_node(prism::div());
            n.style = refinement.to_prism();
            for c in children {
                n.children.push(take_layout(window, cx, c, None));
            }
            if root_key.is_none() {
                track_frame(&mut n, key, window);
            }
            prism::Element::Node(n)
        }
        LayoutNode::Built(e, _) => e,
        LayoutNode::Measured {
            mut style,
            measure,
            key,
        } => {
            let own = root_key.unwrap_or(key);
            let width = window.frames.borrow().get(&own).map(|b| b.size.width);
            let known = Size {
                width,
                height: None,
            };
            let available = Size {
                width: width
                    .map(crate::style::AvailableSpace::Definite)
                    .unwrap_or(crate::style::AvailableSpace::MaxContent),
                height: crate::style::AvailableSpace::MaxContent,
            };
            let measured = measure(known, available, window, cx);
            if matches!(style.size.height, crate::style::Length::Auto) {
                style.size.height = crate::style::Length::Definite(measured.height.into());
            }
            if width.is_none() && matches!(style.size.width, crate::style::Length::Auto) {
                style.min_size.width = crate::style::Length::Definite(measured.width.into());
            }
            let mut n = into_node(prism::div());
            n.style = StyleRefinement::from(style).to_prism();
            if root_key.is_none() {
                track_frame(&mut n, key, window);
            }
            prism::Element::Node(n)
        }
        LayoutNode::Taken => prism::Element::Empty,
    }
}

pub(crate) fn into_node(e: impl prism::IntoElement) -> Box<prism::VNode> {
    match e.into_element() {
        prism::Element::Node(n) => n,
        other => {
            let mut n = match prism::IntoElement::into_element(prism::div()) {
                prism::Element::Node(n) => n,
                _ => unreachable!(),
            };
            n.children.push(other);
            n
        }
    }
}

/// A vector drawing of paint operations over a node of `frame`.
pub(crate) fn drawing_layer(ops: &[PaintOp], frame: Bounds<Pixels>) -> prism::Element {
    let drawing = crate::paint::to_drawing(ops, frame);
    let mut n = into_node(prism::shape());
    n.text = drawing.encode();
    n.style.position = prism::Position::Absolute;
    n.style.inset = prism::Inset {
        top: prism::Length::Px(0.),
        left: prism::Length::Px(0.),
        right: prism::Length::Px(0.),
        bottom: prism::Length::Px(0.),
    };
    n.style.width = prism::Length::Auto;
    n.style.hit_test = false;
    n.style.flex_shrink = 0.;
    prism::Element::Node(n)
}

/// Keeps a node's frame in the window as PrismSDK lays it out (and
/// renders again when it moved).
pub(crate) fn track_frame(n: &mut prism::VNode, key: u64, window: &mut Window) {
    window.frame.seen_keys.insert(key);
    n.key = Some(format!("k{key:x}"));
    let frames = window.frames.clone();
    n.on_layout = Some(Rc::new(
        move |e: &prism::LayoutEvent, papp: &mut prism::App| {
            let b = Bounds {
                origin: point(px(e.frame.x), px(e.frame.y)),
                size: size(px(e.frame.width), px(e.frame.height)),
            };
            let changed = frames.borrow_mut().insert(key, b) != Some(b);
            if changed {
                crate::host::frames_changed(papp);
            }
        },
    ));
}

/// Builds a child element in its own scope (its key, its child index).
pub(crate) fn build_child(
    element: &mut AnyElement,
    index: usize,
    window: &mut Window,
    cx: &mut App,
) -> prism::Element {
    if let Some(s) = window.scopes.last_mut() {
        s.child_index = index;
    }
    let id = element.0.element_id();
    let key = window.element_key_for(id.as_ref());
    let parent = window.scopes.last().copied().unwrap_or(Scope {
        key: 0,
        scroll: Point::default(),
        clip: None,
        dispatch: 0,
        child_index: 0,
    });
    window.scopes.push(Scope {
        key,
        child_index: 0,
        ..parent
    });
    let built = element.0.build_erased(window, cx);
    window.scopes.pop();
    built
}

// ---------------------------------------------------------------------------
// AnyElement

pub(crate) trait ErasedElement {
    fn build_erased(&mut self, window: &mut Window, cx: &mut App) -> prism::Element;
    fn element_id(&self) -> Option<ElementId>;
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

impl<E: Element> ErasedElement for E {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn build_erased(&mut self, window: &mut Window, cx: &mut App) -> prism::Element {
        self.build(window, cx)
    }
    fn element_id(&self) -> Option<ElementId> {
        self.id()
    }
}

/// An element of any type.
pub struct AnyElement(pub(crate) Box<dyn ErasedElement>, pub(crate) Option<u64>);

/// The elements a canvas or a custom element places itself: each is built
/// once measured (`layout_as_root`), under a key of its own, and laid out by
/// PrismSDK where `prepaint_at` puts it. Its size is the one PrismSDK gave
/// it on the last frame (a frame late, as every measure of the bridge).
pub(crate) struct Placing {
    key: u64,
    origin: Point<Pixels>,
    seq: u64,
    /// A measure had no size yet (it is laid out for the next frame).
    guessed: bool,
    built: HashMap<u64, prism::Element>,
    placed: Vec<prism::Element>,
}

/// The sizes of the elements measured on their own. An element is built
/// under a key that depends on the order of the measures; its size, once
/// PrismSDK laid it out, is kept under a hash of what it shows, so that a
/// measure finds it again whatever order the elements come in.
#[derive(Default)]
pub(crate) struct Measures {
    pub(crate) frame: u64,
    /// Key → (content, frame it was built in).
    pending: HashMap<u64, (u64, u64)>,
    sizes: HashMap<u64, Size<Pixels>>,
}

impl Measures {
    /// Files the sizes PrismSDK gave the elements of the frames before.
    fn settle(&mut self, frames: &HashMap<u64, Bounds<Pixels>>) {
        let frame = self.frame;
        let sizes = &mut self.sizes;
        self.pending.retain(|key, (content, built)| {
            if *built >= frame {
                return true;
            }
            if let Some(b) = frames.get(key) {
                sizes.insert(*content, b.size);
            }
            false
        });
        if self.sizes.len() > 8192 {
            self.sizes.clear();
        }
    }
}

/// A hash of what an element shows (its nodes, their styles and texts),
/// without its keys and handlers.
fn content_hash(element: &prism::Element) -> u64 {
    use std::hash::{Hash, Hasher};
    fn walk(e: &prism::Element, h: &mut std::collections::hash_map::DefaultHasher) {
        match e {
            prism::Element::Node(n) => {
                1u8.hash(h);
                n.kind.hash(h);
                format!("{:?}", n.style).hash(h);
                n.text.hash(h);
                n.placeholder.hash(h);
                n.icon.hash(h);
                n.value.map(f64::to_bits).hash(h);
                n.config.hash(h);
                n.children.len().hash(h);
                for c in &n.children {
                    walk(c, h);
                }
            }
            prism::Element::Fragment(children) => {
                2u8.hash(h);
                for c in children {
                    walk(c, h);
                }
            }
            prism::Element::Entity(_) => 3u8.hash(h),
            prism::Element::Lazy(_) => 4u8.hash(h),
            prism::Element::Empty => 5u8.hash(h),
        }
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    walk(element, &mut h);
    h.finish()
}

/// Starts placing elements inside the element of `key`, laid out at `origin`.
pub(crate) fn begin_placing(window: &mut Window, key: u64, origin: Point<Pixels>) {
    window.placing.push(Placing {
        key,
        origin,
        seq: 0,
        guessed: false,
        built: HashMap::new(),
        placed: Vec::new(),
    });
}

/// Ends placing: the elements placed, positioned, and those only measured,
/// laid out out of sight so that their size is known on the next frame.
pub(crate) fn end_placing(window: &mut Window) -> Vec<prism::Element> {
    let Some(placing) = window.placing.pop() else {
        return Vec::new();
    };
    let mut out = placing.placed;
    let mut hidden: Vec<(u64, prism::Element)> = placing.built.into_iter().collect();
    hidden.sort_by_key(|(key, _)| *key);
    for (_, element) in hidden {
        out.push(position_at(element, point(px(-100_000.), px(0.)), false));
    }
    out
}

/// An element taken out of the flow, at `at` in its parent.
fn position_at(element: prism::Element, at: Point<Pixels>, hit: bool) -> prism::Element {
    let mut n = into_node(element);
    n.style.position = prism::Position::Absolute;
    n.style.inset = prism::Inset {
        top: prism::Length::Px(at.y.0),
        left: prism::Length::Px(at.x.0),
        right: prism::Length::Auto,
        bottom: prism::Length::Auto,
    };
    n.style.flex_shrink = 0.;
    if !hit {
        n.style.hit_test = false;
    }
    prism::Element::Node(n)
}

/// Builds an element under `key`.
fn build_keyed(
    element: &mut AnyElement,
    key: u64,
    window: &mut Window,
    cx: &mut App,
) -> prism::Element {
    let parent = window.scopes.last().copied().unwrap_or(Scope {
        key: 0,
        scroll: Point::default(),
        clip: None,
        dispatch: 0,
        child_index: 0,
    });
    window.scopes.push(Scope {
        key,
        child_index: 0,
        ..parent
    });
    let built = element.0.build_erased(window, cx);
    window.scopes.pop();
    built
}

impl AnyElement {
    pub fn new<E: Element>(element: E) -> Self {
        AnyElement(Box::new(element), None)
    }
    /// The element inside, when it is of type `T`.
    pub fn downcast_mut<T: Element>(&mut self) -> Option<&mut T> {
        self.0.as_any_mut().downcast_mut::<T>()
    }
    /// Lays this element out as a node of a custom element.
    pub fn request_layout(&mut self, window: &mut Window, cx: &mut App) -> LayoutId {
        let index = window.layout_nodes.len();
        let built = build_child(self, 1000 + index, window, cx);
        let key = window.current_key();
        window
            .layout_nodes
            .push(LayoutNode::Built(built, hash2(key, 1000 + index as u64)));
        LayoutId(window.layout_nodes.len() - 1)
    }
    /// Already placed by PrismSDK.
    pub fn prepaint(&mut self, _window: &mut Window, _cx: &mut App) -> Option<()> {
        None
    }
    pub fn paint(&mut self, _window: &mut Window, _cx: &mut App) {}
    /// Places the element at `origin` (in the window) inside the canvas or
    /// custom element being built.
    pub fn prepaint_at(
        &mut self,
        origin: Point<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<()> {
        if window.placing.is_empty() {
            return None;
        }
        let key = match self.1 {
            Some(key) => key,
            None => {
                self.layout_as_root(
                    size(
                        crate::style::AvailableSpace::MinContent,
                        crate::style::AvailableSpace::MinContent,
                    ),
                    window,
                    cx,
                );
                self.1?
            }
        };
        let placing = window.placing.last_mut()?;
        let built = placing.built.remove(&key)?;
        let at = point(origin.x - placing.origin.x, origin.y - placing.origin.y);
        placing.placed.push(position_at(built, at, true));
        None
    }
    /// Builds the element on its own and gives the size PrismSDK laid it
    /// out at on the last frame.
    pub fn layout_as_root(
        &mut self,
        _available: Size<crate::style::AvailableSpace>,
        window: &mut Window,
        cx: &mut App,
    ) -> Size<Pixels> {
        let Some(placing) = window.placing.last_mut() else {
            let key = window.current_key();
            let _ = build_child(self, 2000, window, cx);
            return window.frame_of(hash2(key, 2000)).size;
        };
        placing.seq += 1;
        let key = hash2(placing.key ^ 0x5A5A_1234_ABCD_0001, placing.seq);
        {
            let frames = window.frames.clone();
            window.measures.settle(&frames.borrow());
        }
        let mut built = build_keyed(self, key, window, cx);
        let content = hash2(placing_key_of(window), content_hash(&built));
        let frame = window.measures.frame;
        window.measures.pending.insert(key, (content, frame));
        // Its size is read back on the next frame.
        if let prism::Element::Node(n) = &mut built {
            if n.on_layout.is_none() {
                track_frame(n, key, window);
            }
        }
        if let Some(placing) = window.placing.last_mut() {
            placing.built.insert(key, built);
        }
        self.1 = Some(key);
        match window.measures.sizes.get(&content).copied() {
            Some(size) => size,
            None => {
                if let Some(placing) = window.placing.last_mut() {
                    placing.guessed = true;
                }
                Size::default()
            }
        }
    }
    pub fn prepaint_as_root(
        &mut self,
        _origin: Point<Pixels>,
        _available: Size<crate::style::AvailableSpace>,
        _window: &mut Window,
        _cx: &mut App,
    ) {
    }
}

impl IntoElement for AnyElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
    fn into_any_element(self) -> AnyElement {
        self
    }
}

impl Element for AnyElement {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        self.0.element_id()
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (AnyElement::request_layout(self, window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
    fn build(&mut self, window: &mut Window, cx: &mut App) -> prism::Element {
        self.0.build_erased(window, cx)
    }
}

/// Implements `Element` for a bridge element that builds itself.
macro_rules! builtin_element {
    ($ty:ty $(, $($gen:tt)*)?) => {
        impl$(<$($gen)*>)? Element for $ty {
            type RequestLayoutState = ();
            type PrepaintState = ();
            fn id(&self) -> Option<ElementId> {
                self.element_id()
            }
            fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
                None
            }
            fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
                let built = self.build_self(window, cx);
                let key = window.current_key();
                window.layout_nodes.push(LayoutNode::Built(built, key));
                (LayoutId(window.layout_nodes.len() - 1), ())
            }
            fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut Window, _: &mut App) {}
            fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), _: &mut Window, _: &mut App) {}
            fn build(&mut self, window: &mut Window, cx: &mut App) -> prism::Element {
                self.build_self(window, cx)
            }
        }
        impl$(<$($gen)*>)? IntoElement for $ty {
            type Element = Self;
            fn into_element(self) -> Self {
                self
            }
        }
    };
}

// ---------------------------------------------------------------------------
// Views

impl std::fmt::Debug for AnyView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AnyView({})", self.entity.entity_id())
    }
}

/// A view of any type.
#[derive(Clone)]
pub struct AnyView {
    entity: AnyEntity,
    render: fn(&AnyEntity, &mut Window, &mut App) -> AnyElement,
}

fn render_view<V: Render>(entity: &AnyEntity, window: &mut Window, cx: &mut App) -> AnyElement {
    let Ok(view) = entity.clone().downcast::<V>() else {
        unreachable!("view type")
    };
    view.update(cx, |v, cx| v.render(window, cx).into_any_element())
}

impl<V: Render> From<Entity<V>> for AnyView {
    fn from(view: Entity<V>) -> Self {
        AnyView {
            entity: view.into_any(),
            render: render_view::<V>,
        }
    }
}

impl AnyView {
    pub fn entity_id(&self) -> EntityId {
        self.entity.entity_id()
    }
    pub fn entity_type(&self) -> TypeId {
        self.entity.entity_type()
    }
    pub fn downcast<T: 'static>(self) -> Result<Entity<T>, AnyView> {
        let render = self.render;
        self.entity
            .downcast::<T>()
            .map_err(|entity| AnyView { entity, render })
    }
    /// GPUI caches views between frames; the bridge renders them each
    /// frame and PrismSDK reuses what did not change.
    pub fn cached(self, _style: StyleRefinement) -> Self {
        self
    }
    pub(crate) fn render_element(&self, window: &mut Window, cx: &mut App) -> AnyElement {
        (self.render)(&self.entity, window, cx)
    }
    fn element_id(&self) -> Option<ElementId> {
        Some(ElementId::Integer(self.entity.entity_id().as_u64()))
    }
    fn build_self(&mut self, window: &mut Window, cx: &mut App) -> prism::Element {
        let mut element = self.render_element(window, cx);
        build_child(&mut element, 0, window, cx)
    }
}

builtin_element!(AnyView);

impl<V: Render> IntoElement for Entity<V> {
    type Element = AnyView;
    fn into_element(self) -> AnyView {
        AnyView::from(self)
    }
}

/// A `RenderOnce` component as an element.
pub struct Component<C> {
    component: Option<C>,
}

impl<C: RenderOnce> Component<C> {
    pub fn new(component: C) -> Self {
        Component {
            component: Some(component),
        }
    }
    fn element_id(&self) -> Option<ElementId> {
        None
    }
    fn build_self(&mut self, window: &mut Window, cx: &mut App) -> prism::Element {
        let Some(c) = self.component.take() else {
            return prism::Element::Empty;
        };
        let mut element = c.render(window, cx).into_any_element();
        build_child(&mut element, 0, window, cx)
    }
}

builtin_element!(Component<C>, C: RenderOnce);

// ---------------------------------------------------------------------------
// Builders

/// GPUI's conditional builders.
pub trait FluentBuilder {
    fn map<U>(self, f: impl FnOnce(Self) -> U) -> U
    where
        Self: Sized,
    {
        f(self)
    }
    fn when(self, condition: bool, then: impl FnOnce(Self) -> Self) -> Self
    where
        Self: Sized,
    {
        if condition { then(self) } else { self }
    }
    fn when_else(
        self,
        condition: bool,
        then: impl FnOnce(Self) -> Self,
        else_fn: impl FnOnce(Self) -> Self,
    ) -> Self
    where
        Self: Sized,
    {
        if condition { then(self) } else { else_fn(self) }
    }
    fn when_some<T>(self, option: Option<T>, then: impl FnOnce(Self, T) -> Self) -> Self
    where
        Self: Sized,
    {
        match option {
            Some(v) => then(self, v),
            None => self,
        }
    }
    fn when_none<T>(self, option: &Option<T>, then: impl FnOnce(Self) -> Self) -> Self
    where
        Self: Sized,
    {
        if option.is_none() { then(self) } else { self }
    }
}

impl<T: IntoElement> FluentBuilder for T {}

/// Elements with children.
pub trait ParentElement {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>);
    fn child(mut self, child: impl IntoElement) -> Self
    where
        Self: Sized,
    {
        self.extend(std::iter::once(child.into_any_element()));
        self
    }
    fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self
    where
        Self: Sized,
    {
        self.extend(children.into_iter().map(|c| c.into_any_element()));
        self
    }
}

// ---------------------------------------------------------------------------
// Text

/// A string as an element.
pub struct TextNode {
    text: SharedString,
}

impl TextNode {
    fn element_id(&self) -> Option<ElementId> {
        None
    }
    fn build_self(&mut self, window: &mut Window, _cx: &mut App) -> prism::Element {
        let style = window.text_style();
        let mut n = into_node(prism::text(self.text.to_string()));
        style.apply_to(&mut n.style);
        n.style.flex_shrink = 1.;
        prism::Element::Node(n)
    }
}

builtin_element!(TextNode);

impl IntoElement for &'static str {
    type Element = TextNode;
    fn into_element(self) -> TextNode {
        TextNode { text: self.into() }
    }
}
impl IntoElement for String {
    type Element = TextNode;
    fn into_element(self) -> TextNode {
        TextNode { text: self.into() }
    }
}
impl IntoElement for SharedString {
    type Element = TextNode;
    fn into_element(self) -> TextNode {
        TextNode { text: self }
    }
}
impl IntoElement for std::borrow::Cow<'static, str> {
    type Element = TextNode;
    fn into_element(self) -> TextNode {
        TextNode {
            text: self.to_string().into(),
        }
    }
}

/// An absent element.
pub struct Empty;

impl Empty {
    fn element_id(&self) -> Option<ElementId> {
        None
    }
    fn build_self(&mut self, _window: &mut Window, _cx: &mut App) -> prism::Element {
        prism::Element::Empty
    }
}

builtin_element!(Empty);

impl<T: IntoElement> IntoElement for Option<T> {
    type Element = AnyElement;
    fn into_element(self) -> AnyElement {
        match self {
            Some(e) => e.into_any_element(),
            None => AnyElement::new(Empty),
        }
    }
}

/// Text in several styles (`TextRun`s or highlights).
pub struct StyledText {
    text: SharedString,
    runs: Option<Vec<crate::text::TextRun>>,
    highlights: Vec<(std::ops::Range<usize>, crate::style::HighlightStyle)>,
}

impl StyledText {
    pub fn new(text: impl Into<SharedString>) -> Self {
        StyledText {
            text: text.into(),
            runs: None,
            highlights: Vec::new(),
        }
    }
    pub fn with_runs(mut self, runs: Vec<crate::text::TextRun>) -> Self {
        self.runs = Some(runs);
        self
    }
    pub fn with_highlights(
        mut self,
        highlights: impl IntoIterator<Item = (std::ops::Range<usize>, crate::style::HighlightStyle)>,
    ) -> Self {
        self.highlights = highlights.into_iter().collect();
        self
    }
    pub fn with_default_highlights(
        mut self,
        _default_style: &crate::style::TextStyle,
        highlights: impl IntoIterator<Item = (std::ops::Range<usize>, crate::style::HighlightStyle)>,
    ) -> Self {
        self.highlights = highlights.into_iter().collect();
        self
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    fn element_id(&self) -> Option<ElementId> {
        None
    }
    fn build_self(&mut self, window: &mut Window, _cx: &mut App) -> prism::Element {
        let style = window.text_style();
        let text = self.text.to_string();
        let mut spans = Vec::new();
        if let Some(runs) = &self.runs {
            let mut at = 0;
            for run in runs {
                let end = (at + run.len).min(text.len());
                if let Some(slice) = text.get(at..end) {
                    let mut s = prism::span(slice).text_color(run.color.to_prism());
                    if run.font.weight.0 >= 600. {
                        s = s.bold();
                    }
                    if run.font.style != crate::style::FontStyle::Normal {
                        s = s.italic();
                    }
                    if run.underline.is_some() {
                        s = s.underline();
                    }
                    if run.strikethrough.is_some() {
                        s = s.strikethrough();
                    }
                    spans.push(s);
                }
                at = end;
            }
            if at < text.len() {
                spans.push(prism::span(&text[at..]));
            }
        } else if !self.highlights.is_empty() {
            let mut at = 0;
            let mut hl = self.highlights.clone();
            hl.sort_by_key(|(r, _)| r.start);
            for (range, h) in hl {
                let start = range.start.clamp(at, text.len());
                let end = range.end.clamp(start, text.len());
                if start > at {
                    if let Some(s) = text.get(at..start) {
                        spans.push(prism::span(s));
                    }
                }
                if let Some(slice) = text.get(start..end) {
                    let mut s = prism::span(slice);
                    if let Some(c) = h.color {
                        s = s.text_color(c.to_prism());
                    }
                    if h.font_weight.is_some_and(|w| w.0 >= 600.) {
                        s = s.bold();
                    }
                    if h.font_style
                        .is_some_and(|f| f != crate::style::FontStyle::Normal)
                    {
                        s = s.italic();
                    }
                    if h.underline.is_some() {
                        s = s.underline();
                    }
                    if h.strikethrough.is_some() {
                        s = s.strikethrough();
                    }
                    spans.push(s);
                }
                at = end;
            }
            if at < text.len() {
                spans.push(prism::span(&text[at..]));
            }
        }
        let mut n = if spans.is_empty() {
            into_node(prism::text(text))
        } else {
            into_node(prism::rich_text(spans))
        };
        style.apply_to(&mut n.style);
        prism::Element::Node(n)
    }
}

builtin_element!(StyledText);

// ---------------------------------------------------------------------------
// Interactivity

type MouseHandler<E> = Rc<dyn Fn(&E, &mut Window, &mut App)>;
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type ActionHandler = Rc<dyn Fn(&dyn Any, DispatchPhase, &mut Window, &mut App)>;
type KeyHandler = Rc<dyn Fn(&dyn Any, DispatchPhase, &mut Window, &mut App)>;
type TooltipBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyView>;
type DragOverStyle =
    Rc<dyn Fn(StyleRefinement, &dyn Any, &mut Window, &mut App) -> StyleRefinement>;

/// A drag in progress.
#[derive(Clone)]
pub struct ActiveDrag {
    pub value: Rc<dyn Any>,
    pub view: AnyView,
    pub cursor_offset: Point<Pixels>,
    pub(crate) type_id: TypeId,
}

/// What an element does with the mouse and keyboard, and its states.
#[derive(Default)]
pub struct Interactivity {
    pub element_id: Option<ElementId>,
    pub base_style: Box<StyleRefinement>,
    pub(crate) key_context: Option<KeyContext>,
    pub(crate) focus_handle: Option<FocusHandle>,
    pub(crate) tab_index: Option<isize>,
    pub(crate) tab_stop: Option<bool>,
    pub(crate) scroll_handle: Option<ScrollHandle>,
    pub(crate) focus_style: Option<Box<StyleRefinement>>,
    pub(crate) in_focus_style: Option<Box<StyleRefinement>>,
    pub(crate) focus_visible_style: Option<Box<StyleRefinement>>,
    pub(crate) hover_style: Option<Box<StyleRefinement>>,
    pub(crate) group_hover_style: Option<(SharedString, Box<StyleRefinement>)>,
    pub(crate) active_style: Option<Box<StyleRefinement>>,
    pub(crate) group_active_style: Option<(SharedString, Box<StyleRefinement>)>,
    pub(crate) drag_over_styles: Vec<(TypeId, DragOverStyle)>,
    pub(crate) group: Option<SharedString>,
    pub(crate) mouse_listeners:
        Vec<Rc<dyn Fn(&dyn Any, DispatchPhase, &Hitbox, &mut Window, &mut App)>>,
    pub(crate) click_listeners: Vec<ClickHandler>,
    pub(crate) aux_click_listeners: Vec<ClickHandler>,
    pub(crate) drag: Option<(
        Rc<dyn Any>,
        TypeId,
        Rc<dyn Fn(&dyn Any, Point<Pixels>, &mut Window, &mut App) -> AnyView>,
    )>,
    pub(crate) drop_listeners: Vec<(TypeId, Rc<dyn Fn(&dyn Any, &mut Window, &mut App)>)>,
    pub(crate) can_drop: Option<Rc<dyn Fn(&dyn Any, &mut Window, &mut App) -> bool>>,
    pub(crate) hover_listener: Option<Rc<dyn Fn(&bool, &mut Window, &mut App)>>,
    pub(crate) tooltip: Option<TooltipBuilder>,
    pub(crate) action_listeners: Vec<(TypeId, ActionHandler)>,
    pub(crate) key_listeners: Vec<KeyHandler>,
    pub(crate) occlude: Option<HitboxBehavior>,
    pub(crate) debug_selector: Option<String>,
    pub(crate) window_control: bool,
}

impl Interactivity {
    fn needs_hitbox(&self) -> bool {
        !self.mouse_listeners.is_empty()
            || !self.click_listeners.is_empty()
            || !self.aux_click_listeners.is_empty()
            || self.drag.is_some()
            || !self.drop_listeners.is_empty()
            || !self.drag_over_styles.is_empty()
            || self.hover_listener.is_some()
            || self.tooltip.is_some()
            || self.occlude.is_some()
            || self.group.is_some()
            || self.base_style.mouse_cursor.is_some()
            || self.focus_handle.is_some()
            || self.scroll_handle.is_some()
            || self.base_style.scrolls().is_some()
    }

    fn on_mouse<E: 'static>(
        &mut self,
        f: impl Fn(&E, DispatchPhase, &Hitbox, &mut Window, &mut App) + 'static,
    ) {
        self.mouse_listeners.push(Rc::new(
            move |e: &dyn Any, phase, hitbox: &Hitbox, w: &mut Window, cx: &mut App| {
                if let Some(e) = e.downcast_ref::<E>() {
                    f(e, phase, hitbox, w, cx)
                }
            },
        ));
    }
}

/// Elements with an [`Interactivity`].
pub trait InteractiveElement: Sized {
    fn interactivity(&mut self) -> &mut Interactivity;

    fn id(mut self, id: impl Into<ElementId>) -> Stateful<Self> {
        self.interactivity().element_id = Some(id.into());
        Stateful { element: self }
    }
    fn track_focus(mut self, focus_handle: &FocusHandle) -> Self {
        self.interactivity().focus_handle = Some(focus_handle.clone());
        self
    }
    fn key_context<C, E>(mut self, key_context: C) -> Self
    where
        C: TryInto<KeyContext, Error = E>,
        E: std::fmt::Debug,
    {
        if let Ok(c) = key_context.try_into() {
            self.interactivity().key_context = Some(c);
        }
        self
    }
    fn hover(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.interactivity().hover_style = Some(Box::new(style(StyleRefinement::default())));
        self
    }
    fn group_hover(
        mut self,
        group_name: impl Into<SharedString>,
        style: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        self.interactivity().group_hover_style = Some((
            group_name.into(),
            Box::new(style(StyleRefinement::default())),
        ));
        self
    }
    fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.interactivity().group = Some(group.into());
        self
    }
    fn focus(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.interactivity().focus_style = Some(Box::new(style(StyleRefinement::default())));
        self
    }
    fn in_focus(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.interactivity().in_focus_style = Some(Box::new(style(StyleRefinement::default())));
        self
    }
    fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.interactivity().focus_visible_style =
            Some(Box::new(style(StyleRefinement::default())));
        self
    }
    fn debug_selector(mut self, f: impl FnOnce() -> String) -> Self {
        self.interactivity().debug_selector = Some(f());
        self
    }
    fn occlude(mut self) -> Self {
        self.interactivity().occlude = Some(HitboxBehavior::BlockMouse);
        self
    }
    fn block_mouse_except_scroll(mut self) -> Self {
        self.interactivity().occlude = Some(HitboxBehavior::BlockMouseExceptScroll);
        self
    }
    fn tab_index(mut self, index: isize) -> Self {
        self.interactivity().tab_index = Some(index);
        self
    }
    fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.interactivity().tab_stop = Some(tab_stop);
        self
    }
    fn window_control_area(mut self, _area: crate::platform::WindowControlArea) -> Self {
        self.interactivity().window_control = true;
        self
    }

    fn on_mouse_down(
        mut self,
        button: MouseButton,
        listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .on_mouse::<MouseDownEvent>(move |e, phase, hitbox, w, cx| {
                if phase == DispatchPhase::Bubble && e.button == button && hitbox.is_hovered(w) {
                    listener(e, w, cx)
                }
            });
        self
    }
    fn on_any_mouse_down(
        mut self,
        listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .on_mouse::<MouseDownEvent>(move |e, phase, hitbox, w, cx| {
                if phase == DispatchPhase::Bubble && hitbox.is_hovered(w) {
                    listener(e, w, cx)
                }
            });
        self
    }
    fn capture_any_mouse_down(
        mut self,
        listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .on_mouse::<MouseDownEvent>(move |e, phase, hitbox, w, cx| {
                if phase == DispatchPhase::Capture && hitbox.is_hovered(w) {
                    listener(e, w, cx)
                }
            });
        self
    }
    fn on_mouse_up(
        mut self,
        button: MouseButton,
        listener: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .on_mouse::<MouseUpEvent>(move |e, phase, hitbox, w, cx| {
                if phase == DispatchPhase::Bubble && e.button == button && hitbox.is_hovered(w) {
                    listener(e, w, cx)
                }
            });
        self
    }
    fn on_any_mouse_up(
        mut self,
        listener: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .on_mouse::<MouseUpEvent>(move |e, phase, hitbox, w, cx| {
                if phase == DispatchPhase::Bubble && hitbox.is_hovered(w) {
                    listener(e, w, cx)
                }
            });
        self
    }
    fn capture_any_mouse_up(
        mut self,
        listener: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .on_mouse::<MouseUpEvent>(move |e, phase, hitbox, w, cx| {
                if phase == DispatchPhase::Capture && hitbox.is_hovered(w) {
                    listener(e, w, cx)
                }
            });
        self
    }
    fn on_mouse_down_out(
        mut self,
        listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .on_mouse::<MouseDownEvent>(move |e, phase, hitbox, w, cx| {
                if phase == DispatchPhase::Capture && !hitbox.contains(&e.position) {
                    listener(e, w, cx)
                }
            });
        self
    }
    fn on_mouse_up_out(
        mut self,
        button: MouseButton,
        listener: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .on_mouse::<MouseUpEvent>(move |e, phase, hitbox, w, cx| {
                if phase == DispatchPhase::Capture
                    && e.button == button
                    && !hitbox.contains(&e.position)
                {
                    listener(e, w, cx)
                }
            });
        self
    }
    fn on_mouse_move(
        mut self,
        listener: impl Fn(&MouseMoveEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .on_mouse::<MouseMoveEvent>(move |e, phase, hitbox, w, cx| {
                if phase == DispatchPhase::Bubble && hitbox.is_hovered(w) {
                    listener(e, w, cx)
                }
            });
        self
    }
    fn on_drag_move<T: 'static>(
        mut self,
        listener: impl Fn(&DragMoveEvent<T>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .on_mouse::<MouseMoveEvent>(move |e, phase, hitbox, w, cx| {
                if phase == DispatchPhase::Capture {
                    if let Some(drag) = cx.active_drag.clone() {
                        if drag.type_id == TypeId::of::<T>() {
                            listener(
                                &DragMoveEvent {
                                    event: e.clone(),
                                    bounds: hitbox.bounds,
                                    drag: drag.value.clone(),
                                    _marker: std::marker::PhantomData,
                                },
                                w,
                                cx,
                            );
                        }
                    }
                }
            });
        self
    }
    fn on_scroll_wheel(
        mut self,
        listener: impl Fn(&ScrollWheelEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .on_mouse::<ScrollWheelEvent>(move |e, phase, hitbox, w, cx| {
                if phase == DispatchPhase::Bubble && hitbox.should_handle_scroll(w) {
                    listener(e, w, cx)
                }
            });
        self
    }
    fn capture_action<A: Action>(
        mut self,
        listener: impl Fn(&A, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity().action_listeners.push((
            TypeId::of::<A>(),
            Rc::new(move |a: &dyn Any, phase, w: &mut Window, cx: &mut App| {
                if phase == DispatchPhase::Capture {
                    if let Some(a) = a.downcast_ref::<A>() {
                        listener(a, w, cx)
                    }
                }
            }),
        ));
        self
    }
    fn on_action<A: Action>(
        mut self,
        listener: impl Fn(&A, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity().action_listeners.push((
            TypeId::of::<A>(),
            Rc::new(move |a: &dyn Any, phase, w: &mut Window, cx: &mut App| {
                if phase == DispatchPhase::Bubble {
                    if let Some(a) = a.downcast_ref::<A>() {
                        listener(a, w, cx)
                    }
                }
            }),
        ));
        self
    }
    fn on_boxed_action(
        mut self,
        action: &dyn Action,
        listener: impl Fn(&dyn Action, &mut Window, &mut App) + 'static,
    ) -> Self {
        let action = action.boxed_clone();
        self.interactivity().action_listeners.push((
            action.action_type(),
            Rc::new(move |_: &dyn Any, phase, w: &mut Window, cx: &mut App| {
                if phase == DispatchPhase::Bubble {
                    listener(&*action, w, cx)
                }
            }),
        ));
        self
    }
    fn on_key_down(
        mut self,
        listener: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity().key_listeners.push(Rc::new(
            move |e: &dyn Any, phase, w: &mut Window, cx: &mut App| {
                if phase == DispatchPhase::Bubble {
                    if let Some(e) = e.downcast_ref::<KeyDownEvent>() {
                        listener(e, w, cx)
                    }
                }
            },
        ));
        self
    }
    fn capture_key_down(
        mut self,
        listener: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity().key_listeners.push(Rc::new(
            move |e: &dyn Any, phase, w: &mut Window, cx: &mut App| {
                if phase == DispatchPhase::Capture {
                    if let Some(e) = e.downcast_ref::<KeyDownEvent>() {
                        listener(e, w, cx)
                    }
                }
            },
        ));
        self
    }
    fn on_key_up(
        mut self,
        listener: impl Fn(&KeyUpEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity().key_listeners.push(Rc::new(
            move |e: &dyn Any, phase, w: &mut Window, cx: &mut App| {
                if phase == DispatchPhase::Bubble {
                    if let Some(e) = e.downcast_ref::<KeyUpEvent>() {
                        listener(e, w, cx)
                    }
                }
            },
        ));
        self
    }
    fn on_modifiers_changed(
        mut self,
        listener: impl Fn(&ModifiersChangedEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity().key_listeners.push(Rc::new(
            move |e: &dyn Any, phase, w: &mut Window, cx: &mut App| {
                if phase == DispatchPhase::Bubble {
                    if let Some(e) = e.downcast_ref::<ModifiersChangedEvent>() {
                        listener(e, w, cx)
                    }
                }
            },
        ));
        self
    }
    fn drag_over<S: 'static>(
        mut self,
        f: impl 'static + Fn(StyleRefinement, &S, &mut Window, &mut App) -> StyleRefinement,
    ) -> Self {
        self.interactivity().drag_over_styles.push((
            TypeId::of::<S>(),
            Rc::new(move |s, v: &dyn Any, w: &mut Window, cx: &mut App| {
                match v.downcast_ref::<S>() {
                    Some(v) => f(s, v, w, cx),
                    None => s,
                }
            }),
        ));
        self
    }
    fn on_drop<T: 'static>(
        mut self,
        listener: impl Fn(&T, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity().drop_listeners.push((
            TypeId::of::<T>(),
            Rc::new(move |v: &dyn Any, w: &mut Window, cx: &mut App| {
                if let Some(v) = v.downcast_ref::<T>() {
                    listener(v, w, cx)
                }
            }),
        ));
        self
    }
    fn can_drop(
        mut self,
        predicate: impl Fn(&dyn Any, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.interactivity().can_drop = Some(Rc::new(predicate));
        self
    }
}

/// Elements with an id: clicks, drags, scrolling, tooltips.
pub trait StatefulInteractiveElement: InteractiveElement {
    fn focusable(self) -> Self {
        self
    }
    fn overflow_scroll(mut self) -> Self {
        let s = self.interactivity().base_style.as_mut();
        s.overflow_x = Some(crate::style::Overflow::Scroll);
        s.overflow_y = Some(crate::style::Overflow::Scroll);
        self
    }
    fn overflow_x_scroll(mut self) -> Self {
        self.interactivity().base_style.overflow_x = Some(crate::style::Overflow::Scroll);
        self
    }
    fn overflow_y_scroll(mut self) -> Self {
        self.interactivity().base_style.overflow_y = Some(crate::style::Overflow::Scroll);
        self
    }
    fn track_scroll(mut self, scroll_handle: &ScrollHandle) -> Self {
        self.interactivity().scroll_handle = Some(scroll_handle.clone());
        self
    }
    fn active(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.interactivity().active_style = Some(Box::new(style(StyleRefinement::default())));
        self
    }
    fn group_active(
        mut self,
        group_name: impl Into<SharedString>,
        style: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        self.interactivity().group_active_style = Some((
            group_name.into(),
            Box::new(style(StyleRefinement::default())),
        ));
        self
    }
    fn on_click(mut self, listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.interactivity().click_listeners.push(Rc::new(listener));
        self
    }
    fn on_aux_click(
        mut self,
        listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .aux_click_listeners
            .push(Rc::new(listener));
        self
    }
    fn on_drag<T, W>(
        mut self,
        value: T,
        constructor: impl Fn(&T, Point<Pixels>, &mut Window, &mut App) -> Entity<W> + 'static,
    ) -> Self
    where
        T: 'static,
        W: 'static + Render,
    {
        self.interactivity().drag = Some((
            Rc::new(value),
            TypeId::of::<T>(),
            Rc::new(move |v: &dyn Any, offset, w: &mut Window, cx: &mut App| {
                AnyView::from(constructor(
                    v.downcast_ref::<T>().expect("drag value"),
                    offset,
                    w,
                    cx,
                ))
            }),
        ));
        self
    }
    fn on_hover(mut self, listener: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.interactivity().hover_listener = Some(Rc::new(listener));
        self
    }
    fn tooltip(
        mut self,
        build_tooltip: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
    ) -> Self {
        self.interactivity().tooltip = Some(Rc::new(build_tooltip));
        self
    }
    fn hoverable_tooltip(
        self,
        build_tooltip: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
    ) -> Self {
        self.tooltip(build_tooltip)
    }
}

/// An element with an id.
pub struct Stateful<E> {
    pub(crate) element: E,
}

impl<E: InteractiveElement> InteractiveElement for Stateful<E> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.element.interactivity()
    }
}
impl<E: InteractiveElement> StatefulInteractiveElement for Stateful<E> {}
impl<E: Styled> Styled for Stateful<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl<E: ParentElement> ParentElement for Stateful<E> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(elements)
    }
}
impl<E: Element> IntoElement for Stateful<E> {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl<E: Element> Element for Stateful<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;
    fn id(&self) -> Option<ElementId> {
        self.element.id()
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.element.request_layout(id, inspector_id, window, cx)
    }
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.element
            .prepaint(id, inspector_id, bounds, request_layout, window, cx)
    }
    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.element.paint(
            id,
            inspector_id,
            bounds,
            request_layout,
            prepaint,
            window,
            cx,
        )
    }
    fn build(&mut self, window: &mut Window, cx: &mut App) -> prism::Element {
        self.element.build(window, cx)
    }
}

// ---------------------------------------------------------------------------
// Scrolling

#[derive(Default, Debug)]
struct ScrollState {
    key: Option<u64>,
    offset: Point<Pixels>,
    bounds: Bounds<Pixels>,
    child_bounds: Vec<Bounds<Pixels>>,
    pending: Option<Point<Pixels>>,
}

/// The scroll position of a scrolling element.
#[derive(Clone, Default, Debug)]
pub struct ScrollHandle(Rc<RefCell<ScrollState>>);

impl ScrollHandle {
    pub fn new() -> Self {
        ScrollHandle::default()
    }
    pub fn offset(&self) -> Point<Pixels> {
        self.0.borrow().offset
    }
    pub fn max_offset(&self) -> Size<Pixels> {
        let s = self.0.borrow();
        let content = s
            .child_bounds
            .iter()
            .fold(px(0.), |h, b| h.max(b.bottom() - s.bounds.top()));
        size(px(0.), (content - s.bounds.size.height).max(px(0.)))
    }
    pub fn set_offset(&self, position: Point<Pixels>) {
        let mut s = self.0.borrow_mut();
        s.offset = position;
        s.pending = Some(position);
        crate::host::request_frame();
    }
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.0.borrow().bounds
    }
    pub fn bounds_for_item(&self, ix: usize) -> Option<Bounds<Pixels>> {
        self.0.borrow().child_bounds.get(ix).copied()
    }
    pub fn children_count(&self) -> usize {
        self.0.borrow().child_bounds.len()
    }
    /// Scrolls so that child `ix` is visible.
    pub fn scroll_to_item(&self, ix: usize) {
        let target = {
            let s = self.0.borrow();
            let Some(child) = s.child_bounds.get(ix) else {
                return;
            };
            let top = child.top() - s.bounds.top();
            let bottom = child.bottom() - s.bounds.top();
            let view = s.bounds.size.height;
            if top < s.offset.y {
                Some(top)
            } else if bottom > s.offset.y + view {
                Some(bottom - view)
            } else {
                None
            }
        };
        if let Some(y) = target {
            self.set_offset(point(px(0.), y.max(px(0.))));
        }
    }
    pub fn scroll_to_top_of_item(&self, ix: usize) {
        let y = {
            let s = self.0.borrow();
            s.child_bounds.get(ix).map(|c| c.top() - s.bounds.top())
        };
        if let Some(y) = y {
            self.set_offset(point(px(0.), y.max(px(0.))));
        }
    }
    pub fn scroll_to_bottom(&self) {
        let max = self.max_offset();
        self.set_offset(point(px(0.), max.height));
    }
    pub fn top_item(&self) -> usize {
        let s = self.0.borrow();
        let top = s.bounds.top() + s.offset.y;
        s.child_bounds
            .iter()
            .position(|b| b.bottom() > top)
            .unwrap_or(0)
    }
    pub fn logical_scroll_top(&self) -> (usize, Pixels) {
        (self.top_item(), px(0.))
    }
}

// ---------------------------------------------------------------------------
// Div

/// A flex container.
pub struct Div {
    interactivity: Interactivity,
    children: Vec<AnyElement>,
}

pub fn div() -> Div {
    Div {
        interactivity: Interactivity::default(),
        children: Vec::new(),
    }
}

impl Styled for Div {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.interactivity.base_style
    }
}
impl InteractiveElement for Div {
    fn interactivity(&mut self) -> &mut Interactivity {
        &mut self.interactivity
    }
}
impl ParentElement for Div {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl Div {
    fn element_id(&self) -> Option<ElementId> {
        self.interactivity.element_id.clone()
    }
    fn build_self(&mut self, window: &mut Window, cx: &mut App) -> prism::Element {
        let children = std::mem::take(&mut self.children);
        build_interactive(&mut self.interactivity, children, window, cx, |_, _, _| {
            Vec::new()
        })
    }
}

builtin_element!(Div);

/// Builds an element with interactivity: its style, hitbox, listeners,
/// dispatch node and children.
pub(crate) fn build_interactive(
    i: &mut Interactivity,
    mut children: Vec<AnyElement>,
    window: &mut Window,
    cx: &mut App,
    extra: impl FnOnce(&mut Window, &mut App, Bounds<Pixels>) -> Vec<prism::Element>,
) -> prism::Element {
    let key = window.current_key();
    let mut style = (*i.base_style).clone();
    if let Some(f) = &i.focus_handle {
        if let Some(fs) = &i.focus_style {
            if f.is_focused(window) {
                style.refine(fs);
            }
        }
        if let Some(fs) = &i.in_focus_style {
            if f.contains_focused(window, cx) {
                style.refine(fs);
            }
        }
    }
    let frame = window.frame_of(key);
    let scope = window.scopes.last().copied().unwrap_or(Scope {
        key,
        scroll: Point::default(),
        clip: None,
        dispatch: 0,
        child_index: 0,
    });

    // The hitbox, with the bounds PrismSDK gave the element last.
    let mut hitbox = None;
    if i.needs_hitbox() {
        let mask = scope.clip.unwrap_or(Bounds {
            origin: point(px(-1e6), px(-1e6)),
            size: size(px(2e6), px(2e6)),
        });
        let h = Hitbox {
            id: HitboxId(key),
            bounds: frame,
            content_mask: crate::geometry::ContentMask { bounds: mask },
            behavior: i.occlude.unwrap_or_default(),
        };
        window.frame.hitboxes.push(h.clone());
        if let Some(g) = &i.group {
            window.frame.groups.entry(g.clone()).or_default().push(h.id);
        }
        hitbox = Some(h);
    }

    // Drag over.
    if let (Some(h), Some(drag)) = (&hitbox, cx.active_drag.clone()) {
        if h.is_hovered(window) {
            for (ty, f) in i.drag_over_styles.clone() {
                if ty == drag.type_id {
                    style = f(style, &*drag.value, window, cx);
                }
            }
        }
    }
    // Group hover and active (the group's hitbox, as last hit-tested).
    if let Some((group, gs)) = &i.group_hover_style {
        let hovered = window
            .frame
            .groups
            .get(group)
            .is_some_and(|ids| ids.iter().any(|id| window.hovered.contains(id)));
        if hovered {
            style.refine(gs);
        }
    }

    // Mouse listeners.
    if let Some(h) = &hitbox {
        for l in i.mouse_listeners.drain(..) {
            let h = h.clone();
            window.frame.mouse_listeners.push(Rc::new(
                move |e: &dyn Any, phase, w: &mut Window, cx: &mut App| l(e, phase, &h, w, cx),
            ));
        }
        register_clicks(i, h, key, window);
        register_drag_and_drop(i, h, key, window);
        if let Some(f) = i.hover_listener.take() {
            let h = h.clone();
            let was = Rc::new(std::cell::Cell::new(h.is_hovered(window)));
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, w, cx| {
                if phase == DispatchPhase::Bubble {
                    let now = h.is_hovered(w);
                    if now != was.get() {
                        was.set(now);
                        f(&now, w, cx);
                    }
                }
            });
        }
        if let Some(tooltip) = i.tooltip.take() {
            if h.is_hovered(window) && window.pressed_button.is_none() {
                window.frame.tooltip = Some((h.id, tooltip));
            }
        }
        if let Some(cursor) = style.mouse_cursor {
            if h.is_hovered(window) {
                window.frame.cursor = Some(cursor);
            }
        }
        if let Some(sel) = &i.debug_selector {
            window.frame.debug_bounds.insert(sel.clone(), key);
        }
    } else if let Some(sel) = &i.debug_selector {
        window.frame.debug_bounds.insert(sel.clone(), key);
    }

    // The dispatch node (key context, focus, actions and keys).
    let has_dispatch = i.key_context.is_some()
        || i.focus_handle.is_some()
        || !i.action_listeners.is_empty()
        || !i.key_listeners.is_empty();
    let mut dispatch = scope.dispatch;
    if has_dispatch {
        let tab_stop = i.focus_handle.as_ref().and_then(|f| {
            (i.tab_stop.unwrap_or(false) || i.tab_index.is_some())
                .then(|| (i.tab_index.unwrap_or(0), f.clone()))
        });
        window.frame.dispatch.push(crate::window::DispatchNode {
            parent: Some(scope.dispatch),
            context: i.key_context.take(),
            focus_id: i.focus_handle.as_ref().map(|f| f.id),
            tab_stop,
            key_listeners: std::mem::take(&mut i.key_listeners),
            action_listeners: std::mem::take(&mut i.action_listeners),
        });
        dispatch = window.frame.dispatch.len() - 1;
    }

    // Scrolling: a native scroll view; the children are offset by it.
    let scroll_axis = style.scrolls();
    let mut child_scroll = scope.scroll;
    let mut child_clip = scope.clip;
    let overflow_hidden = matches!(style.overflow_x, Some(crate::style::Overflow::Hidden))
        || matches!(style.overflow_y, Some(crate::style::Overflow::Hidden));
    if scroll_axis.is_some() || overflow_hidden {
        child_clip = Some(match scope.clip {
            Some(c) => c.intersect(&frame),
            None => frame,
        });
    }
    if scroll_axis.is_some() {
        let offset = window
            .scroll_offsets
            .borrow()
            .get(&key)
            .copied()
            .unwrap_or_default();
        child_scroll = scope.scroll + offset;
        if let Some(handle) = &i.scroll_handle {
            let mut s = handle.0.borrow_mut();
            s.key = Some(key);
            s.bounds = frame;
            if s.pending.is_none() {
                s.offset = offset;
            }
        }
    }

    // Children, with this element's text style.
    let text = style.text.clone();
    let pushed_text = !text.is_empty();
    if pushed_text {
        window.text_styles.push(text);
    }
    window.scopes.push(Scope {
        key,
        scroll: child_scroll,
        clip: child_clip,
        dispatch,
        child_index: 0,
    });
    let mut built = Vec::with_capacity(children.len());
    let track_children = i.scroll_handle.is_some();
    let mut child_keys = Vec::new();
    for (ix, child) in children.iter_mut().enumerate() {
        let mut e = build_child(child, ix, window, cx);
        if track_children {
            let ck = hash2(key, 0x5c_0000 + ix as u64);
            if let prism::Element::Node(n) = &mut e {
                if n.on_layout.is_none() {
                    track_frame(n, ck, window);
                    child_keys.push(ck);
                } else if let Some(k) = n
                    .key
                    .as_ref()
                    .and_then(|k| u64::from_str_radix(k.trim_start_matches('k'), 16).ok())
                {
                    child_keys.push(k);
                }
            }
        }
        built.push(e);
    }
    window.scopes.pop();
    if pushed_text {
        window.text_styles.pop();
    }
    if let Some(handle) = &i.scroll_handle {
        let frames = window.frames.borrow();
        let mut s = handle.0.borrow_mut();
        s.child_bounds = child_keys
            .iter()
            .map(|k| frames.get(k).copied().unwrap_or_default())
            .collect();
    }
    built.extend(extra(window, cx, frame));

    // The PrismSDK node.
    let mut n = match scroll_axis {
        Some(prism::ScrollAxis::Horizontal) => into_node(prism::scroll_x()),
        Some(_) => into_node(prism::scroll()),
        None => into_node(prism::div()),
    };
    let mut ps = style.to_prism();
    if let Some(hs) = &i.hover_style {
        ps = prism::Styled::hover(ps, hs.state_fn());
    }
    if let Some(a) = &i.active_style {
        ps = prism::Styled::active(ps, a.state_fn());
    }
    if i.group.is_some() {
        ps = prism::Styled::group(ps);
    }
    if let Some((_, gs)) = &i.group_active_style {
        let _ = gs;
    }
    if i.window_control {
        ps.window_drag = true;
    }
    n.style = ps;
    n.children = built;
    if scroll_axis.is_some() {
        n.id = Some(format!("s{key:x}"));
        let offsets = window.scroll_offsets.clone();
        let vertical = !matches!(scroll_axis, Some(prism::ScrollAxis::Horizontal));
        n.on_scroll = Some(Rc::new(
            move |e: &prism::ScrollEvent, papp: &mut prism::App| {
                let off = if vertical {
                    point(px(0.), px(e.offset))
                } else {
                    point(px(e.offset), px(0.))
                };
                offsets.borrow_mut().insert(key, off);
                crate::host::scrolled(papp);
            },
        ));
        if let Some(handle) = &i.scroll_handle {
            if let Some(p) = handle.0.borrow_mut().pending.take() {
                crate::host::platform_op(crate::platform::PlatformOp::ScrollTo {
                    id: format!("s{key:x}"),
                    x: p.x.0,
                    y: p.y.0,
                });
            }
        }
    }
    let wants_frame = hitbox.is_some()
        || scroll_axis.is_some()
        || i.debug_selector.is_some()
        || window.frame.seen_keys.contains(&key)
        || window.has_frame(key);
    if wants_frame {
        track_frame(&mut n, key, window);
    }
    prism::Element::Node(n)
}

fn register_clicks(i: &mut Interactivity, h: &Hitbox, key: u64, window: &mut Window) {
    let clicks = std::mem::take(&mut i.click_listeners);
    let aux = std::mem::take(&mut i.aux_click_listeners);
    if clicks.is_empty() && aux.is_empty() {
        return;
    }
    let pending: Rc<RefCell<Option<MouseDownEvent>>> = window
        .element_states
        .entry((key, TypeId::of::<Rc<RefCell<Option<MouseDownEvent>>>>()))
        .or_insert_with(|| Box::new(Rc::new(RefCell::new(None::<MouseDownEvent>))))
        .downcast_ref::<Rc<RefCell<Option<MouseDownEvent>>>>()
        .cloned()
        .unwrap_or_default();
    {
        let h = h.clone();
        let pending = pending.clone();
        window.on_mouse_event(move |e: &MouseDownEvent, phase, w, _cx| {
            if phase == DispatchPhase::Bubble && h.is_hovered(w) {
                *pending.borrow_mut() = Some(e.clone());
            }
        });
    }
    let h = h.clone();
    window.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
        if phase == DispatchPhase::Capture && !h.is_hovered(w) {
            pending.borrow_mut().take();
            return;
        }
        if phase != DispatchPhase::Bubble {
            return;
        }
        let Some(down) = pending.borrow_mut().take() else {
            return;
        };
        if !h.is_hovered(w) || down.button != e.button {
            return;
        }
        let event = ClickEvent::Mouse(MouseClickEvent {
            down,
            up: e.clone(),
        });
        let list = match e.button {
            MouseButton::Left | MouseButton::Right => &clicks,
            _ => &aux,
        };
        for f in list {
            f(&event, w, cx);
        }
    });
}

fn register_drag_and_drop(i: &mut Interactivity, h: &Hitbox, key: u64, window: &mut Window) {
    if let Some((value, type_id, constructor)) = i.drag.take() {
        let h1 = h.clone();
        window.on_mouse_event(move |e: &MouseDownEvent, phase, w, _cx| {
            if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && h1.is_hovered(w) {
                w.pending_drag = Some((key, e.position));
            }
        });
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
            if phase != DispatchPhase::Bubble || cx.active_drag.is_some() {
                return;
            }
            let Some((k, start)) = w.pending_drag else {
                return;
            };
            if k != key || !e.dragging() {
                return;
            }
            let d = e.position - start;
            if d.x.0.abs() + d.y.0.abs() < 3. {
                return;
            }
            w.pending_drag = None;
            let origin = w.frame_of(key).origin;
            let offset = start - origin;
            let view = constructor(&*value, offset, w, cx);
            cx.active_drag = Some(ActiveDrag {
                value: value.clone(),
                view,
                cursor_offset: offset,
                type_id,
            });
            w.refresh();
        });
    }
    let drops = std::mem::take(&mut i.drop_listeners);
    if !drops.is_empty() {
        let can_drop = i.can_drop.take();
        let h = h.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, phase, w, cx| {
            if phase != DispatchPhase::Bubble || !h.is_hovered(w) {
                return;
            }
            let Some(drag) = cx.active_drag.clone() else {
                return;
            };
            if let Some(can) = &can_drop {
                if !can(&*drag.value, w, cx) {
                    return;
                }
            }
            for (ty, f) in &drops {
                if *ty == drag.type_id {
                    cx.active_drag = None;
                    f(&*drag.value, w, cx);
                    w.refresh();
                    break;
                }
            }
        });
    }
}

// ---------------------------------------------------------------------------
// SVG icons and images

/// An SVG icon from the app's assets, filled with the text color.
pub struct Svg {
    interactivity: Interactivity,
    path: Option<SharedString>,
    external: Option<SharedString>,
    transformation: Option<crate::geometry::TransformationMatrix>,
}

pub fn svg() -> Svg {
    Svg {
        interactivity: Interactivity::default(),
        path: None,
        external: None,
        transformation: None,
    }
}

impl Svg {
    pub fn path(mut self, path: impl Into<SharedString>) -> Self {
        self.path = Some(path.into());
        self
    }
    pub fn external_path(mut self, path: impl Into<SharedString>) -> Self {
        self.external = Some(path.into());
        self
    }
    pub fn with_transformation(mut self, t: crate::geometry::TransformationMatrix) -> Self {
        self.transformation = Some(t);
        self
    }
    fn element_id(&self) -> Option<ElementId> {
        self.interactivity.element_id.clone()
    }
    fn build_self(&mut self, window: &mut Window, cx: &mut App) -> prism::Element {
        let color = self
            .interactivity
            .base_style
            .text
            .color
            .unwrap_or_else(|| window.text_style().color);
        let bytes = match (&self.path, &self.external) {
            (Some(p), _) => cx
                .asset_source
                .as_ref()
                .and_then(|a| a.load(p).ok().flatten()),
            (None, Some(p)) => std::fs::read(p.as_ref()).ok().map(std::borrow::Cow::Owned),
            _ => None,
        };
        let icon = bytes
            .and_then(|b| String::from_utf8(b.into_owned()).ok())
            .map(|markup| svg_node(&markup, color));
        build_interactive(
            &mut self.interactivity,
            Vec::new(),
            window,
            cx,
            move |_, _, _| icon.into_iter().collect(),
        )
    }
}

/// An SVG drawn as vectors, tinted.
pub(crate) fn svg_node(markup: &str, color: crate::color::Hsla) -> prism::Element {
    let mut n = into_node(prism::svg(markup));
    let drawing = prism::shape::Drawing::decode(&n.text);
    n.text = drawing.tinted(color.to_prism()).encode();
    n.style.position = prism::Position::Absolute;
    n.style.inset = prism::Inset {
        top: prism::Length::Px(0.),
        left: prism::Length::Px(0.),
        right: prism::Length::Px(0.),
        bottom: prism::Length::Px(0.),
    };
    n.style.width = prism::Length::Auto;
    n.style.aspect_ratio = None;
    n.style.hit_test = false;
    prism::Element::Node(n)
}

impl Styled for Svg {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.interactivity.base_style
    }
}
impl InteractiveElement for Svg {
    fn interactivity(&mut self) -> &mut Interactivity {
        &mut self.interactivity
    }
}
builtin_element!(Svg);

/// Where an image comes from.
#[derive(Clone)]
pub enum ImageSource {
    Resource(SharedString),
    Render(Arc<RenderImage>),
    Image(Arc<Image>),
}

impl From<Arc<RenderImage>> for ImageSource {
    fn from(i: Arc<RenderImage>) -> Self {
        ImageSource::Render(i)
    }
}
impl From<Arc<Image>> for ImageSource {
    fn from(i: Arc<Image>) -> Self {
        ImageSource::Image(i)
    }
}
impl From<SharedString> for ImageSource {
    fn from(s: SharedString) -> Self {
        ImageSource::Resource(s)
    }
}
impl From<&'static str> for ImageSource {
    fn from(s: &'static str) -> Self {
        ImageSource::Resource(s.into())
    }
}
impl From<String> for ImageSource {
    fn from(s: String) -> Self {
        ImageSource::Resource(s.into())
    }
}
impl From<std::path::PathBuf> for ImageSource {
    fn from(p: std::path::PathBuf) -> Self {
        ImageSource::Resource(p.to_string_lossy().to_string().into())
    }
}

/// How an image fills its box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObjectFit {
    Fill,
    #[default]
    Contain,
    Cover,
    ScaleDown,
    None,
}

/// A bitmap.
pub struct Img {
    interactivity: Interactivity,
    source: ImageSource,
    fit: ObjectFit,
}

pub fn img(source: impl Into<ImageSource>) -> Img {
    Img {
        interactivity: Interactivity::default(),
        source: source.into(),
        fit: ObjectFit::Contain,
    }
}

impl Img {
    pub fn object_fit(mut self, fit: ObjectFit) -> Self {
        self.fit = fit;
        self
    }
    pub fn grayscale(self, _grayscale: bool) -> Self {
        self
    }
    fn element_id(&self) -> Option<ElementId> {
        self.interactivity.element_id.clone()
    }
    fn build_self(&mut self, window: &mut Window, cx: &mut App) -> prism::Element {
        let url = match &self.source {
            ImageSource::Render(r) => r.data_url().to_string(),
            ImageSource::Image(i) => {
                let mime = match i.format {
                    crate::paint::ImageFormat::Png => "image/png",
                    crate::paint::ImageFormat::Jpeg => "image/jpeg",
                    crate::paint::ImageFormat::Gif => "image/gif",
                    crate::paint::ImageFormat::Webp => "image/webp",
                    crate::paint::ImageFormat::Bmp => "image/bmp",
                    crate::paint::ImageFormat::Tiff => "image/tiff",
                    crate::paint::ImageFormat::Svg => "image/svg+xml",
                };
                format!(
                    "data:{mime};base64,{}",
                    crate::paint::base64_encode(&i.bytes)
                )
            }
            ImageSource::Resource(r) => match cx
                .asset_source
                .as_ref()
                .and_then(|a| a.load(r).ok().flatten())
            {
                Some(bytes) => format!(
                    "data:image/png;base64,{}",
                    crate::paint::base64_encode(&bytes)
                ),
                None => r.to_string(),
            },
        };
        let fit = self.fit;
        build_interactive(
            &mut self.interactivity,
            Vec::new(),
            window,
            cx,
            move |_, _, _| {
                let mut n = into_node(prism::picture(url));
                n.style.position = prism::Position::Absolute;
                n.style.inset = prism::Inset {
                    top: prism::Length::Px(0.),
                    left: prism::Length::Px(0.),
                    right: prism::Length::Px(0.),
                    bottom: prism::Length::Px(0.),
                };
                n.style.width = prism::Length::Auto;
                n.style.height = prism::Length::Auto;
                n.style.hit_test = false;
                let _ = fit;
                vec![prism::Element::Node(n)]
            },
        )
    }
}

impl Styled for Img {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.interactivity.base_style
    }
}
impl InteractiveElement for Img {
    fn interactivity(&mut self) -> &mut Interactivity {
        &mut self.interactivity
    }
}
builtin_element!(Img);

// ---------------------------------------------------------------------------
// Canvas

/// Paints with closures: `canvas(prepaint, paint)`.
pub struct Canvas<T> {
    prepaint: Option<Box<dyn FnOnce(Bounds<Pixels>, &mut Window, &mut App) -> T>>,
    paint: Option<Box<dyn FnOnce(Bounds<Pixels>, T, &mut Window, &mut App)>>,
    style: StyleRefinement,
}

pub fn canvas<T: 'static>(
    prepaint: impl 'static + FnOnce(Bounds<Pixels>, &mut Window, &mut App) -> T,
    paint: impl 'static + FnOnce(Bounds<Pixels>, T, &mut Window, &mut App),
) -> Canvas<T> {
    Canvas {
        prepaint: Some(Box::new(prepaint)),
        paint: Some(Box::new(paint)),
        style: StyleRefinement::default(),
    }
}

impl<T: 'static> Styled for Canvas<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl<T: 'static> Canvas<T> {
    fn element_id(&self) -> Option<ElementId> {
        None
    }
    fn build_self(&mut self, window: &mut Window, cx: &mut App) -> prism::Element {
        let key = window.current_key();
        let bounds = window.frame_of(key);
        window.begin_paint();
        begin_placing(window, key, bounds.origin);
        if let (Some(prepaint), Some(paint)) = (self.prepaint.take(), self.paint.take()) {
            let t = prepaint(bounds, window, cx);
            paint(bounds, t, window, cx);
        }
        let placed = end_placing(window);
        let ops = window.end_paint();
        let mut n = into_node(prism::div());
        n.style = self.style.to_prism();
        n.children.extend(placed);
        if !ops.is_empty() && bounds.size.width.0 > 0. && bounds.size.height.0 > 0. {
            n.children.push(drawing_layer(&ops, bounds));
        }
        track_frame(&mut n, key, window);
        prism::Element::Node(n)
    }
}

builtin_element!(Canvas<T>, T: 'static);

// ---------------------------------------------------------------------------
// Layers over the window

/// Draws its child over everything else, where it is laid out.
pub struct Deferred {
    child: Option<AnyElement>,
    priority: usize,
}

pub fn deferred(child: impl IntoElement) -> Deferred {
    Deferred {
        child: Some(child.into_any_element()),
        priority: 0,
    }
}

impl Deferred {
    pub fn with_priority(mut self, priority: usize) -> Self {
        self.priority = priority;
        self
    }
    pub fn priority(self, priority: usize) -> Self {
        self.with_priority(priority)
    }
    fn element_id(&self) -> Option<ElementId> {
        None
    }
    fn build_self(&mut self, window: &mut Window, cx: &mut App) -> prism::Element {
        let Some(mut child) = self.child.take() else {
            return prism::Element::Empty;
        };
        // Over the parent's frame.
        let parent = window
            .scopes
            .iter()
            .rev()
            .nth(1)
            .map(|s| s.key)
            .unwrap_or(0);
        let frame = window.frame_of(parent);
        window.frame.seen_keys.insert(parent);
        let prev_priority = std::mem::replace(&mut window.overlay_priority, self.priority + 1);
        let saved = window.scopes.last().copied();
        if let Some(s) = window.scopes.last_mut() {
            s.scroll = Point::default();
            s.clip = None;
        }
        let built = build_child(&mut child, 0, window, cx);
        if let (Some(s), Some(saved)) = (window.scopes.last_mut(), saved) {
            *s = saved;
        }
        window.overlay_priority = prev_priority;
        let order = window.frame.overlays.len();
        window.frame.overlays.push(Overlay {
            priority: self.priority + 1,
            order,
            origin: frame.origin,
            size: Some(frame.size),
            element: built,
        });
        prism::Element::Empty
    }
}

builtin_element!(Deferred);

/// How `anchored` keeps its content in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnchoredFitMode {
    #[default]
    SwitchAnchor,
    SnapToWindow,
    SnapToWindowWithMargin(Pixels),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnchoredPositionMode {
    #[default]
    Window,
    Local,
}

/// Content placed at a point of the window, kept inside it.
pub struct Anchored {
    children: Vec<AnyElement>,
    anchor: Corner,
    position: Option<Point<Pixels>>,
    offset: Option<Point<Pixels>>,
    fit: AnchoredFitMode,
    mode: AnchoredPositionMode,
}

pub fn anchored() -> Anchored {
    Anchored {
        children: Vec::new(),
        anchor: Corner::TopLeft,
        position: None,
        offset: None,
        fit: AnchoredFitMode::SwitchAnchor,
        mode: AnchoredPositionMode::Window,
    }
}

impl Anchored {
    pub fn anchor(mut self, anchor: Corner) -> Self {
        self.anchor = anchor;
        self
    }
    pub fn position(mut self, position: Point<Pixels>) -> Self {
        self.position = Some(position);
        self
    }
    pub fn offset(mut self, offset: Point<Pixels>) -> Self {
        self.offset = Some(offset);
        self
    }
    pub fn position_mode(mut self, mode: AnchoredPositionMode) -> Self {
        self.mode = mode;
        self
    }
    pub fn snap_to_window(mut self) -> Self {
        self.fit = AnchoredFitMode::SnapToWindow;
        self
    }
    pub fn snap_to_window_with_margin(mut self, edge_margin: impl Into<Pixels>) -> Self {
        self.fit = AnchoredFitMode::SnapToWindowWithMargin(edge_margin.into());
        self
    }
    fn element_id(&self) -> Option<ElementId> {
        None
    }
    fn build_self(&mut self, window: &mut Window, cx: &mut App) -> prism::Element {
        let key = window.current_key();
        let parent = window
            .scopes
            .iter()
            .rev()
            .nth(1)
            .map(|s| s.key)
            .unwrap_or(0);
        let parent_frame = window.frame_of(parent);
        window.frame.seen_keys.insert(parent);
        let mut position = match (self.position, self.mode) {
            (Some(p), AnchoredPositionMode::Window) => p,
            (Some(p), AnchoredPositionMode::Local) => parent_frame.origin + p,
            (None, _) => parent_frame.origin,
        };
        if let Some(o) = self.offset {
            position = position + o;
        }
        // The content's size, as last laid out.
        let content = window.frame_of(key).size;
        let mut origin = match self.anchor {
            Corner::TopLeft => position,
            Corner::TopRight => point(position.x - content.width, position.y),
            Corner::BottomLeft => point(position.x, position.y - content.height),
            Corner::BottomRight => point(position.x - content.width, position.y - content.height),
        };
        let viewport = window.viewport_size();
        let margin = match self.fit {
            AnchoredFitMode::SnapToWindowWithMargin(m) => m,
            _ => px(0.),
        };
        match self.fit {
            AnchoredFitMode::SwitchAnchor => {
                if origin.x + content.width > viewport.width {
                    origin.x = (position.x - content.width).max(px(0.));
                }
                if origin.y + content.height > viewport.height {
                    origin.y = (position.y - content.height).max(px(0.));
                }
            }
            _ => {
                origin.x = origin
                    .x
                    .min(viewport.width - content.width - margin)
                    .max(margin);
                origin.y = origin
                    .y
                    .min(viewport.height - content.height - margin)
                    .max(margin);
            }
        }
        let saved = window.scopes.last().copied();
        if let Some(s) = window.scopes.last_mut() {
            s.scroll = Point::default();
            s.clip = None;
        }
        let mut built = Vec::new();
        for (ix, child) in self.children.iter_mut().enumerate() {
            built.push(build_child(child, ix, window, cx));
        }
        if let (Some(s), Some(saved)) = (window.scopes.last_mut(), saved) {
            *s = saved;
        }
        let mut n = into_node(prism::div());
        n.style.direction = prism::FlexDirection::Column;
        n.style.align_items = prism::Align::Start;
        n.children = built;
        track_frame(&mut n, key, window);
        let order = window.frame.overlays.len();
        let priority = window.overlay_priority;
        window.frame.overlays.push(Overlay {
            priority,
            order,
            origin,
            size: None,
            element: prism::Element::Node(n),
        });
        prism::Element::Empty
    }
}

impl ParentElement for Anchored {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

builtin_element!(Anchored);

#[allow(unused)]
fn _uses(_: TextStyleRefinement, _: EntityId) {}

fn placing_key_of(window: &Window) -> u64 {
    window.placing.last().map(|p| p.key).unwrap_or_default()
}

impl Placing {
    pub(crate) fn guessed(&self) -> bool {
        self.guessed
    }
}
