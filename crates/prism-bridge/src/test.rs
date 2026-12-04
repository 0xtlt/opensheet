//! A headless app for tests: windows render their element trees without a
//! native window, keystrokes and actions dispatch through the key contexts
//! and focus, and tasks run until they are parked. Element bounds come
//! from PrismSDK's native layout, which a headless app does not run: tests
//! that click at positions or read bounds need a window (see the README).

use crate::action::Action;
use crate::app::{
    App, AppContext, Context, Entity, Result, VisualContext, install_app, take_app, with_app,
};
use crate::elements::{AnyView, Render};
use crate::events::{
    KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PlatformInput,
};
use crate::executor::{BackgroundExecutor, Task};
use crate::geometry::{Bounds, Pixels, Point, Size};
use crate::platform::ClipboardItem;
use crate::window::{AnyWindowHandle, Window, WindowHandle, WindowId, WindowOptions};
use std::ops::{Deref, DerefMut};

/// Runs every task that can make progress, on this thread.
pub(crate) fn run_until_parked() {
    for _ in 0..10_000 {
        let ran = crate::executor::poll_foreground();
        let background =
            crate::executor::PENDING_BACKGROUND.load(std::sync::atomic::Ordering::SeqCst);
        if !ran && background == 0 {
            break;
        }
        if !ran {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    // Renders the windows that changed, like a frame.
    with_app(|app| {
        let ids: Vec<WindowId> = app.windows.iter().map(|(id, _)| *id).collect();
        for id in ids {
            app.with_window(id, |w, cx| {
                if w.dirty {
                    let _ = crate::host::build_window(w, cx);
                }
            });
        }
    });
}

/// The app of a test.
pub struct TestAppContext {
    _p: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl Default for TestAppContext {
    fn default() -> Self {
        Self::new()
    }
}

impl TestAppContext {
    pub fn new() -> Self {
        let app = App::new_app(true);
        crate::host::set_keymap(app.keymap.clone());
        install_app(app);
        TestAppContext {
            _p: std::marker::PhantomData,
        }
    }
    fn app<R>(&self, f: impl FnOnce(&mut App) -> R) -> R {
        with_app(|cx| cx.update(f)).expect("the test app")
    }
    pub fn update<R>(&self, f: impl FnOnce(&mut App) -> R) -> R {
        let r = self.app(f);
        run_until_parked();
        r
    }
    pub fn read<R>(&self, f: impl FnOnce(&App) -> R) -> R {
        self.app(|cx| f(cx))
    }
    pub fn executor(&self) -> BackgroundExecutor {
        BackgroundExecutor::new()
    }
    pub fn background_executor(&self) -> BackgroundExecutor {
        BackgroundExecutor::new()
    }
    pub fn run_until_parked(&mut self) {
        run_until_parked();
    }
    pub fn text_system(&self) -> std::sync::Arc<crate::text::TextSystem> {
        crate::text::TextSystem::shared().clone()
    }
    pub fn key_bindings(&self) -> std::rc::Rc<std::cell::RefCell<crate::action::Keymap>> {
        self.app(|cx| cx.key_bindings())
    }
    pub fn bind_keys(&self, bindings: impl IntoIterator<Item = crate::action::KeyBinding>) {
        self.app(|cx| cx.bind_keys(bindings))
    }
    pub fn write_to_clipboard(&self, item: ClipboardItem) {
        self.app(|cx| cx.write_to_clipboard(item))
    }
    pub fn read_from_clipboard(&self) -> Option<ClipboardItem> {
        self.app(|cx| cx.read_from_clipboard())
    }
    pub fn opened_url(&self) -> Option<String> {
        self.app(|cx| cx.open_urls.last().cloned())
    }
    pub fn windows(&self) -> Vec<AnyWindowHandle> {
        self.app(|cx| cx.windows())
    }
    pub fn active_window(&self) -> Option<AnyWindowHandle> {
        self.app(|cx| cx.active_window())
    }
    pub fn dispatch_action(&mut self, action: impl Action) {
        self.app(|cx| cx.dispatch_action(&action));
        run_until_parked();
    }
    pub fn open_window<V: Render>(
        &mut self,
        options: WindowOptions,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
    ) -> Result<WindowHandle<V>> {
        let r = self.app(|cx| cx.open_window(options, build));
        run_until_parked();
        r
    }

    /// Opens a window showing a new view; returns it and a context for the
    /// window.
    pub fn add_window_view<V: Render>(
        &mut self,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) -> (Entity<V>, &mut VisualTestContext) {
        let mut view = None;
        let handle = self
            .app(|cx| {
                cx.open_window(WindowOptions::default(), |window, cx| {
                    let v = cx.new(|cx| build(window, cx));
                    view = Some(v.clone());
                    v
                })
            })
            .expect("a window");
        run_until_parked();
        let cx = Box::leak(Box::new(VisualTestContext {
            cx: TestAppContext::handle(),
            window: handle.window_id(),
        }));
        (view.expect("the view"), cx)
    }

    pub fn add_empty_window(&mut self) -> &mut VisualTestContext {
        let (_, cx) = self.add_window_view(|_, _| EmptyView);
        cx
    }

    fn handle() -> Self {
        TestAppContext {
            _p: std::marker::PhantomData,
        }
    }

    pub fn has_pending_prompt(&self) -> bool {
        self.app(|cx| {
            cx.windows
                .iter()
                .any(|(_, w)| w.as_ref().is_some_and(|w| !w.pending_prompts.is_empty()))
        })
    }

    pub fn pending_prompt(&self) -> Option<(String, String)> {
        self.app(|cx| {
            cx.windows.iter().find_map(|(_, w)| {
                w.as_ref()
                    .and_then(|w| w.pending_prompts.first())
                    .map(|p| (p.message.clone(), p.detail.clone().unwrap_or_default()))
            })
        })
    }

    /// Answers the pending prompt with the button labelled `answer`.
    pub fn simulate_prompt_answer(&self, answer: &str) {
        self.app(|cx| {
            for (_, w) in cx.windows.iter_mut() {
                if let Some(w) = w.as_mut() {
                    if !w.pending_prompts.is_empty() {
                        let p = w.pending_prompts.remove(0);
                        let ix = p.answers.iter().position(|a| a == answer).unwrap_or(0);
                        let _ = p.tx.send(ix);
                        return;
                    }
                }
            }
            panic!("no prompt to answer");
        });
        run_until_parked();
    }

    pub fn did_prompt_for_new_path(&self) -> bool {
        self.app(|cx| {
            cx.path_prompts
                .iter()
                .any(|p| matches!(p, crate::platform::PendingPathPrompt::Save(..)))
        })
    }

    pub fn simulate_new_path_selection(
        &self,
        select: impl FnOnce(&std::path::Path) -> Option<std::path::PathBuf>,
    ) {
        self.app(|cx| {
            if let Some(ix) = cx
                .path_prompts
                .iter()
                .position(|p| matches!(p, crate::platform::PendingPathPrompt::Save(..)))
            {
                if let Some(crate::platform::PendingPathPrompt::Save(dir, _, tx)) =
                    cx.path_prompts.remove(ix)
                {
                    let _ = tx.send(Ok(select(&dir)));
                }
            }
        });
        run_until_parked();
    }

    pub fn prompt_for_paths(
        &self,
        options: crate::platform::PathPromptOptions,
    ) -> futures::channel::oneshot::Receiver<Result<Option<Vec<std::path::PathBuf>>>> {
        self.app(|cx| cx.prompt_for_paths(options))
    }

    pub fn spawn<AsyncFn, R>(&self, f: AsyncFn) -> Task<R>
    where
        AsyncFn: AsyncFnOnce(&mut crate::app::AsyncApp) -> R + 'static,
        R: 'static,
    {
        self.app(|cx| cx.spawn(f))
    }
}

impl Drop for TestAppContext {
    fn drop(&mut self) {}
}

impl AppContext for TestAppContext {
    type Result<T> = T;
    fn new<T: 'static>(&mut self, build: impl FnOnce(&mut Context<T>) -> T) -> Entity<T> {
        self.app(|cx| cx.new(build))
    }
    fn update_entity<T: 'static, R>(
        &mut self,
        handle: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> R {
        let r = self.app(|cx| cx.update_entity(handle, update));
        run_until_parked();
        r
    }
    fn read_entity<T: 'static, R>(
        &self,
        handle: &Entity<T>,
        read: impl FnOnce(&T, &App) -> R,
    ) -> R {
        self.app(|cx| cx.read_entity(handle, read))
    }
    fn update_window<T, F>(&mut self, window: AnyWindowHandle, f: F) -> Result<T>
    where
        F: FnOnce(AnyView, &mut Window, &mut App) -> T,
    {
        let r = self.app(|cx| cx.update_window(window, f));
        run_until_parked();
        r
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

/// A test's window.
pub struct VisualTestContext {
    cx: TestAppContext,
    window: WindowId,
}

impl Deref for VisualTestContext {
    type Target = TestAppContext;
    fn deref(&self) -> &TestAppContext {
        &self.cx
    }
}
impl DerefMut for VisualTestContext {
    fn deref_mut(&mut self) -> &mut TestAppContext {
        &mut self.cx
    }
}

impl VisualTestContext {
    pub fn window_handle(&self) -> AnyWindowHandle {
        AnyWindowHandle::new(self.window, std::any::TypeId::of::<()>())
    }

    /// Runs `f` with the window.
    pub fn update<R>(&mut self, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let id = self.window;
        let r = self
            .cx
            .app(|cx| cx.with_window(id, f))
            .expect("the window is open");
        run_until_parked();
        r
    }

    fn input(&mut self, input: PlatformInput) {
        let id = self.window;
        self.cx.app(|cx| {
            cx.with_window(id, |w, cx| match input {
                PlatformInput::KeyDown(e) => {
                    w.dispatch_key_down(e, cx);
                }
                PlatformInput::KeyUp(e) => w.dispatch_key_up(e, cx),
                PlatformInput::ModifiersChanged(e) => w.dispatch_modifiers_changed(e.modifiers, cx),
                other => w.dispatch_mouse(other, cx),
            });
        });
        run_until_parked();
    }

    /// Types keystrokes: `"cmd-s"`, `"a b enter"`.
    pub fn simulate_keystrokes(&mut self, keystrokes: &str) {
        for k in keystrokes.split_whitespace() {
            let mut keystroke = Keystroke::parse(k).expect("a keystroke");
            if keystroke.key_char.is_none()
                && !keystroke.modifiers.platform
                && !keystroke.modifiers.control
            {
                keystroke.key_char = match keystroke.key.as_str() {
                    "space" => Some(" ".into()),
                    k if k.chars().count() == 1 => Some(if keystroke.modifiers.shift {
                        k.to_uppercase()
                    } else {
                        k.to_string()
                    }),
                    _ => None,
                };
            }
            self.input(PlatformInput::KeyDown(KeyDownEvent {
                keystroke,
                is_held: false,
                prefer_character_input: false,
            }));
        }
    }

    /// Types text into the focused input.
    pub fn simulate_input(&mut self, input: &str) {
        let id = self.window;
        for ch in input.chars() {
            let s = ch.to_string();
            let keystroke = Keystroke {
                modifiers: Modifiers::default(),
                key: s.to_lowercase(),
                key_char: Some(s.clone()),
            };
            let handled_by_key = self.cx.app(|cx| {
                cx.with_window(id, |w, cx| {
                    w.dispatch_key_down(
                        KeyDownEvent {
                            keystroke,
                            is_held: false,
                            prefer_character_input: true,
                        },
                        cx,
                    )
                })
            });
            let _ = handled_by_key;
            run_until_parked();
        }
    }

    pub fn simulate_event(&mut self, event: impl Into<PlatformInput>) {
        self.input(event.into());
    }

    pub fn simulate_mouse_move(
        &mut self,
        position: Point<Pixels>,
        button: impl Into<Option<MouseButton>>,
        modifiers: Modifiers,
    ) {
        self.input(PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button: button.into(),
            modifiers,
        }));
    }

    pub fn simulate_mouse_down(
        &mut self,
        position: Point<Pixels>,
        button: MouseButton,
        modifiers: Modifiers,
    ) {
        self.input(PlatformInput::MouseDown(MouseDownEvent {
            button,
            position,
            modifiers,
            click_count: 1,
            first_mouse: false,
        }));
    }

    pub fn simulate_mouse_up(
        &mut self,
        position: Point<Pixels>,
        button: MouseButton,
        modifiers: Modifiers,
    ) {
        self.input(PlatformInput::MouseUp(MouseUpEvent {
            button,
            position,
            modifiers,
            click_count: 1,
        }));
    }

    pub fn simulate_click(&mut self, position: Point<Pixels>, modifiers: Modifiers) {
        self.simulate_mouse_down(position, MouseButton::Left, modifiers);
        self.simulate_mouse_up(position, MouseButton::Left, modifiers);
    }

    pub fn simulate_resize(&mut self, size: Size<Pixels>) {
        self.update(|w, _| {
            w.bounds.size = size;
            w.refresh();
        });
    }

    /// Where the element with `debug_selector(selector)` was laid out.
    pub fn debug_bounds(&mut self, selector: &'static str) -> Option<Bounds<Pixels>> {
        self.update(|w, _| {
            let key = *w.rendered.debug_bounds.get(selector)?;
            w.frames.borrow().get(&key).copied()
        })
    }

    pub fn dispatch_action(&mut self, action: impl Action) {
        let id = self.window;
        self.cx
            .app(|cx| cx.with_window(id, |w, cx| w.dispatch_action(action.boxed_clone(), cx)));
        run_until_parked();
    }

    pub fn focus<V: crate::window::Focusable>(&mut self, view: &Entity<V>) {
        self.update(|w, cx| {
            let h = view.read(cx).focus_handle(cx);
            w.focus(&h);
        });
    }

    pub fn draw<E: crate::elements::IntoElement>(
        &mut self,
        _origin: Point<Pixels>,
        _space: impl Into<Size<crate::style::AvailableSpace>>,
        _f: impl FnOnce(&mut Window, &mut App) -> E,
    ) {
        run_until_parked();
    }
}

impl AppContext for VisualTestContext {
    type Result<T> = T;
    fn new<T: 'static>(&mut self, build: impl FnOnce(&mut Context<T>) -> T) -> Entity<T> {
        self.cx.new(build)
    }
    fn update_entity<T: 'static, R>(
        &mut self,
        handle: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> R {
        self.cx.update_entity(handle, update)
    }
    fn read_entity<T: 'static, R>(
        &self,
        handle: &Entity<T>,
        read: impl FnOnce(&T, &App) -> R,
    ) -> R {
        self.cx.read_entity(handle, read)
    }
    fn update_window<T, F>(&mut self, window: AnyWindowHandle, f: F) -> Result<T>
    where
        F: FnOnce(AnyView, &mut Window, &mut App) -> T,
    {
        self.cx.update_window(window, f)
    }
    fn background_spawn<R>(
        &self,
        future: impl std::future::Future<Output = R> + Send + 'static,
    ) -> Task<R>
    where
        R: Send + 'static,
    {
        self.cx.background_spawn(future)
    }
}

impl VisualContext for VisualTestContext {
    fn update_window_entity<T: 'static, R>(
        &mut self,
        entity: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Window, &mut Context<T>) -> R,
    ) -> R {
        self.update(|window, cx| entity.update(cx, |this, cx| update(this, window, cx)))
    }
}

/// A view that shows nothing.
pub struct EmptyView;

impl Render for EmptyView {
    fn render(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> impl crate::elements::IntoElement {
        crate::elements::div()
    }
}

/// Ends a test: drops its app.
pub fn teardown() {
    drop(take_app());
}
