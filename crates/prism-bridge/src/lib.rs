//! # prism-bridge
//!
//! The interface layer OpenSheet is written against, implemented on
//! [PrismSDK](https://crates.io/crates/prismsdk): GPUI-shaped views (`Render`,
//! `RenderOnce`), entities and contexts, `div` and its styling, actions,
//! key bindings and key contexts, focus, canvases and custom elements, and
//! windows. Elements become PrismSDK elements (native views laid out with
//! flexbox, vector drawings for what is painted); the bridge hit-tests the
//! mouse against the frames PrismSDK lays out and dispatches keys through
//! the focused element's key contexts, like GPUI.

#![allow(clippy::type_complexity, clippy::new_without_default)]
// The API mirrors the one the app was written against: some of its fields
// and helpers are kept for that shape without being read yet.
#![allow(dead_code)]
// The macros of `objc` test a `cfg` this crate does not declare.
#![allow(unexpected_cfgs)]

pub mod action;
pub mod app;
pub mod color;
pub mod elements;
pub mod events;
pub mod executor;
pub mod geometry;
pub mod host;
pub mod paint;
pub mod platform;
pub mod shared;
pub mod style;
pub mod test;
pub mod text;
pub mod window;

/// The size of a rem, in pixels.
pub const REM_SIZE: f32 = 16.;

pub use action::*;
pub use app::{
    AnyEntity, App, AppContext, AsyncApp, AsyncWindowContext, Context, Entity, EntityId, Error,
    EventEmitter, Global, Result, Subscription, VisualContext, WeakEntity,
};
pub use color::*;
pub use elements::*;
pub use events::*;
pub use executor::{BackgroundExecutor, ForegroundExecutor, Task, Timer};
pub use geometry::*;
pub use host::Application;
pub use paint::*;
pub use platform::*;
pub use prism_bridge_macros::{IntoElement, test};
pub use shared::*;
pub use style::*;
pub use test::{EmptyView, TestAppContext, VisualTestContext};
pub use text::*;
pub use window::*;

/// The traits most views use.
pub mod prelude {
    pub use crate::app::{AppContext, VisualContext};
    pub use crate::elements::{
        Element, FluentBuilder, InteractiveElement, IntoElement, ParentElement, Render, RenderOnce,
        StatefulInteractiveElement,
    };
    pub use crate::style::Styled;
    pub use crate::window::Focusable;
    pub use prism_bridge_macros::IntoElement;
}
