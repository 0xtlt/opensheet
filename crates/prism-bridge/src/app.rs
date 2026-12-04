//! The application state: entities (views and models) leased out while
//! they update, notifications, events, subscriptions, windows, actions and
//! tasks. It lives on the main thread, next to PrismSDK's own `App`, which
//! the host drives it from.

use crate::action::{Action, KeyBinding, Keymap};
use crate::elements::{AnyView, Render};
use crate::events::DispatchPhase;
use crate::executor::{BackgroundExecutor, ForegroundExecutor, Task};
use crate::platform::{ClipboardItem, Menu, PathPromptOptions, PlatformOp};
use crate::text::TextSystem;
use crate::window::{
    AnyWindowHandle, FocusHandle, FocusId, Window, WindowHandle, WindowId, WindowOptions,
};
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::path::PathBuf;
use std::rc::{Rc, Weak};

pub use crate::text::anyhow_lite::{Error, Result};

// ---------------------------------------------------------------------------
// Entities

/// Identifies an entity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct EntityId(pub(crate) u64);

impl EntityId {
    pub fn as_u64(self) -> u64 {
        self.0
    }
    pub fn as_non_zero_u64(self) -> std::num::NonZeroU64 {
        std::num::NonZeroU64::new(self.0.max(1)).unwrap()
    }
}

impl std::fmt::Display for EntityId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<EntityId> for crate::shared::ElementId {
    fn from(id: EntityId) -> Self {
        crate::shared::ElementId::Integer(id.0)
    }
}

/// Counts the strong handles of an entity; the last one dropped releases it.
pub(crate) struct EntityRc {
    id: EntityId,
    dropped: Rc<RefCell<Vec<EntityId>>>,
}

impl Drop for EntityRc {
    fn drop(&mut self) {
        if let Ok(mut d) = self.dropped.try_borrow_mut() {
            d.push(self.id);
        }
    }
}

/// A strong handle to an entity of type `T`.
pub struct Entity<T> {
    pub(crate) rc: Rc<EntityRc>,
    _p: PhantomData<fn() -> T>,
}

impl<T> Clone for Entity<T> {
    fn clone(&self) -> Self {
        Entity {
            rc: self.rc.clone(),
            _p: PhantomData,
        }
    }
}
impl<T> PartialEq for Entity<T> {
    fn eq(&self, other: &Self) -> bool {
        self.rc.id == other.rc.id
    }
}
impl<T> Eq for Entity<T> {}
impl<T> std::hash::Hash for Entity<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.rc.id.hash(state)
    }
}
impl<T> PartialOrd for Entity<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl<T> Ord for Entity<T> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.rc.id.cmp(&other.rc.id)
    }
}
impl<T> std::fmt::Debug for Entity<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Entity<{}>({})",
            std::any::type_name::<T>(),
            self.rc.id.0
        )
    }
}

impl<T: 'static> Entity<T> {
    pub fn entity_id(&self) -> EntityId {
        self.rc.id
    }
    pub fn downgrade(&self) -> WeakEntity<T> {
        WeakEntity {
            id: self.rc.id,
            rc: Rc::downgrade(&self.rc),
            _p: PhantomData,
        }
    }
    pub fn into_any(self) -> AnyEntity {
        AnyEntity {
            id: self.rc.id,
            rc: self.rc,
            type_id: TypeId::of::<T>(),
        }
    }
    /// Borrows the state.
    pub fn read<'a>(&self, cx: &'a App) -> &'a T {
        cx.read_entity_ref(self)
    }
    pub fn read_with<R, C: AppContext>(
        &self,
        cx: &C,
        f: impl FnOnce(&T, &App) -> R,
    ) -> C::Result<R> {
        cx.read_entity(self, f)
    }
    pub fn update<R, C: AppContext>(
        &self,
        cx: &mut C,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> C::Result<R> {
        cx.update_entity(self, update)
    }
    /// Updates with the window too.
    pub fn update_in<R, C: VisualContext>(
        &self,
        cx: &mut C,
        update: impl FnOnce(&mut T, &mut Window, &mut Context<T>) -> R,
    ) -> C::Result<R> {
        cx.update_window_entity(self, update)
    }
}

/// A handle that does not keep the entity alive.
pub struct WeakEntity<T> {
    pub(crate) id: EntityId,
    rc: Weak<EntityRc>,
    _p: PhantomData<fn() -> T>,
}

impl<T> Clone for WeakEntity<T> {
    fn clone(&self) -> Self {
        WeakEntity {
            id: self.id,
            rc: self.rc.clone(),
            _p: PhantomData,
        }
    }
}
impl<T> PartialEq for WeakEntity<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl<T> Eq for WeakEntity<T> {}
impl<T> std::hash::Hash for WeakEntity<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state)
    }
}
impl<T> std::fmt::Debug for WeakEntity<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WeakEntity({})", self.id.0)
    }
}

impl<T: 'static> WeakEntity<T> {
    pub fn new_invalid() -> Self {
        WeakEntity {
            id: EntityId(0),
            rc: Weak::new(),
            _p: PhantomData,
        }
    }
    pub fn entity_id(&self) -> EntityId {
        self.id
    }
    pub fn upgrade(&self) -> Option<Entity<T>> {
        self.rc.upgrade().map(|rc| Entity {
            rc,
            _p: PhantomData,
        })
    }
    pub fn update<C: AppContext, R>(
        &self,
        cx: &mut C,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> Result<R>
    where
        Result<C::Result<R>>: crate::app::Flatten<R>,
    {
        let entity = self
            .upgrade()
            .ok_or_else(|| Error("the entity was released".into()))?;
        crate::app::Flatten::flatten(Ok(cx.update_entity(&entity, update)))
    }
    pub fn update_in<C: VisualContext, R>(
        &self,
        cx: &mut C,
        update: impl FnOnce(&mut T, &mut Window, &mut Context<T>) -> R,
    ) -> Result<R>
    where
        Result<C::Result<R>>: crate::app::Flatten<R>,
    {
        let entity = self
            .upgrade()
            .ok_or_else(|| Error("the entity was released".into()))?;
        crate::app::Flatten::flatten(Ok(cx.update_window_entity(&entity, update)))
    }
    pub fn read_with<C: AppContext, R>(&self, cx: &C, read: impl FnOnce(&T, &App) -> R) -> Result<R>
    where
        Result<C::Result<R>>: crate::app::Flatten<R>,
    {
        let entity = self
            .upgrade()
            .ok_or_else(|| Error("the entity was released".into()))?;
        crate::app::Flatten::flatten(Ok(cx.read_entity(&entity, read)))
    }
}

/// `Result<R>` or `Result<Result<R>>` to `Result<R>`.
pub trait Flatten<T> {
    fn flatten(self) -> Result<T>;
}
impl<T> Flatten<T> for Result<Result<T>> {
    fn flatten(self) -> Result<T> {
        self?
    }
}
impl<T> Flatten<T> for Result<T> {
    fn flatten(self) -> Result<T> {
        self
    }
}

/// An entity of any type.
#[derive(Clone)]
pub struct AnyEntity {
    id: EntityId,
    rc: Rc<EntityRc>,
    type_id: TypeId,
}

impl AnyEntity {
    pub fn entity_id(&self) -> EntityId {
        self.id
    }
    pub fn entity_type(&self) -> TypeId {
        self.type_id
    }
    pub fn downcast<T: 'static>(self) -> std::result::Result<Entity<T>, AnyEntity> {
        if self.type_id == TypeId::of::<T>() {
            Ok(Entity {
                rc: self.rc,
                _p: PhantomData,
            })
        } else {
            Err(self)
        }
    }
}

// ---------------------------------------------------------------------------
// Contexts

/// What can create, read and update entities.
pub trait AppContext {
    /// `T` on the main thread's contexts, `Result<T>` on asynchronous ones
    /// (the app may be gone).
    type Result<T>;
    fn new<T: 'static>(
        &mut self,
        build: impl FnOnce(&mut Context<T>) -> T,
    ) -> Self::Result<Entity<T>>;
    fn update_entity<T: 'static, R>(
        &mut self,
        handle: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> Self::Result<R>;
    fn read_entity<T: 'static, R>(
        &self,
        handle: &Entity<T>,
        read: impl FnOnce(&T, &App) -> R,
    ) -> Self::Result<R>;
    fn update_window<T, F>(&mut self, window: AnyWindowHandle, f: F) -> Result<T>
    where
        F: FnOnce(AnyView, &mut Window, &mut App) -> T;
    fn background_spawn<R>(
        &self,
        future: impl std::future::Future<Output = R> + Send + 'static,
    ) -> Task<R>
    where
        R: Send + 'static;
}

/// What can also update an entity with its window.
pub trait VisualContext: AppContext {
    fn update_window_entity<T: 'static, R>(
        &mut self,
        entity: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Window, &mut Context<T>) -> R,
    ) -> Self::Result<R>;
}

/// Marks a type an entity emits events of.
pub trait EventEmitter<E: Any>: 'static {}

/// A global value.
pub trait Global: 'static {}

/// The context of an entity's update: the app, and which entity.
pub struct Context<'a, T> {
    app: &'a mut App,
    entity: WeakEntity<T>,
}

impl<T> Deref for Context<'_, T> {
    type Target = App;
    fn deref(&self) -> &App {
        self.app
    }
}
impl<T> DerefMut for Context<'_, T> {
    fn deref_mut(&mut self) -> &mut App {
        self.app
    }
}

impl<'a, T: 'static> Context<'a, T> {
    pub(crate) fn new_context(app: &'a mut App, entity: WeakEntity<T>) -> Self {
        Context { app, entity }
    }
    pub fn entity_id(&self) -> EntityId {
        self.entity.id
    }
    pub fn entity(&self) -> Entity<T> {
        self.entity
            .upgrade()
            .expect("the entity being updated is alive")
    }
    pub fn weak_entity(&self) -> WeakEntity<T> {
        self.entity.clone()
    }
    /// Re-renders the windows that show this entity and wakes its
    /// observers.
    pub fn notify(&mut self) {
        let id = self.entity.id;
        self.app.notify(id);
    }
    /// Emits an event to the entity's subscribers.
    pub fn emit<E: Any>(&mut self, event: E)
    where
        T: EventEmitter<E>,
    {
        let id = self.entity.id;
        self.app.pending.push_back(Effect::Emit {
            emitter: id,
            event_type: TypeId::of::<E>(),
            event: Box::new(event),
        });
    }

    /// A handler for an element's event that updates this entity.
    pub fn listener<E: ?Sized>(
        &self,
        f: impl Fn(&mut T, &E, &mut Window, &mut Context<T>) + 'static,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        let view = self.entity.clone();
        move |e: &E, window: &mut Window, cx: &mut App| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |view, cx| f(view, e, window, cx));
            }
        }
    }

    /// Calls `f` with this entity after the current effects.
    pub fn defer_in(
        &mut self,
        window: &Window,
        f: impl FnOnce(&mut T, &mut Window, &mut Context<T>) + 'static,
    ) {
        let view = self.entity.clone();
        let window_id = window.id;
        self.app.defer(move |cx| {
            if let Some(view) = view.upgrade() {
                cx.with_window(window_id, |window, cx| {
                    view.update(cx, |v, cx| f(v, window, cx));
                });
            }
        });
    }

    pub fn on_next_frame(
        &mut self,
        window: &mut Window,
        f: impl FnOnce(&mut T, &mut Window, &mut Context<T>) + 'static,
    ) {
        let view = self.entity.clone();
        window.on_next_frame(move |window, cx| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |v, cx| f(v, window, cx));
            }
        });
    }

    pub fn spawn<AsyncFn, R>(&mut self, f: AsyncFn) -> Task<R>
    where
        T: 'static,
        AsyncFn: AsyncFnOnce(WeakEntity<T>, &mut AsyncApp) -> R + 'static,
        R: 'static,
    {
        let this = self.entity.clone();
        let mut cx = AsyncApp::new();
        self.app
            .foreground
            .spawn(async move { f(this, &mut cx).await })
    }

    pub fn spawn_in<AsyncFn, R>(&mut self, window: &Window, f: AsyncFn) -> Task<R>
    where
        AsyncFn: AsyncFnOnce(WeakEntity<T>, &mut AsyncWindowContext) -> R + 'static,
        R: 'static,
    {
        let this = self.entity.clone();
        let mut cx = AsyncWindowContext {
            app: AsyncApp::new(),
            window: window.id,
        };
        self.app
            .foreground
            .spawn(async move { f(this, &mut cx).await })
    }

    pub fn observe<W: 'static>(
        &mut self,
        entity: &Entity<W>,
        mut on_notify: impl FnMut(&mut T, Entity<W>, &mut Context<T>) + 'static,
    ) -> Subscription {
        let this = self.entity.clone();
        let observed = entity.downgrade();
        self.app.observe_internal(entity.entity_id(), move |cx| {
            let (Some(this), Some(observed)) = (this.upgrade(), observed.upgrade()) else {
                return false;
            };
            this.update(cx, |this, cx| on_notify(this, observed, cx));
            true
        })
    }

    pub fn observe_in<W: 'static>(
        &mut self,
        entity: &Entity<W>,
        window: &mut Window,
        mut on_notify: impl FnMut(&mut T, Entity<W>, &mut Window, &mut Context<T>) + 'static,
    ) -> Subscription {
        let this = self.entity.clone();
        let observed = entity.downgrade();
        let window_id = window.id;
        self.app.observe_internal(entity.entity_id(), move |cx| {
            let (Some(this), Some(observed)) = (this.upgrade(), observed.upgrade()) else {
                return false;
            };
            cx.with_window(window_id, |window, cx| {
                this.update(cx, |this, cx| on_notify(this, observed, window, cx))
            })
            .is_some()
                // Kept while its window is open, even if busy right now.
                || cx.window_open(window_id)
        })
    }

    pub fn subscribe<E: 'static, Evt: 'static>(
        &mut self,
        entity: &Entity<E>,
        mut on_event: impl FnMut(&mut T, Entity<E>, &Evt, &mut Context<T>) + 'static,
    ) -> Subscription
    where
        E: EventEmitter<Evt>,
    {
        let this = self.entity.clone();
        let emitter = entity.downgrade();
        self.app
            .subscribe_internal(entity.entity_id(), TypeId::of::<Evt>(), move |event, cx| {
                let (Some(this), Some(emitter)) = (this.upgrade(), emitter.upgrade()) else {
                    return false;
                };
                let event = event.downcast_ref::<Evt>().expect("event type");
                this.update(cx, |this, cx| on_event(this, emitter, event, cx));
                true
            })
    }

    pub fn subscribe_in<E: 'static, Evt: 'static>(
        &mut self,
        entity: &Entity<E>,
        window: &Window,
        mut on_event: impl FnMut(&mut T, &Entity<E>, &Evt, &mut Window, &mut Context<T>) + 'static,
    ) -> Subscription
    where
        E: EventEmitter<Evt>,
    {
        let this = self.entity.clone();
        let emitter = entity.downgrade();
        let window_id = window.id;
        self.app
            .subscribe_internal(entity.entity_id(), TypeId::of::<Evt>(), move |event, cx| {
                let (Some(this), Some(emitter)) = (this.upgrade(), emitter.upgrade()) else {
                    return false;
                };
                let event = event.downcast_ref::<Evt>().expect("event type");
                cx.with_window(window_id, |window, cx| {
                    this.update(cx, |this, cx| on_event(this, &emitter, event, window, cx))
                })
                .is_some()
                    || cx.window_open(window_id)
            })
    }

    /// Calls `f` when this entity is released.
    pub fn on_release(&mut self, f: impl FnOnce(&mut T, &mut App) + 'static) -> Subscription {
        let id = self.entity.id;
        self.app.on_release_internal(id, move |state, cx| {
            if let Some(state) = state.downcast_mut::<T>() {
                f(state, cx);
            }
        })
    }

    /// Calls `f` when another entity is released.
    pub fn observe_release<W: 'static>(
        &mut self,
        entity: &Entity<W>,
        f: impl FnOnce(&mut T, &mut W, &mut Context<T>) + 'static,
    ) -> Subscription {
        let this = self.entity.clone();
        self.app
            .on_release_internal(entity.entity_id(), move |state, cx| {
                if let (Some(this), Some(state)) = (this.upgrade(), state.downcast_mut::<W>()) {
                    this.update(cx, |this, cx| f(this, state, cx));
                }
            })
    }

    /// A focus handle (also on `App`).
    pub fn focus_handle(&mut self) -> FocusHandle {
        self.app.focus_handle()
    }
}

impl<T: 'static> AppContext for Context<'_, T> {
    type Result<U> = U;
    fn new<U: 'static>(&mut self, build: impl FnOnce(&mut Context<U>) -> U) -> Entity<U> {
        self.app.new(build)
    }
    fn update_entity<U: 'static, R>(
        &mut self,
        handle: &Entity<U>,
        update: impl FnOnce(&mut U, &mut Context<U>) -> R,
    ) -> R {
        self.app.update_entity(handle, update)
    }
    fn read_entity<U: 'static, R>(
        &self,
        handle: &Entity<U>,
        read: impl FnOnce(&U, &App) -> R,
    ) -> R {
        self.app.read_entity(handle, read)
    }
    fn update_window<R, F>(&mut self, window: AnyWindowHandle, f: F) -> Result<R>
    where
        F: FnOnce(AnyView, &mut Window, &mut App) -> R,
    {
        self.app.update_window(window, f)
    }
    fn background_spawn<R>(
        &self,
        future: impl std::future::Future<Output = R> + Send + 'static,
    ) -> Task<R>
    where
        R: Send + 'static,
    {
        self.app.background_spawn(future)
    }
}

// ---------------------------------------------------------------------------
// Subscriptions

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SubKind {
    Observe,
    Event,
    Release,
    Action,
    WindowClosed,
    Keystroke,
    FocusChange,
}

/// Keeps a callback registered while it lives.
#[must_use]
pub struct Subscription {
    unsubscribe: Option<Box<dyn FnOnce()>>,
}

impl Subscription {
    pub fn new(unsubscribe: impl FnOnce() + 'static) -> Self {
        Subscription {
            unsubscribe: Some(Box::new(unsubscribe)),
        }
    }
    /// Keeps the callback for the app's lifetime.
    pub fn detach(mut self) {
        self.unsubscribe.take();
    }
    pub fn join(mut a: Subscription, mut b: Subscription) -> Subscription {
        let (a, b) = (a.unsubscribe.take(), b.unsubscribe.take());
        Subscription::new(move || {
            if let Some(a) = a {
                a()
            }
            if let Some(b) = b {
                b()
            }
        })
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(f) = self.unsubscribe.take() {
            f();
        }
    }
}

type Unsubscribed = Rc<RefCell<HashSet<(SubKind, u64)>>>;

pub(crate) enum Effect {
    Notify(EntityId),
    Emit {
        emitter: EntityId,
        event_type: TypeId,
        event: Box<dyn Any>,
    },
    Defer(Box<dyn FnOnce(&mut App)>),
    FocusChanged(WindowId),
}

type ObserverFn = Box<dyn FnMut(&mut App) -> bool>;
type EventFn = Box<dyn FnMut(&dyn Any, &mut App) -> bool>;
type ReleaseFn = Box<dyn FnOnce(&mut dyn Any, &mut App)>;
pub(crate) type GlobalActionFn = Rc<dyn Fn(&dyn Action, DispatchPhase, &mut App)>;

// ---------------------------------------------------------------------------
// App

/// The application: every entity, window and callback.
pub struct App {
    next_id: u64,
    entities: HashMap<EntityId, Option<Box<dyn Any>>>,
    entity_types: HashMap<EntityId, &'static str>,
    dropped: Rc<RefCell<Vec<EntityId>>>,
    observers: HashMap<EntityId, Vec<(u64, ObserverFn)>>,
    subscribers: HashMap<EntityId, Vec<(u64, TypeId, EventFn)>>,
    release_handlers: HashMap<EntityId, Vec<(u64, ReleaseFn)>>,
    unsubscribed: Unsubscribed,
    pub(crate) pending: VecDeque<Effect>,
    update_depth: usize,
    flushing: bool,
    globals: HashMap<TypeId, Box<dyn Any>>,
    pub(crate) keymap: Rc<RefCell<Keymap>>,
    pub(crate) global_action_listeners: HashMap<TypeId, Vec<(u64, GlobalActionFn)>>,
    pub(crate) windows: Vec<(WindowId, Option<Box<Window>>)>,
    pub(crate) next_window_id: u64,
    pub(crate) window_closed: Vec<(u64, Rc<dyn Fn(&mut App)>)>,
    pub(crate) keystroke_observers: Vec<(
        u64,
        Rc<dyn Fn(&crate::events::KeystrokeEvent, &mut Window, &mut App)>,
    )>,
    pub(crate) platform_ops: Vec<PlatformOp>,
    pub(crate) focus_ids: u64,
    pub(crate) text_system: std::sync::Arc<TextSystem>,
    pub(crate) foreground: ForegroundExecutor,
    pub(crate) background: BackgroundExecutor,
    pub(crate) clipboard: Option<ClipboardItem>,
    pub(crate) menus: Vec<Menu>,
    pub(crate) asset_source: Option<Rc<dyn crate::platform::AssetSource>>,
    pub(crate) svg_renderer: crate::paint::SvgRenderer,
    pub(crate) quitting: bool,
    pub(crate) open_urls: Vec<String>,
    pub(crate) on_open_urls: Option<Rc<dyn Fn(Vec<String>)>>,
    pub(crate) active_drag: Option<crate::elements::ActiveDrag>,
    pub(crate) propagate_event: bool,
    pub(crate) headless: bool,
    pub(crate) prompts: VecDeque<crate::platform::PendingPrompt>,
    pub(crate) path_prompts: VecDeque<crate::platform::PendingPathPrompt>,
}

thread_local! {
    static APP: RefCell<Option<Box<App>>> = const { RefCell::new(None) };
    static IN_APP: Cell<bool> = const { Cell::new(false) };
}

/// Installs the app of this thread.
pub(crate) fn install_app(app: App) {
    APP.with(|a| *a.borrow_mut() = Some(Box::new(app)));
}

/// Takes the app of this thread out (tests, shutdown).
pub(crate) fn take_app() -> Option<Box<App>> {
    APP.with(|a| a.borrow_mut().take())
}

/// Whether the app is in use right now (a nested call would deadlock).
pub(crate) fn app_busy() -> bool {
    IN_APP.with(Cell::get)
}

/// Runs `f` with the app of this thread. Panics when there is none or when
/// it is already in use.
pub(crate) fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| {
        let mut slot = cell.try_borrow_mut().ok()?;
        let app = slot.as_mut()?;
        IN_APP.with(|b| b.set(true));
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                IN_APP.with(|b| b.set(false));
            }
        }
        let _reset = Reset;
        let r = f(app);
        app.flush_effects();
        Some(r)
    })
}

impl App {
    pub(crate) fn new_app(headless: bool) -> App {
        App {
            next_id: 1,
            entities: HashMap::new(),
            entity_types: HashMap::new(),
            dropped: Rc::default(),
            observers: HashMap::new(),
            subscribers: HashMap::new(),
            release_handlers: HashMap::new(),
            unsubscribed: Rc::default(),
            pending: VecDeque::new(),
            update_depth: 0,
            flushing: false,
            globals: HashMap::new(),
            keymap: Rc::default(),
            global_action_listeners: HashMap::new(),
            windows: Vec::new(),
            next_window_id: 1,
            window_closed: Vec::new(),
            keystroke_observers: Vec::new(),
            platform_ops: Vec::new(),
            focus_ids: 0,
            text_system: TextSystem::shared().clone(),
            foreground: ForegroundExecutor::new(),
            background: BackgroundExecutor::new(),
            clipboard: None,
            menus: Vec::new(),
            asset_source: None,
            svg_renderer: crate::paint::SvgRenderer::default(),
            quitting: false,
            open_urls: Vec::new(),
            on_open_urls: None,
            active_drag: None,
            propagate_event: true,
            headless,
            prompts: VecDeque::new(),
            path_prompts: VecDeque::new(),
        }
    }

    fn next_sub(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    // --- Entities ---

    pub fn new<T: 'static>(&mut self, build: impl FnOnce(&mut Context<T>) -> T) -> Entity<T> {
        self.next_id += 1;
        let id = EntityId(self.next_id);
        let rc = Rc::new(EntityRc {
            id,
            dropped: self.dropped.clone(),
        });
        let entity: Entity<T> = Entity {
            rc,
            _p: PhantomData,
        };
        self.entities.insert(id, None);
        self.entity_types.insert(id, std::any::type_name::<T>());
        self.update_depth += 1;
        let state = build(&mut Context::new_context(self, entity.downgrade()));
        self.update_depth -= 1;
        self.entities.insert(id, Some(Box::new(state)));
        if self.update_depth == 0 {
            self.flush_effects();
        }
        entity
    }

    pub(crate) fn read_entity_ref<T: 'static>(&self, entity: &Entity<T>) -> &T {
        match self.entities.get(&entity.entity_id()) {
            Some(Some(state)) => state.downcast_ref::<T>().expect("entity type"),
            Some(None) => panic!(
                "cannot read {} while it is being updated",
                std::any::type_name::<T>()
            ),
            None => panic!("{} was released", std::any::type_name::<T>()),
        }
    }

    pub fn update_entity<T: 'static, R>(
        &mut self,
        entity: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> R {
        let id = entity.entity_id();
        let mut state = match self.entities.get_mut(&id).and_then(Option::take) {
            Some(state) => state,
            None => panic!(
                "cannot update {} while it is already being updated",
                std::any::type_name::<T>()
            ),
        };
        self.update_depth += 1;
        let r = update(
            state.downcast_mut::<T>().expect("entity type"),
            &mut Context::new_context(self, entity.downgrade()),
        );
        self.update_depth -= 1;
        if let Some(slot) = self.entities.get_mut(&id) {
            *slot = Some(state);
        }
        if self.update_depth == 0 {
            self.flush_effects();
        }
        r
    }

    pub fn read_entity<T: 'static, R>(
        &self,
        entity: &Entity<T>,
        read: impl FnOnce(&T, &App) -> R,
    ) -> R {
        read(self.read_entity_ref(entity), self)
    }

    /// Runs `f` as one update: effects are flushed after it.
    pub fn update<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> R {
        self.update_depth += 1;
        let r = f(self);
        self.update_depth -= 1;
        if self.update_depth == 0 {
            self.flush_effects();
        }
        r
    }

    pub fn notify(&mut self, entity_id: EntityId) {
        if !self
            .pending
            .iter()
            .any(|e| matches!(e, Effect::Notify(id) if *id == entity_id))
        {
            self.pending.push_back(Effect::Notify(entity_id));
        }
        for (_, window) in &mut self.windows {
            if let Some(w) = window {
                w.dirty = true;
            }
        }
        self.mark_dirty();
    }

    /// Asks every window to render again.
    pub fn refresh_windows(&mut self) {
        for (_, window) in &mut self.windows {
            if let Some(w) = window {
                w.dirty = true;
            }
        }
        self.mark_dirty();
    }

    pub(crate) fn mark_dirty(&mut self) {
        crate::host::request_frame();
    }

    pub fn defer(&mut self, f: impl FnOnce(&mut App) + 'static) {
        self.pending.push_back(Effect::Defer(Box::new(f)));
    }

    pub(crate) fn observe_internal(
        &mut self,
        id: EntityId,
        f: impl FnMut(&mut App) -> bool + 'static,
    ) -> Subscription {
        let sub = self.next_sub();
        self.observers
            .entry(id)
            .or_default()
            .push((sub, Box::new(f)));
        self.subscription(SubKind::Observe, sub)
    }

    pub(crate) fn subscribe_internal(
        &mut self,
        id: EntityId,
        event_type: TypeId,
        f: impl FnMut(&dyn Any, &mut App) -> bool + 'static,
    ) -> Subscription {
        let sub = self.next_sub();
        self.subscribers
            .entry(id)
            .or_default()
            .push((sub, event_type, Box::new(f)));
        self.subscription(SubKind::Event, sub)
    }

    pub(crate) fn on_release_internal(
        &mut self,
        id: EntityId,
        f: impl FnOnce(&mut dyn Any, &mut App) + 'static,
    ) -> Subscription {
        let sub = self.next_sub();
        self.release_handlers
            .entry(id)
            .or_default()
            .push((sub, Box::new(f)));
        self.subscription(SubKind::Release, sub)
    }

    pub(crate) fn subscription(&self, kind: SubKind, sub: u64) -> Subscription {
        let unsubscribed = Rc::downgrade(&self.unsubscribed);
        Subscription::new(move || {
            if let Some(u) = unsubscribed.upgrade() {
                if let Ok(mut u) = u.try_borrow_mut() {
                    u.insert((kind, sub));
                }
            }
        })
    }

    pub(crate) fn is_unsubscribed(&self, kind: SubKind, sub: u64) -> bool {
        self.unsubscribed.borrow().contains(&(kind, sub))
    }

    pub fn observe<W: 'static>(
        &mut self,
        entity: &Entity<W>,
        mut on_notify: impl FnMut(Entity<W>, &mut App) + 'static,
    ) -> Subscription {
        let observed = entity.downgrade();
        self.observe_internal(entity.entity_id(), move |cx| {
            let Some(observed) = observed.upgrade() else {
                return false;
            };
            on_notify(observed, cx);
            true
        })
    }

    pub fn subscribe<E: 'static, Evt: 'static>(
        &mut self,
        entity: &Entity<E>,
        mut on_event: impl FnMut(Entity<E>, &Evt, &mut App) + 'static,
    ) -> Subscription
    where
        E: EventEmitter<Evt>,
    {
        let emitter = entity.downgrade();
        self.subscribe_internal(entity.entity_id(), TypeId::of::<Evt>(), move |event, cx| {
            let Some(emitter) = emitter.upgrade() else {
                return false;
            };
            on_event(
                emitter,
                event.downcast_ref::<Evt>().expect("event type"),
                cx,
            );
            true
        })
    }

    pub fn on_release<T: 'static>(
        &mut self,
        entity: &Entity<T>,
        f: impl FnOnce(&mut T, &mut App) + 'static,
    ) -> Subscription {
        self.on_release_internal(entity.entity_id(), move |state, cx| {
            if let Some(state) = state.downcast_mut::<T>() {
                f(state, cx);
            }
        })
    }

    /// Runs queued effects until there are none.
    pub(crate) fn flush_effects(&mut self) {
        if self.flushing {
            return;
        }
        self.flushing = true;
        loop {
            self.release_dropped();
            self.pending.extend(crate::host::take_effects());
            let Some(effect) = self.pending.pop_front() else {
                break;
            };
            match effect {
                Effect::Notify(id) => {
                    if let Some(mut list) = self.observers.remove(&id) {
                        let mut kept = Vec::with_capacity(list.len());
                        for (sub, mut f) in list.drain(..) {
                            if self.is_unsubscribed(SubKind::Observe, sub) {
                                continue;
                            }
                            if f(self) {
                                kept.push((sub, f));
                            }
                        }
                        let added = self.observers.remove(&id).unwrap_or_default();
                        kept.extend(added);
                        if !kept.is_empty() {
                            self.observers.insert(id, kept);
                        }
                    }
                }
                Effect::Emit {
                    emitter,
                    event_type,
                    event,
                } => {
                    if let Some(mut list) = self.subscribers.remove(&emitter) {
                        let mut kept = Vec::with_capacity(list.len());
                        for (sub, ty, mut f) in list.drain(..) {
                            if self.is_unsubscribed(SubKind::Event, sub) {
                                continue;
                            }
                            if ty != event_type || f(&*event, self) {
                                kept.push((sub, ty, f));
                            }
                        }
                        let added = self.subscribers.remove(&emitter).unwrap_or_default();
                        kept.extend(added);
                        if !kept.is_empty() {
                            self.subscribers.insert(emitter, kept);
                        }
                    }
                }
                Effect::Defer(f) => f(self),
                Effect::FocusChanged(window_id) => {
                    self.with_window(window_id, |window, cx| window.notify_focus_listeners(cx));
                }
            }
        }
        self.flushing = false;
    }

    fn release_dropped(&mut self) {
        loop {
            let dropped: Vec<EntityId> = std::mem::take(&mut *self.dropped.borrow_mut());
            if dropped.is_empty() {
                break;
            }
            for id in dropped {
                let state = self.entities.remove(&id);
                self.entity_types.remove(&id);
                self.observers.remove(&id);
                self.subscribers.remove(&id);
                let handlers = self.release_handlers.remove(&id).unwrap_or_default();
                if let Some(Some(mut state)) = state {
                    for (sub, f) in handlers {
                        if !self.is_unsubscribed(SubKind::Release, sub) {
                            f(&mut *state, self);
                        }
                    }
                    drop(state);
                }
            }
        }
    }

    // --- Globals ---

    pub fn set_global<G: Global>(&mut self, global: G) {
        self.globals.insert(TypeId::of::<G>(), Box::new(global));
    }
    pub fn global<G: Global>(&self) -> &G {
        self.try_global().expect("the global is set")
    }
    pub fn try_global<G: Global>(&self) -> Option<&G> {
        self.globals
            .get(&TypeId::of::<G>())
            .and_then(|g| g.downcast_ref())
    }
    pub fn has_global<G: Global>(&self) -> bool {
        self.globals.contains_key(&TypeId::of::<G>())
    }
    pub fn global_mut<G: Global>(&mut self) -> &mut G {
        self.globals
            .get_mut(&TypeId::of::<G>())
            .and_then(|g| g.downcast_mut())
            .expect("the global is set")
    }
    pub fn default_global<G: Global + Default>(&mut self) -> &mut G {
        self.globals
            .entry(TypeId::of::<G>())
            .or_insert_with(|| Box::new(G::default()))
            .downcast_mut()
            .unwrap()
    }
    pub fn update_global<G: Global, R>(&mut self, f: impl FnOnce(&mut G, &mut App) -> R) -> R {
        let mut g = self
            .globals
            .remove(&TypeId::of::<G>())
            .expect("the global is set");
        let r = f(g.downcast_mut().unwrap(), self);
        self.globals.insert(TypeId::of::<G>(), g);
        r
    }

    // --- Keys and actions ---

    pub fn bind_keys(&mut self, bindings: impl IntoIterator<Item = KeyBinding>) {
        self.keymap.borrow_mut().add_bindings(bindings);
        self.platform_ops.push(PlatformOp::RefreshMenus);
    }
    pub fn clear_key_bindings(&mut self) {
        self.keymap.borrow_mut().clear();
    }
    pub fn key_bindings(&self) -> Rc<RefCell<Keymap>> {
        self.keymap.clone()
    }

    /// Handles an action wherever it is dispatched (after the focused
    /// elements' handlers).
    pub fn on_action<A: Action>(&mut self, listener: impl Fn(&A, &mut App) + 'static) {
        let sub = self.next_sub();
        self.global_action_listeners
            .entry(TypeId::of::<A>())
            .or_default()
            .push((
                sub,
                Rc::new(move |action: &dyn Action, phase, cx: &mut App| {
                    if phase == DispatchPhase::Bubble {
                        if let Some(a) = action.as_any().downcast_ref::<A>() {
                            cx.propagate_event = false;
                            listener(a, cx);
                        }
                    }
                }),
            ));
    }

    /// Dispatches an action to the focused element of the active window
    /// (or the app's own handlers).
    pub fn dispatch_action(&mut self, action: &dyn Action) {
        if let Some(window_id) = self.active_window().map(|w| w.window_id()) {
            let action = action.boxed_clone();
            self.with_window(window_id, |window, cx| window.dispatch_action(action, cx));
        } else {
            self.dispatch_global_action(action);
        }
    }

    pub(crate) fn dispatch_global_action(&mut self, action: &dyn Action) {
        let listeners: Vec<GlobalActionFn> = self
            .global_action_listeners
            .get(&action.action_type())
            .map(|l| l.iter().map(|(_, f)| f.clone()).collect())
            .unwrap_or_default();
        for f in listeners.iter().rev() {
            self.propagate_event = true;
            f(action, DispatchPhase::Bubble, self);
            if !self.propagate_event {
                break;
            }
        }
    }

    pub fn stop_propagation(&mut self) {
        self.propagate_event = false;
    }
    pub fn propagate(&mut self) {
        self.propagate_event = true;
    }

    pub fn observe_keystrokes(
        &mut self,
        f: impl Fn(&crate::events::KeystrokeEvent, &mut Window, &mut App) + 'static,
    ) -> Subscription {
        let sub = self.next_sub();
        self.keystroke_observers.push((sub, Rc::new(f)));
        self.subscription(SubKind::Keystroke, sub)
    }

    // --- Focus ---

    pub fn focus_handle(&mut self) -> FocusHandle {
        self.focus_ids += 1;
        FocusHandle::new(FocusId(self.focus_ids))
    }

    // --- Windows ---

    pub fn open_window<V: 'static + Render>(
        &mut self,
        options: WindowOptions,
        build_root_view: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
    ) -> Result<WindowHandle<V>> {
        let id = WindowId(self.next_window_id);
        self.next_window_id += 1;
        let mut window = Box::new(Window::new(id, options, self));
        let root = build_root_view(&mut window, self);
        window.root = Some(AnyView::from(root.clone()));
        let title = window.title.clone();
        let bounds = window.bounds;
        self.windows.push((id, Some(window)));
        self.platform_ops
            .push(PlatformOp::OpenWindow { id, title, bounds });
        self.refresh_windows();
        Ok(WindowHandle::new(id))
    }

    /// Runs `f` with a window leased out of the app.
    pub(crate) fn with_window<R>(
        &mut self,
        id: WindowId,
        f: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> Option<R> {
        let slot = self.windows.iter_mut().find(|(w, _)| *w == id)?;
        let mut window = slot.1.take()?;
        // The effects are flushed once the window is back: their handlers
        // (`subscribe_in`, `observe_in`…) need it.
        self.update_depth += 1;
        let r = f(&mut window, self);
        self.update_depth -= 1;
        if let Some(slot) = self.windows.iter_mut().find(|(w, _)| *w == id) {
            if window.removed {
                self.windows.retain(|(w, _)| *w != id);
                self.platform_ops.push(PlatformOp::CloseWindow(id));
                let closed: Vec<_> = self.window_closed.iter().map(|(_, f)| f.clone()).collect();
                for f in closed {
                    f(self);
                }
                if self.windows.is_empty() {
                    self.platform_ops.push(PlatformOp::LastWindowClosed);
                }
            } else {
                slot.1 = Some(window);
            }
        }
        if self.update_depth == 0 {
            self.flush_effects();
        }
        Some(r)
    }

    /// Whether the window is open (even while it is being updated).
    pub(crate) fn window_open(&self, id: WindowId) -> bool {
        self.windows.iter().any(|(w, _)| *w == id)
    }

    pub fn update_window<T, F>(&mut self, handle: AnyWindowHandle, f: F) -> Result<T>
    where
        F: FnOnce(AnyView, &mut Window, &mut App) -> T,
    {
        self.with_window(handle.window_id(), |window, cx| {
            let root = window.root.clone().expect("a root view");
            f(root, window, cx)
        })
        .ok_or_else(|| Error("the window is closed".into()))
    }

    pub fn windows(&self) -> Vec<AnyWindowHandle> {
        self.windows
            .iter()
            .map(|(id, w)| {
                let ty = w
                    .as_ref()
                    .and_then(|w| w.root.as_ref().map(|r| r.entity_type()));
                AnyWindowHandle::new(*id, ty.unwrap_or(TypeId::of::<()>()))
            })
            .collect()
    }

    pub fn active_window(&self) -> Option<AnyWindowHandle> {
        let active = self
            .windows
            .iter()
            .filter_map(|(id, w)| w.as_ref().map(|w| (*id, w)))
            .max_by_key(|(_, w)| w.activated_at)
            .map(|(id, _)| id)
            .or_else(|| self.windows.last().map(|(id, _)| *id))?;
        Some(
            self.windows()
                .into_iter()
                .find(|h| h.window_id() == active)
                .unwrap_or(AnyWindowHandle::new(active, TypeId::of::<()>())),
        )
    }

    pub fn on_window_closed(&mut self, f: impl Fn(&mut App) + 'static) -> Subscription {
        let sub = self.next_sub();
        self.window_closed.push((sub, Rc::new(f)));
        self.subscription(SubKind::WindowClosed, sub)
    }

    // --- Platform ---

    pub fn text_system(&self) -> &std::sync::Arc<TextSystem> {
        &self.text_system
    }
    pub fn svg_renderer(&self) -> crate::paint::SvgRenderer {
        self.svg_renderer.clone()
    }
    pub fn background_executor(&self) -> &BackgroundExecutor {
        &self.background
    }
    pub fn foreground_executor(&self) -> &ForegroundExecutor {
        &self.foreground
    }
    pub fn background_spawn<R: Send + 'static>(
        &self,
        future: impl std::future::Future<Output = R> + Send + 'static,
    ) -> Task<R> {
        self.background.spawn(future)
    }
    pub fn spawn<AsyncFn, R>(&self, f: AsyncFn) -> Task<R>
    where
        AsyncFn: AsyncFnOnce(&mut AsyncApp) -> R + 'static,
        R: 'static,
    {
        let mut cx = AsyncApp::new();
        self.foreground.spawn(async move { f(&mut cx).await })
    }

    pub fn quit(&mut self) {
        self.quitting = true;
        self.platform_ops.push(PlatformOp::Quit);
    }
    pub fn activate(&mut self, ignoring_other_apps: bool) {
        self.platform_ops
            .push(PlatformOp::Activate(ignoring_other_apps));
    }
    pub fn hide(&mut self) {
        self.platform_ops.push(PlatformOp::Hide);
    }
    pub fn open_url(&mut self, url: &str) {
        self.open_urls.push(url.to_string());
        self.platform_ops.push(PlatformOp::OpenUrl(url.to_string()));
    }
    pub fn reveal_path(&mut self, path: &std::path::Path) {
        self.platform_ops
            .push(PlatformOp::RevealPath(path.to_path_buf()));
    }
    pub fn write_to_clipboard(&mut self, item: ClipboardItem) {
        if !self.headless {
            crate::platform::clipboard_write(&item);
        }
        self.clipboard = Some(item);
    }
    /// Frees an image the app made. PrismSDK holds pictures as data URLs
    /// that go with their last use: nothing to free here.
    pub fn drop_image(
        &mut self,
        _image: std::sync::Arc<crate::paint::RenderImage>,
        _window: Option<&mut Window>,
    ) {
    }

    pub fn read_from_clipboard(&self) -> Option<ClipboardItem> {
        if self.headless {
            return self.clipboard.clone();
        }
        crate::platform::clipboard_read().or_else(|| self.clipboard.clone())
    }
    pub fn set_menus(&mut self, menus: Vec<Menu>) {
        self.menus = menus;
        self.platform_ops.push(PlatformOp::RefreshMenus);
    }
    pub fn prompt_for_paths(
        &mut self,
        options: PathPromptOptions,
    ) -> futures::channel::oneshot::Receiver<Result<Option<Vec<PathBuf>>>> {
        let (tx, rx) = futures::channel::oneshot::channel();
        if self.headless {
            self.path_prompts
                .push_back(crate::platform::PendingPathPrompt::Open(options, tx));
        } else {
            self.platform_ops.push(PlatformOp::PickPaths(options, tx));
        }
        rx
    }
    pub fn prompt_for_new_path(
        &mut self,
        directory: &std::path::Path,
        suggested_name: Option<&str>,
    ) -> futures::channel::oneshot::Receiver<Result<Option<PathBuf>>> {
        let (tx, rx) = futures::channel::oneshot::channel();
        if self.headless {
            self.path_prompts
                .push_back(crate::platform::PendingPathPrompt::Save(
                    directory.to_path_buf(),
                    suggested_name.map(str::to_string),
                    tx,
                ));
        } else {
            self.platform_ops.push(PlatformOp::SavePath(
                directory.to_path_buf(),
                suggested_name.map(str::to_string),
                tx,
            ));
        }
        rx
    }
    pub fn has_active_drag(&self) -> bool {
        self.active_drag.is_some()
    }
    pub fn stop_active_drag(&mut self, window: &mut Window) -> bool {
        let had = self.active_drag.take().is_some();
        if had {
            window.refresh();
        }
        had
    }
    pub fn on_open_urls(&mut self, f: impl Fn(Vec<String>) + 'static) {
        self.on_open_urls = Some(Rc::new(f));
    }
    pub fn refresh(&mut self) {
        self.refresh_windows();
    }
    pub fn asset_source(&self) -> Option<Rc<dyn crate::platform::AssetSource>> {
        self.asset_source.clone()
    }
}

impl AppContext for App {
    type Result<T> = T;
    fn new<T: 'static>(&mut self, build: impl FnOnce(&mut Context<T>) -> T) -> Entity<T> {
        App::new(self, build)
    }
    fn update_entity<T: 'static, R>(
        &mut self,
        handle: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> R {
        App::update_entity(self, handle, update)
    }
    fn read_entity<T: 'static, R>(
        &self,
        handle: &Entity<T>,
        read: impl FnOnce(&T, &App) -> R,
    ) -> R {
        App::read_entity(self, handle, read)
    }
    fn update_window<T, F>(&mut self, window: AnyWindowHandle, f: F) -> Result<T>
    where
        F: FnOnce(AnyView, &mut Window, &mut App) -> T,
    {
        App::update_window(self, window, f)
    }
    fn background_spawn<R>(
        &self,
        future: impl std::future::Future<Output = R> + Send + 'static,
    ) -> Task<R>
    where
        R: Send + 'static,
    {
        App::background_spawn(self, future)
    }
}

// ---------------------------------------------------------------------------
// Asynchronous contexts

/// The app, across `.await` points: each call borrows it for its duration.
#[derive(Clone, Default)]
pub struct AsyncApp {
    _p: PhantomData<Rc<()>>,
}

impl AsyncApp {
    pub(crate) fn new() -> Self {
        AsyncApp { _p: PhantomData }
    }
    pub fn update<R>(&self, f: impl FnOnce(&mut App) -> R) -> Result<R> {
        let r =
            with_app(|cx| cx.update(f)).ok_or_else(|| Error("the app is gone or busy".into()))?;
        crate::host::after_async_update();
        Ok(r)
    }
    pub fn background_executor(&self) -> BackgroundExecutor {
        BackgroundExecutor::new()
    }
    pub fn foreground_executor(&self) -> ForegroundExecutor {
        ForegroundExecutor::new()
    }
    pub fn spawn<AsyncFn, R>(&self, f: AsyncFn) -> Task<R>
    where
        AsyncFn: AsyncFnOnce(&mut AsyncApp) -> R + 'static,
        R: 'static,
    {
        let mut cx = AsyncApp::new();
        ForegroundExecutor::new().spawn(async move { f(&mut cx).await })
    }
    pub fn open_window<V: 'static + Render>(
        &self,
        options: WindowOptions,
        build_root_view: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
    ) -> Result<WindowHandle<V>> {
        self.update(|cx| cx.open_window(options, build_root_view))?
    }
    pub fn refresh(&self) -> Result<()> {
        self.update(|cx| cx.refresh_windows())
    }
    pub fn read_global<G: Global, R>(&self, f: impl FnOnce(&G, &App) -> R) -> Result<R> {
        self.update(|cx| f(cx.global::<G>(), cx))
    }
    pub fn update_global<G: Global, R>(&self, f: impl FnOnce(&mut G, &mut App) -> R) -> Result<R> {
        self.update(|cx| cx.update_global(f))
    }
}

impl AppContext for AsyncApp {
    type Result<T> = Result<T>;
    fn new<T: 'static>(&mut self, build: impl FnOnce(&mut Context<T>) -> T) -> Result<Entity<T>> {
        self.update(|cx| cx.new(build))
    }
    fn update_entity<T: 'static, R>(
        &mut self,
        handle: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> Result<R> {
        self.update(|cx| cx.update_entity(handle, update))
    }
    fn read_entity<T: 'static, R>(
        &self,
        handle: &Entity<T>,
        read: impl FnOnce(&T, &App) -> R,
    ) -> Result<R> {
        self.update(|cx| cx.read_entity(handle, read))
    }
    fn update_window<T, F>(&mut self, window: AnyWindowHandle, f: F) -> Result<T>
    where
        F: FnOnce(AnyView, &mut Window, &mut App) -> T,
    {
        self.update(|cx| cx.update_window(window, f))?
    }
    fn background_spawn<R>(
        &self,
        future: impl std::future::Future<Output = R> + Send + 'static,
    ) -> Task<R>
    where
        R: Send + 'static,
    {
        BackgroundExecutor::new().spawn(future)
    }
}

/// The app and one window, across `.await` points.
#[derive(Clone)]
pub struct AsyncWindowContext {
    app: AsyncApp,
    window: WindowId,
}

impl Deref for AsyncWindowContext {
    type Target = AsyncApp;
    fn deref(&self) -> &AsyncApp {
        &self.app
    }
}
impl DerefMut for AsyncWindowContext {
    fn deref_mut(&mut self) -> &mut AsyncApp {
        &mut self.app
    }
}

impl AsyncWindowContext {
    pub fn window_handle(&self) -> AnyWindowHandle {
        AnyWindowHandle::new(self.window, TypeId::of::<()>())
    }
    pub fn update<R>(&mut self, f: impl FnOnce(&mut Window, &mut App) -> R) -> Result<R> {
        let id = self.window;
        self.app
            .update(|cx| cx.with_window(id, f))?
            .ok_or_else(|| Error("the window is closed".into()))
    }
    pub fn on_next_frame(&mut self, f: impl FnOnce(&mut Window, &mut App) + 'static) {
        self.update(|window, _| window.on_next_frame(f)).ok();
    }
}

impl AppContext for AsyncWindowContext {
    type Result<T> = Result<T>;
    fn new<T: 'static>(&mut self, build: impl FnOnce(&mut Context<T>) -> T) -> Result<Entity<T>> {
        self.app.new(build)
    }
    fn update_entity<T: 'static, R>(
        &mut self,
        handle: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> Result<R> {
        self.app.update_entity(handle, update)
    }
    fn read_entity<T: 'static, R>(
        &self,
        handle: &Entity<T>,
        read: impl FnOnce(&T, &App) -> R,
    ) -> Result<R> {
        self.app.read_entity(handle, read)
    }
    fn update_window<T, F>(&mut self, window: AnyWindowHandle, f: F) -> Result<T>
    where
        F: FnOnce(AnyView, &mut Window, &mut App) -> T,
    {
        self.app.update_window(window, f)
    }
    fn background_spawn<R>(
        &self,
        future: impl std::future::Future<Output = R> + Send + 'static,
    ) -> Task<R>
    where
        R: Send + 'static,
    {
        self.app.background_spawn(future)
    }
}

impl VisualContext for AsyncWindowContext {
    fn update_window_entity<T: 'static, R>(
        &mut self,
        entity: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Window, &mut Context<T>) -> R,
    ) -> Result<R> {
        self.update(|window, cx| entity.update(cx, |this, cx| update(this, window, cx)))
    }
}
