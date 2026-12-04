//! The platform services GPUI apps call: the clipboard, menus, prompts,
//! file dialogs, assets. The host carries them out with PrismSDK.

use crate::action::Action;
use crate::app::Result;
use crate::geometry::{Bounds, Pixels};
use crate::paint::{Image, ImageFormat};
use crate::shared::SharedString;
use crate::window::{PromptRequest, WindowId};
use std::borrow::Cow;
use std::path::PathBuf;

// ---------------------------------------------------------------------------
// Clipboard

/// One entry of the clipboard.
#[derive(Clone, Debug, PartialEq)]
pub enum ClipboardEntry {
    String(ClipboardString),
    Image(Image),
}

/// Text on the clipboard (and app metadata, kept in memory).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardString {
    pub text: String,
    pub metadata: Option<String>,
}

impl ClipboardString {
    pub fn new(text: String) -> Self {
        ClipboardString {
            text,
            metadata: None,
        }
    }
    pub fn text(&self) -> &String {
        &self.text
    }
}

/// What is on the clipboard.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipboardItem {
    pub entries: Vec<ClipboardEntry>,
}

impl ClipboardItem {
    pub fn new_string(text: String) -> Self {
        ClipboardItem {
            entries: vec![ClipboardEntry::String(ClipboardString::new(text))],
        }
    }
    pub fn new_string_with_metadata(text: String, metadata: String) -> Self {
        ClipboardItem {
            entries: vec![ClipboardEntry::String(ClipboardString {
                text,
                metadata: Some(metadata),
            })],
        }
    }
    pub fn new_image(image: &Image) -> Self {
        ClipboardItem {
            entries: vec![ClipboardEntry::Image(image.clone())],
        }
    }
    pub fn entries(&self) -> &[ClipboardEntry] {
        &self.entries
    }
    pub fn into_entries(self) -> impl Iterator<Item = ClipboardEntry> {
        self.entries.into_iter()
    }
    /// All the text entries, joined.
    pub fn text(&self) -> Option<String> {
        let mut out: Option<String> = None;
        for e in &self.entries {
            if let ClipboardEntry::String(s) = e {
                out.get_or_insert_with(String::new).push_str(&s.text);
            }
        }
        out
    }
    pub fn metadata(&self) -> Option<&String> {
        self.entries.iter().find_map(|e| match e {
            ClipboardEntry::String(s) => s.metadata.as_ref(),
            _ => None,
        })
    }

    pub(crate) fn to_prism(&self) -> prism::ClipboardItem {
        let mut item = prism::ClipboardItem::new();
        for e in &self.entries {
            match e {
                ClipboardEntry::String(s) => item = item.text(s.text.clone()),
                ClipboardEntry::Image(i) => {
                    let mime = match i.format {
                        ImageFormat::Png => "image/png",
                        ImageFormat::Jpeg => "image/jpeg",
                        ImageFormat::Gif => "image/gif",
                        ImageFormat::Webp => "image/webp",
                        ImageFormat::Bmp => "image/bmp",
                        ImageFormat::Tiff => "image/tiff",
                        ImageFormat::Svg => "image/svg+xml",
                    };
                    item = item.image(i.bytes.clone(), mime);
                }
            }
        }
        item
    }

    pub(crate) fn from_prism(item: &prism::ClipboardItem) -> Option<Self> {
        let mut entries = Vec::new();
        if let Some(image) = item.as_image() {
            let format = match image.mime.as_str() {
                "image/jpeg" => ImageFormat::Jpeg,
                "image/gif" => ImageFormat::Gif,
                "image/webp" => ImageFormat::Webp,
                "image/bmp" => ImageFormat::Bmp,
                "image/tiff" => ImageFormat::Tiff,
                "image/svg+xml" => ImageFormat::Svg,
                _ => ImageFormat::Png,
            };
            entries.push(ClipboardEntry::Image(Image::from_bytes(
                format,
                image.bytes.clone(),
            )));
        }
        if let Some(text) = item.as_text() {
            entries.push(ClipboardEntry::String(ClipboardString::new(text)));
        }
        (!entries.is_empty()).then_some(ClipboardItem { entries })
    }
}

thread_local! {
    /// What the platform's clipboard held when last read (the app reads it
    /// synchronously; PrismSDK reads it asynchronously).
    static CLIPBOARD: std::cell::RefCell<Option<ClipboardItem>> = const { std::cell::RefCell::new(None) };
    static LAST_WRITTEN: std::cell::RefCell<Option<ClipboardItem>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn set_clipboard_cache(item: Option<ClipboardItem>) {
    CLIPBOARD.with(|c| *c.borrow_mut() = item);
}

pub(crate) fn clipboard_write(item: &ClipboardItem) {
    LAST_WRITTEN.with(|c| *c.borrow_mut() = Some(item.clone()));
    set_clipboard_cache(Some(item.clone()));
    crate::host::platform_op(PlatformOp::WriteClipboard(item.clone()));
}

pub(crate) fn clipboard_read() -> Option<ClipboardItem> {
    #[cfg(target_os = "macos")]
    if let Some(text) = mac::pasteboard_text() {
        // The app's own metadata, when the text is what it wrote.
        let written = LAST_WRITTEN.with(|c| c.borrow().clone());
        if let Some(w) = written {
            if w.text().as_deref() == Some(text.as_str()) {
                return Some(w);
            }
        }
        let mut item = ClipboardItem::new_string(text);
        if let Some(png) = mac::pasteboard_png() {
            item.entries.push(ClipboardEntry::Image(Image::from_bytes(
                ImageFormat::Png,
                png,
            )));
        }
        return Some(item);
    }
    #[cfg(target_os = "macos")]
    if let Some(png) = mac::pasteboard_png() {
        return Some(ClipboardItem::new_image(&Image::from_bytes(
            ImageFormat::Png,
            png,
        )));
    }
    CLIPBOARD.with(|c| c.borrow().clone())
}

#[cfg(target_os = "macos")]
mod mac {
    use objc::runtime::Object;
    use objc::{class, msg_send, sel, sel_impl};

    unsafe fn ns_string(s: &str) -> *mut Object {
        let bytes = s.as_ptr();
        let len = s.len();
        unsafe {
            let obj: *mut Object = msg_send![class!(NSString), alloc];
            let obj: *mut Object =
                msg_send![obj, initWithBytes: bytes length: len encoding: 4usize];
            let obj: *mut Object = msg_send![obj, autorelease];
            obj
        }
    }

    /// The text on the general pasteboard.
    pub fn pasteboard_text() -> Option<String> {
        unsafe {
            let pb: *mut Object = msg_send![class!(NSPasteboard), generalPasteboard];
            if pb.is_null() {
                return None;
            }
            let ty = ns_string("public.utf8-plain-text");
            let s: *mut Object = msg_send![pb, stringForType: ty];
            if s.is_null() {
                return None;
            }
            let utf8: *const std::os::raw::c_char = msg_send![s, UTF8String];
            if utf8.is_null() {
                return None;
            }
            Some(
                std::ffi::CStr::from_ptr(utf8)
                    .to_string_lossy()
                    .into_owned(),
            )
        }
    }

    /// A PNG image on the general pasteboard.
    pub fn pasteboard_png() -> Option<Vec<u8>> {
        unsafe {
            let pb: *mut Object = msg_send![class!(NSPasteboard), generalPasteboard];
            if pb.is_null() {
                return None;
            }
            let ty = ns_string("public.png");
            let data: *mut Object = msg_send![pb, dataForType: ty];
            if data.is_null() {
                return None;
            }
            let len: usize = msg_send![data, length];
            let bytes: *const u8 = msg_send![data, bytes];
            if bytes.is_null() || len == 0 {
                return None;
            }
            Some(std::slice::from_raw_parts(bytes, len).to_vec())
        }
    }
}

// ---------------------------------------------------------------------------
// Menus

/// A menu of the menu bar.
pub struct Menu {
    pub name: SharedString,
    pub items: Vec<MenuItem>,
}

/// An item of a menu.
pub enum MenuItem {
    Separator,
    Submenu(Menu),
    Action {
        name: SharedString,
        action: Box<dyn Action>,
        os_action: Option<OsAction>,
    },
    SystemMenu(OsMenu),
}

/// A menu the system fills (Services).
pub struct OsMenu {
    pub name: SharedString,
    pub menu_type: SystemMenuType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemMenuType {
    Services,
}

/// Standard edit actions the system knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsAction {
    Cut,
    Copy,
    Paste,
    SelectAll,
    Undo,
    Redo,
}

impl MenuItem {
    pub fn separator() -> Self {
        MenuItem::Separator
    }
    pub fn submenu(menu: Menu) -> Self {
        MenuItem::Submenu(menu)
    }
    pub fn action(name: impl Into<SharedString>, action: impl Action) -> Self {
        MenuItem::Action {
            name: name.into(),
            action: Box::new(action),
            os_action: None,
        }
    }
    pub fn os_action(
        name: impl Into<SharedString>,
        action: impl Action,
        os_action: OsAction,
    ) -> Self {
        MenuItem::Action {
            name: name.into(),
            action: Box::new(action),
            os_action: Some(os_action),
        }
    }
    pub fn os_submenu(name: impl Into<SharedString>, menu_type: SystemMenuType) -> Self {
        MenuItem::SystemMenu(OsMenu {
            name: name.into(),
            menu_type,
        })
    }
}

// ---------------------------------------------------------------------------
// Dialogs

/// How the user is asked for paths.
#[derive(Clone, Debug, Default)]
pub struct PathPromptOptions {
    pub files: bool,
    pub directories: bool,
    pub multiple: bool,
    pub prompt: Option<SharedString>,
}

/// How serious a prompt is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PromptLevel {
    #[default]
    Info,
    Warning,
    Critical,
}

/// A button of a prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromptButton {
    Ok(SharedString),
    Cancel(SharedString),
    Other(SharedString),
}

impl PromptButton {
    pub fn new(label: impl Into<SharedString>) -> Self {
        PromptButton::Other(label.into())
    }
    pub fn ok(label: impl Into<SharedString>) -> Self {
        PromptButton::Ok(label.into())
    }
    pub fn cancel(label: impl Into<SharedString>) -> Self {
        PromptButton::Cancel(label.into())
    }
    pub fn label(&self) -> &SharedString {
        match self {
            PromptButton::Ok(l) | PromptButton::Cancel(l) | PromptButton::Other(l) => l,
        }
    }
    pub fn is_cancel(&self) -> bool {
        matches!(self, PromptButton::Cancel(_))
    }
}

impl From<&str> for PromptButton {
    fn from(s: &str) -> Self {
        PromptButton::new(SharedString::from(s.to_string()))
    }
}
impl From<String> for PromptButton {
    fn from(s: String) -> Self {
        PromptButton::new(SharedString::from(s))
    }
}
impl From<SharedString> for PromptButton {
    fn from(s: SharedString) -> Self {
        PromptButton::new(s)
    }
}

pub(crate) type PathsSender = futures::channel::oneshot::Sender<Result<Option<Vec<PathBuf>>>>;
pub(crate) type PathSender = futures::channel::oneshot::Sender<Result<Option<PathBuf>>>;

/// A path prompt waiting for a test to answer it.
pub(crate) enum PendingPathPrompt {
    Open(PathPromptOptions, PathsSender),
    Save(PathBuf, Option<String>, PathSender),
}

/// A prompt waiting for a test to answer it.
pub(crate) struct PendingPrompt {
    pub request: PromptRequest,
}

/// The window's appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WindowAppearance {
    #[default]
    Light,
    VibrantLight,
    Dark,
    VibrantDark,
}

/// Parts of a custom title bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowControlArea {
    Drag,
    Close,
    Max,
    Min,
}

// ---------------------------------------------------------------------------
// Assets

/// Where the app's assets (icons) come from.
pub trait AssetSource: 'static {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>>;
    fn list(&self, path: &str) -> Result<Vec<SharedString>>;
}

// ---------------------------------------------------------------------------
// Requests to the platform

/// What the app asks the platform to do, after the event it handles.
pub(crate) enum PlatformOp {
    OpenWindow {
        id: WindowId,
        title: String,
        bounds: Bounds<Pixels>,
    },
    CloseWindow(WindowId),
    LastWindowClosed,
    Quit,
    Activate(bool),
    Hide,
    Minimize,
    Zoom,
    ToggleFullscreen,
    CharacterPalette,
    OpenUrl(String),
    RevealPath(PathBuf),
    WriteClipboard(ClipboardItem),
    RefreshMenus,
    Prompt(PromptRequest),
    PickPaths(PathPromptOptions, PathsSender),
    SavePath(PathBuf, Option<String>, PathSender),
    ScrollTo {
        id: String,
        x: f32,
        y: f32,
    },
}
