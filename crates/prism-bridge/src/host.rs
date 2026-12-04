//! The host: a PrismSDK application whose root view renders the GPUI-style
//! app, routes the native pointer, wheel and key events into it, and
//! carries out what it asks of the platform (menus, dialogs, the
//! clipboard, scrolling).

use crate::action::Keymap;
use crate::app::{App, Effect, install_app, with_app};
use crate::elements::{build_child, into_node};
use crate::events::{
    KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PlatformInput, ScrollDelta, ScrollWheelEvent, TouchPhase,
};
use crate::geometry::{Bounds, Pixels, Point, point, px, size};
use crate::platform::{AssetSource, Menu, MenuItem, PlatformOp};
use crate::window::{DispatchNode, Frame, Scope, Window, WindowId};
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context as TaskCx, Poll};
use std::time::{Duration, Instant};

thread_local! {
    static HOST: Cell<Option<prism::Entity<Host>>> = const { Cell::new(None) };
    static FRAME_REQUESTED: Cell<bool> = const { Cell::new(false) };
    static OPS: RefCell<Vec<PlatformOp>> = const { RefCell::new(Vec::new()) };
    static EFFECTS: RefCell<Vec<Effect>> = const { RefCell::new(Vec::new()) };
    static LAUNCH: RefCell<Option<Box<dyn FnOnce(&mut App)>>> = const { RefCell::new(None) };
    static TICK: Cell<u64> = const { Cell::new(1000) };
    static KEYMAP: RefCell<Option<Rc<RefCell<Keymap>>>> = const { RefCell::new(None) };
    static PRISM_ASYNC: RefCell<Option<prism::AsyncApp>> = const { RefCell::new(None) };
    static SHOWN_WINDOW: Cell<Option<WindowId>> = const { Cell::new(None) };
    static TITLE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Asks for a new render of the windows.
pub(crate) fn request_frame() {
    FRAME_REQUESTED.with(|f| f.set(true));
}

/// Queues a request to the platform.
pub(crate) fn platform_op(op: PlatformOp) {
    OPS.with(|o| o.borrow_mut().push(op));
}

/// Queues an effect for the app (from code that holds no `App`).
pub(crate) fn app_effect(effect: Effect) {
    EFFECTS.with(|e| e.borrow_mut().push(effect));
}

pub(crate) fn app_defer(f: impl FnOnce(&mut App) + 'static) {
    app_effect(Effect::Defer(Box::new(f)));
}

pub(crate) fn take_effects() -> Vec<Effect> {
    EFFECTS.with(|e| std::mem::take(&mut *e.borrow_mut()))
}

pub(crate) fn tick() -> u64 {
    TICK.with(|t| {
        t.set(t.get() + 1);
        t.get()
    })
}

pub(crate) fn keymap() -> Option<Rc<RefCell<Keymap>>> {
    KEYMAP.with(|k| k.borrow().clone())
}

pub(crate) fn set_keymap(keymap: Rc<RefCell<Keymap>>) {
    KEYMAP.with(|k| *k.borrow_mut() = Some(keymap));
}

/// Wakes the task that polls the app's futures.
pub(crate) fn wake_pump() {}

/// After an asynchronous update of the app: carry out its requests.
pub(crate) fn after_async_update() {
    let acx = PRISM_ASYNC.with(|a| a.borrow().clone());
    if let Some(acx) = acx {
        if crate::app::app_busy() {
            return;
        }
        // Only valid inside a PrismSDK task (the pump).
        if IN_PUMP.with(Cell::get) {
            acx.update(|papp| after_event(papp));
        }
    }
}

thread_local! {
    static IN_PUMP: Cell<bool> = const { Cell::new(false) };
}

/// The PrismSDK layout moved an element: render again with its new frame.
pub(crate) fn frames_changed(papp: &mut prism::App) {
    request_frame();
    notify_host(papp);
}

/// A scroll view scrolled: hitboxes inside it moved.
pub(crate) fn scrolled(papp: &mut prism::App) {
    request_frame();
    notify_host(papp);
}

fn notify_host(papp: &mut prism::App) {
    if let Some(host) = HOST.with(Cell::get) {
        host.notify(papp);
    }
}

// ---------------------------------------------------------------------------
// The application

/// Starts the app.
pub struct Application {
    assets: Option<Rc<dyn AssetSource>>,
    open_urls: Rc<RefCell<Option<Rc<dyn Fn(Vec<String>)>>>>,
}

impl Default for Application {
    fn default() -> Self {
        Self::new()
    }
}

impl Application {
    pub fn new() -> Self {
        Application {
            assets: None,
            open_urls: Rc::default(),
        }
    }
    pub fn headless() -> Self {
        Self::new()
    }
    pub fn with_assets(mut self, assets: impl AssetSource) -> Self {
        self.assets = Some(Rc::new(assets));
        self
    }
    /// Files the system asks the app to open (`file://` URLs).
    pub fn on_open_urls(&self, f: impl Fn(Vec<String>) + 'static) -> &Self {
        *self.open_urls.borrow_mut() = Some(Rc::new(f));
        self
    }
    pub fn on_reopen(&self, _f: impl FnMut(&mut App) + 'static) -> &Self {
        self
    }

    /// Runs the app: `on_finish_launching` opens its windows.
    pub fn run(self, on_finish_launching: impl FnOnce(&mut App) + 'static) {
        let mut app = App::new_app(false);
        app.asset_source = self.assets.clone();
        app.on_open_urls = self.open_urls.borrow().clone();
        set_keymap(app.keymap.clone());
        install_app(app);
        LAUNCH.with(|l| *l.borrow_mut() = Some(Box::new(on_finish_launching)));
        prism::Application::new()
            .title(std::env::var("PRISM_BRIDGE_TITLE").unwrap_or_else(|_| "OpenSheet".into()))
            .size(1280., 820.)
            .window_chrome(prism::WindowChrome::Custom {
                traffic_lights: Some(prism::Point::new(12., 12.)),
            })
            .run(|papp: &mut prism::App| {
                let host = papp.new_entity(|_| Host::default());
                HOST.with(|h| h.set(Some(host)));
                // The task that polls the app's futures.
                papp.spawn(|acx| {
                    PRISM_ASYNC.with(|a| *a.borrow_mut() = Some(acx));
                    Pump
                });
                if let Some(launch) = LAUNCH.with(|l| l.borrow_mut().take()) {
                    with_app(|app| app.update(|cx| launch(cx)));
                }
                after_event(papp);
                host
            });
    }
}

/// Polls the app's futures whenever one of them is woken.
struct Pump;

impl Future for Pump {
    type Output = ();
    fn poll(self: Pin<&mut Self>, cx: &mut TaskCx<'_>) -> Poll<()> {
        crate::executor::set_pump_waker(cx.waker());
        IN_PUMP.with(|p| p.set(true));
        crate::executor::poll_foreground();
        let acx = PRISM_ASYNC.with(|a| a.borrow().clone());
        if let Some(acx) = acx {
            acx.update(after_event);
        }
        IN_PUMP.with(|p| p.set(false));
        Poll::Pending
    }
}

/// The root view of PrismSDK: the window of the app shown now.
#[derive(Default)]
pub struct Host;

impl prism::Render for Host {
    fn render(&mut self, cx: &mut prism::Context<Self>) -> impl prism::IntoElement {
        FRAME_REQUESTED.with(|f| f.set(false));
        let shown = with_app(|app| {
            let id = app
                .windows
                .iter()
                .filter_map(|(id, w)| w.as_ref().map(|w| (*id, w.activated_at)))
                .max_by_key(|(_, t)| *t)
                .map(|(id, _)| id)?;
            let element = app.with_window(id, |window, cx| {
                (build_window(window, cx), window.title.clone())
            })?;
            Some((id, element))
        })
        .flatten();
        let papp: &mut prism::App = cx;
        let element = match shown {
            Some((id, (element, title))) => {
                SHOWN_WINDOW.with(|s| s.set(Some(id)));
                let changed = TITLE.with(|t| {
                    let mut t = t.borrow_mut();
                    let changed = *t != title;
                    *t = title.clone();
                    changed
                });
                if changed && !title.is_empty() {
                    papp.set_title(title);
                }
                element
            }
            None => prism::Element::Empty,
        };
        apply_ops(papp);
        if FRAME_REQUESTED.with(Cell::get) {
            // Rendered with frames or hover that changed meanwhile: once more
            // from the pump.
            crate::executor::ForegroundExecutor::new()
                .spawn(async {})
                .detach();
        }
        element
    }
}

/// Builds a window's element tree: its root view, the layers over it, and
/// the handlers that route input to it.
pub(crate) fn build_window(window: &mut Window, cx: &mut App) -> prism::Element {
    let callbacks = std::mem::take(&mut window.next_frame_callbacks);
    for f in callbacks {
        f(window, cx);
    }
    window.dirty = false;
    window.frame = Frame::default();
    window.measures.frame += 1;
    window.frame.dispatch.push(DispatchNode::default());
    window.scopes = vec![Scope {
        key: 1,
        scroll: Point::default(),
        clip: None,
        dispatch: 0,
        child_index: 0,
    }];
    window.hitbox_counter = 0;
    window.layout_nodes.clear();
    window.text_styles.clear();
    window.content_masks.clear();
    window.paint_stack.clear();
    window.overlay_priority = 0;
    for (_, (_, seen)) in window.keyed_states.iter_mut() {
        *seen = false;
    }

    let Some(root) = window.root.clone() else {
        return prism::Element::Empty;
    };
    let mut element = root.render_element(window, cx);
    let content = build_child(&mut element, 0, window, cx);

    // The tooltip of the hovered element, after a moment.
    match window.frame.tooltip.take() {
        Some((id, builder)) => match window.tooltip_since {
            Some((h, since)) if h == id => {
                if since.elapsed() >= Duration::from_millis(500) {
                    let view = builder(window, cx);
                    let mut el = crate::elements::AnyElement::new(view);
                    let built = build_child(&mut el, 9000, window, cx);
                    let at = window.mouse_position + point(px(0.), px(20.));
                    let order = window.frame.overlays.len();
                    window.frame.overlays.push(crate::window::Overlay {
                        priority: 1000,
                        order,
                        origin: at,
                        size: None,
                        element: built,
                    });
                }
            }
            _ => {
                window.tooltip_since = Some((id, Instant::now()));
                let window_id = window.id;
                window.tooltip_timer = Some(cx.foreground.spawn(async move {
                    crate::executor::Timer::after(Duration::from_millis(520)).await;
                    let _ = crate::app::AsyncApp::new().update(|cx| {
                        cx.with_window(window_id, |w, _| w.refresh());
                    });
                }));
            }
        },
        None => {
            window.tooltip_since = None;
            window.tooltip_timer = None;
        }
    }

    // The value being dragged follows the mouse.
    if let Some(drag) = cx.active_drag.clone() {
        let mut el = crate::elements::AnyElement::new(drag.view);
        let built = build_child(&mut el, 9001, window, cx);
        let order = window.frame.overlays.len();
        window.frame.overlays.push(crate::window::Overlay {
            priority: 2000,
            order,
            origin: window.mouse_position - drag.cursor_offset,
            size: None,
            element: built,
        });
    }

    // Keyed state no element asked for any more.
    window.keyed_states.retain(|_, (_, seen)| *seen);

    let mut overlays = std::mem::take(&mut window.frame.overlays);
    overlays.sort_by_key(|o| (o.priority, o.order));
    let cursor = window.frame.cursor.take();
    window.rendered = std::mem::take(&mut window.frame);
    if window.update_hover() {
        window.refresh();
    }

    // The root: the content, then the layers over it.
    let mut root_node = into_node(prism::div());
    root_node.style.position = prism::Position::Relative;
    root_node.style.width = prism::Length::Fraction(1.);
    root_node.style.height = prism::Length::Fraction(1.);
    root_node.style.direction = prism::FlexDirection::Column;
    root_node.style.align_items = prism::Align::Stretch;
    if let Some(c) = cursor {
        root_node.style.cursor = Some(c.to_prism());
    }
    let mut content_box = into_node(prism::div());
    content_box.style.flex_grow = 1.;
    content_box.style.flex_shrink = 1.;
    content_box.style.direction = prism::FlexDirection::Column;
    content_box.style.align_items = prism::Align::Stretch;
    content_box.style.width = prism::Length::Fraction(1.);
    content_box.style.height = prism::Length::Fraction(1.);
    content_box.children.push(content);
    root_node.children.push(prism::Element::Node(content_box));
    for (i, o) in overlays.into_iter().enumerate() {
        let mut b = into_node(prism::div());
        b.style.position = prism::Position::Absolute;
        b.style.inset = prism::Inset {
            top: prism::Length::Px(o.origin.y.0),
            left: prism::Length::Px(o.origin.x.0),
            right: prism::Length::Auto,
            bottom: prism::Length::Auto,
        };
        if let Some(s) = o.size {
            b.style.width = prism::Length::Px(s.width.0);
            b.style.height = prism::Length::Px(s.height.0);
        }
        b.style.z_index = 10 + o.priority as i32;
        b.style.direction = prism::FlexDirection::Column;
        b.style.align_items = prism::Align::Start;
        b.key = Some(format!("overlay{i}"));
        b.children.push(o.element);
        root_node.children.push(prism::Element::Node(b));
    }
    install_input(&mut root_node, window.id);
    prism::Element::Node(root_node)
}

/// Routes PrismSDK's input on the root into the window.
fn install_input(n: &mut prism::VNode, id: WindowId) {
    let div = prism::div()
        .drag_buttons(&[
            prism::PointerButton::Primary,
            prism::PointerButton::Secondary,
        ])
        .on_pointer_move(Rc::new(
            move |e: &prism::PointerEvent, papp: &mut prism::App| {
                let position = point(px(e.position.x), px(e.position.y));
                dispatch(id, papp, |w| {
                    PlatformInput::MouseMove(MouseMoveEvent {
                        position,
                        pressed_button: w.pressed_button,
                        modifiers: w.modifiers,
                    })
                });
            },
        ))
        .on_drag(Rc::new(
            move |e: &prism::DragEvent, papp: &mut prism::App| {
                let button = match e.button {
                    prism::PointerButton::Secondary => MouseButton::Right,
                    prism::PointerButton::Middle => MouseButton::Middle,
                    _ => MouseButton::Left,
                };
                let modifiers = Modifiers::from_prism(e.modifiers);
                let start = point(px(e.start.x), px(e.start.y));
                let at = point(
                    px(e.start.x + e.translation.x),
                    px(e.start.y + e.translation.y),
                );
                match e.phase {
                    prism::DragPhase::Start => {
                        dispatch(id, papp, |_| {
                            PlatformInput::MouseDown(MouseDownEvent {
                                button,
                                position: start,
                                modifiers,
                                click_count: 1,
                                first_mouse: false,
                            })
                        });
                        dispatch(id, papp, |_| {
                            PlatformInput::MouseMove(MouseMoveEvent {
                                position: at,
                                pressed_button: Some(button),
                                modifiers,
                            })
                        });
                    }
                    prism::DragPhase::Move => dispatch(id, papp, |_| {
                        PlatformInput::MouseMove(MouseMoveEvent {
                            position: at,
                            pressed_button: Some(button),
                            modifiers,
                        })
                    }),
                    prism::DragPhase::End | prism::DragPhase::Cancel => dispatch(id, papp, |_| {
                        PlatformInput::MouseUp(MouseUpEvent {
                            button,
                            position: at,
                            modifiers,
                            click_count: 1,
                        })
                    }),
                }
            },
        ))
        .on_click(Rc::new(
            move |e: &prism::ClickEvent, papp: &mut prism::App| {
                click(id, papp, e, MouseButton::Left);
            },
        ))
        .on_aux_click(Rc::new(
            move |e: &prism::ClickEvent, papp: &mut prism::App| {
                let button = match e.button {
                    prism::PointerButton::Middle => MouseButton::Middle,
                    _ => MouseButton::Right,
                };
                click(id, papp, e, button);
            },
        ))
        .on_wheel(Rc::new(
            move |e: &prism::WheelEvent, papp: &mut prism::App| {
                let position = point(px(e.position.x), px(e.position.y));
                let delta = point(px(-e.delta.x), px(-e.delta.y));
                let modifiers = Modifiers::from_prism(e.modifiers);
                dispatch(id, papp, |_| {
                    PlatformInput::ScrollWheel(ScrollWheelEvent {
                        position,
                        delta: ScrollDelta::Pixels(delta),
                        modifiers,
                        touch_phase: TouchPhase::Moved,
                    })
                });
            },
        ))
        .on_global_key_down(Rc::new(
            move |e: &prism::KeyEvent, papp: &mut prism::App| {
                let modifiers = Modifiers::from_prism(e.modifiers);
                if is_modifier_key(&e.key) {
                    with_app(|app| {
                        app.with_window(id, |w, cx| w.dispatch_modifiers_changed(modifiers, cx));
                    });
                    after_event(papp);
                    return;
                }
                let keystroke = Keystroke::from_prism(e);
                let event = KeyDownEvent {
                    keystroke,
                    is_held: e.repeat,
                    prefer_character_input: false,
                };
                with_app(|app| {
                    app.with_window(id, |w, cx| {
                        w.dispatch_modifiers_changed(modifiers, cx);
                        w.dispatch_key_down(event, cx)
                    });
                });
                after_event(papp);
            },
        ))
        .on_global_key_up(Rc::new(
            move |e: &prism::KeyEvent, papp: &mut prism::App| {
                let modifiers = Modifiers::from_prism(e.modifiers);
                if is_modifier_key(&e.key) {
                    with_app(|app| {
                        app.with_window(id, |w, cx| w.dispatch_modifiers_changed(modifiers, cx));
                    });
                    after_event(papp);
                    return;
                }
                let event = KeyUpEvent {
                    keystroke: Keystroke::from_prism(e),
                };
                with_app(|app| {
                    app.with_window(id, |w, cx| w.dispatch_key_up(event, cx));
                });
                after_event(papp);
            },
        ))
        .on_layout(Rc::new(
            move |e: &prism::LayoutEvent, papp: &mut prism::App| {
                let size = size(px(e.frame.width), px(e.frame.height));
                with_app(|app| {
                    app.with_window(id, |w, _| {
                        if w.bounds.size != size {
                            w.bounds.size = size;
                            w.refresh();
                        }
                    });
                });
                after_event(papp);
            },
        ));
    let mut handlers = into_node(div);
    handlers.id = Some("prism-bridge-root".into());
    handlers.style = std::mem::take(&mut n.style);
    handlers.children = std::mem::take(&mut n.children);
    handlers.key = n.key.take();
    *n = *handlers;
}

fn is_modifier_key(key: &str) -> bool {
    matches!(
        key,
        "Shift" | "Control" | "Alt" | "Meta" | "CapsLock" | "Fn" | "Command" | "Option"
    )
}

fn click(id: WindowId, papp: &mut prism::App, e: &prism::ClickEvent, button: MouseButton) {
    let Some(p) = e.position else {
        return;
    };
    let position = point(px(p.x), px(p.y));
    let modifiers = Modifiers::from_prism(e.modifiers);
    let count = e.count.max(1) as usize;
    dispatch(id, papp, |_| {
        PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers,
        })
    });
    dispatch(id, papp, |_| {
        PlatformInput::MouseDown(MouseDownEvent {
            button,
            position,
            modifiers,
            click_count: count,
            first_mouse: false,
        })
    });
    dispatch(id, papp, |_| {
        PlatformInput::MouseUp(MouseUpEvent {
            button,
            position,
            modifiers,
            click_count: count,
        })
    });
}

/// Dispatches an input event to a window, then carries out its effects.
fn dispatch(id: WindowId, papp: &mut prism::App, input: impl FnOnce(&Window) -> PlatformInput) {
    with_app(|app| {
        app.with_window(id, |w, cx| {
            let input = input(w);
            w.dispatch_mouse(input, cx);
        });
    });
    after_event(papp);
}

/// After an event: platform requests, and a new render if one was asked.
pub(crate) fn after_event(papp: &mut prism::App) {
    apply_ops(papp);
    if FRAME_REQUESTED.with(|f| f.replace(false)) {
        notify_host(papp);
    }
}

/// Carries out the app's requests to the platform.
fn apply_ops(papp: &mut prism::App) {
    let mut ops = OPS.with(|o| std::mem::take(&mut *o.borrow_mut()));
    if let Some(app_ops) = with_app(|app| std::mem::take(&mut app.platform_ops)) {
        ops.extend(app_ops);
    }
    for op in ops {
        match op {
            PlatformOp::OpenWindow { .. } | PlatformOp::CloseWindow(_) => request_frame(),
            PlatformOp::LastWindowClosed => {}
            PlatformOp::Quit => std::process::exit(0),
            PlatformOp::Activate(_)
            | PlatformOp::Hide
            | PlatformOp::Minimize
            | PlatformOp::Zoom => {}
            PlatformOp::ToggleFullscreen | PlatformOp::CharacterPalette => {}
            PlatformOp::OpenUrl(url) => papp.open_url(url),
            PlatformOp::RevealPath(path) => papp.reveal_path(path),
            PlatformOp::WriteClipboard(item) => papp.write_clipboard(item.to_prism()),
            PlatformOp::RefreshMenus => {
                if let Some(menus) = with_app(|app| build_menus(app)) {
                    papp.set_menu_bar(menus);
                }
            }
            PlatformOp::Prompt(request) => {
                let tx = Rc::new(RefCell::new(Some(request.tx)));
                let mut alert = prism::Alert::new(request.message);
                if let Some(d) = request.detail {
                    alert = alert.message(d);
                }
                for (i, label) in request.answers.into_iter().enumerate() {
                    let tx = tx.clone();
                    alert = alert.action(
                        label,
                        Rc::new(move |_: &prism::ClickEvent, _: &mut prism::App| {
                            if let Some(tx) = tx.borrow_mut().take() {
                                let _ = tx.send(i);
                            }
                        }),
                    );
                }
                papp.show_alert(alert);
            }
            PlatformOp::PickPaths(options, tx) => {
                papp.spawn(move |acx| async move {
                    let result = if options.directories && !options.files {
                        acx.pick_folder(Default::default()).await.map(|f| {
                            f.and_then(|f| f.path)
                                .map(|p| vec![std::path::PathBuf::from(p)])
                        })
                    } else {
                        let mut pick = prism::PickFiles::new();
                        if options.multiple {
                            pick = pick.multiple();
                        }
                        acx.pick_files(pick).await.map(|files| {
                            (!files.is_empty()).then(|| {
                                files
                                    .into_iter()
                                    .map(|f| std::path::PathBuf::from(f.path))
                                    .collect()
                            })
                        })
                    };
                    let _ = tx.send(result.map_err(|e| crate::app::Error(format!("{e:?}"))));
                });
            }
            PlatformOp::SavePath(directory, name, tx) => {
                papp.spawn(move |acx| async move {
                    let name = name.unwrap_or_else(|| "Untitled".into());
                    let _ = directory;
                    let result = acx
                        .save_file(prism::SaveFile::bytes(Vec::new(), name))
                        .await
                        .map(|saved| saved.and_then(|s| s.path));
                    let _ = tx.send(result.map_err(|e| crate::app::Error(format!("{e:?}"))));
                });
            }
            PlatformOp::ScrollTo { id, x, y } => papp.scroll_to(id, x, y, false),
        }
    }
}

/// The app's menus as PrismSDK menus: each item dispatches its action, and
/// shows the key bound to it.
fn build_menus(app: &mut App) -> Vec<prism::Menu> {
    fn convert(menu: &Menu, keymap: &Keymap) -> prism::Menu {
        let mut m = prism::Menu::titled(menu.name.to_string());
        for item in &menu.items {
            match item {
                MenuItem::Separator => m = m.separator(),
                MenuItem::Submenu(sub) => {
                    m = m.item(prism::MenuItem::submenu(
                        sub.name.to_string(),
                        convert(sub, keymap),
                    ))
                }
                MenuItem::SystemMenu(_) => {
                    m = m.item(prism::MenuItem::system(prism::SystemAction::Services))
                }
                MenuItem::Action { name, action, .. } => {
                    let action = action.boxed_clone();
                    let shortcut = keymap.keystroke_for(&*action).map(|k| prism_shortcut(&k));
                    let mut item = prism::MenuItem::new(name.to_string()).on_select(Rc::new(
                        move |_: &prism::ClickEvent, papp: &mut prism::App| {
                            let action = action.boxed_clone();
                            with_app(|app| app.dispatch_action(&*action));
                            after_event(papp);
                        },
                    ));
                    if let Some(s) = shortcut {
                        item = item.shortcut(s);
                    }
                    m = m.item(item);
                }
            }
        }
        m
    }
    let keymap = app.keymap.clone();
    let keymap = keymap.borrow();
    app.menus.iter().map(|m| convert(m, &keymap)).collect()
}

/// `cmd-shift-s` → `cmd+shift+s`.
fn prism_shortcut(k: &Keystroke) -> String {
    let mut parts = Vec::new();
    if k.modifiers.platform {
        parts.push("cmd".to_string());
    }
    if k.modifiers.control {
        parts.push("ctrl".to_string());
    }
    if k.modifiers.alt {
        parts.push("alt".to_string());
    }
    if k.modifiers.shift {
        parts.push("shift".to_string());
    }
    let key = match k.key.as_str() {
        "up" => "ArrowUp".to_string(),
        "down" => "ArrowDown".to_string(),
        "left" => "ArrowLeft".to_string(),
        "right" => "ArrowRight".to_string(),
        "enter" => "Enter".to_string(),
        "escape" => "Escape".to_string(),
        "tab" => "Tab".to_string(),
        "backspace" => "Backspace".to_string(),
        "delete" => "Delete".to_string(),
        "space" => " ".to_string(),
        "pageup" => "PageUp".to_string(),
        "pagedown" => "PageDown".to_string(),
        "home" => "Home".to_string(),
        "end" => "End".to_string(),
        other => other.to_string(),
    };
    parts.push(key);
    parts.join("+")
}

#[allow(unused)]
fn _unused(_: Bounds<Pixels>) {}
