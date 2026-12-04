//! Cheaply cloned strings and element identifiers.

use std::borrow::{Borrow, Cow};
use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

/// An immutable string, cheap to clone: a static one or a shared one.
#[derive(Clone, Eq, PartialEq, PartialOrd, Ord, Hash)]
pub struct SharedString(Arc<str>);

impl SharedString {
    pub fn new(s: impl Into<Arc<str>>) -> Self {
        SharedString(s.into())
    }
    pub fn new_static(s: &'static str) -> Self {
        SharedString(Arc::from(s))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for SharedString {
    fn default() -> Self {
        SharedString(Arc::from(""))
    }
}

impl Deref for SharedString {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for SharedString {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for SharedString {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SharedString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.0, f)
    }
}

impl fmt::Display for SharedString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&*self.0, f)
    }
}

impl From<&str> for SharedString {
    fn from(s: &str) -> Self {
        SharedString(Arc::from(s))
    }
}
impl From<&String> for SharedString {
    fn from(s: &String) -> Self {
        SharedString(Arc::from(s.as_str()))
    }
}
impl From<String> for SharedString {
    fn from(s: String) -> Self {
        SharedString(Arc::from(s))
    }
}
impl From<Cow<'_, str>> for SharedString {
    fn from(s: Cow<'_, str>) -> Self {
        SharedString(Arc::from(s.as_ref()))
    }
}
impl From<Arc<str>> for SharedString {
    fn from(s: Arc<str>) -> Self {
        SharedString(s)
    }
}
impl From<&SharedString> for SharedString {
    fn from(s: &SharedString) -> Self {
        s.clone()
    }
}
impl From<SharedString> for String {
    fn from(s: SharedString) -> String {
        s.0.to_string()
    }
}
impl From<SharedString> for Arc<str> {
    fn from(s: SharedString) -> Arc<str> {
        s.0
    }
}
impl PartialEq<str> for SharedString {
    fn eq(&self, other: &str) -> bool {
        &*self.0 == other
    }
}
impl PartialEq<&str> for SharedString {
    fn eq(&self, other: &&str) -> bool {
        &*self.0 == *other
    }
}
impl PartialEq<String> for SharedString {
    fn eq(&self, other: &String) -> bool {
        &*self.0 == other.as_str()
    }
}
impl PartialEq<SharedString> for &str {
    fn eq(&self, other: &SharedString) -> bool {
        *self == &*other.0
    }
}
impl PartialEq<SharedString> for String {
    fn eq(&self, other: &SharedString) -> bool {
        self.as_str() == &*other.0
    }
}

/// An identifier for an element (stateful elements, keyed state).
#[derive(Clone, Debug, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub enum ElementId {
    Name(SharedString),
    Integer(u64),
    NamedInteger(SharedString, u64),
    Path(Arc<std::path::Path>),
    Uuid(u128),
}

impl ElementId {
    pub fn named_usize(name: impl Into<SharedString>, i: usize) -> ElementId {
        ElementId::NamedInteger(name.into(), i as u64)
    }

    /// A stable hash, used to key element state and layout frames.
    pub(crate) fn hash64(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut h);
        h.finish()
    }
}

impl fmt::Display for ElementId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ElementId::Name(n) => write!(f, "{n}"),
            ElementId::Integer(i) => write!(f, "{i}"),
            ElementId::NamedInteger(n, i) => write!(f, "{n}-{i}"),
            ElementId::Path(p) => write!(f, "{}", p.display()),
            ElementId::Uuid(u) => write!(f, "{u}"),
        }
    }
}

impl From<&'static str> for ElementId {
    fn from(s: &'static str) -> Self {
        ElementId::Name(s.into())
    }
}
impl From<String> for ElementId {
    fn from(s: String) -> Self {
        ElementId::Name(s.into())
    }
}
impl From<SharedString> for ElementId {
    fn from(s: SharedString) -> Self {
        ElementId::Name(s)
    }
}
impl From<&SharedString> for ElementId {
    fn from(s: &SharedString) -> Self {
        ElementId::Name(s.clone())
    }
}
impl From<usize> for ElementId {
    fn from(i: usize) -> Self {
        ElementId::Integer(i as u64)
    }
}
impl From<u64> for ElementId {
    fn from(i: u64) -> Self {
        ElementId::Integer(i)
    }
}
impl From<u32> for ElementId {
    fn from(i: u32) -> Self {
        ElementId::Integer(i as u64)
    }
}
impl From<i32> for ElementId {
    fn from(i: i32) -> Self {
        ElementId::Integer(i as u64)
    }
}
impl From<(&'static str, usize)> for ElementId {
    fn from((s, i): (&'static str, usize)) -> Self {
        ElementId::NamedInteger(s.into(), i as u64)
    }
}
impl From<(&'static str, u64)> for ElementId {
    fn from((s, i): (&'static str, u64)) -> Self {
        ElementId::NamedInteger(s.into(), i)
    }
}
impl From<(&'static str, u32)> for ElementId {
    fn from((s, i): (&'static str, u32)) -> Self {
        ElementId::NamedInteger(s.into(), i as u64)
    }
}
impl From<(&'static str, crate::app::EntityId)> for ElementId {
    fn from((s, id): (&'static str, crate::app::EntityId)) -> Self {
        ElementId::NamedInteger(s.into(), id.as_u64())
    }
}
impl From<(SharedString, usize)> for ElementId {
    fn from((s, i): (SharedString, usize)) -> Self {
        ElementId::NamedInteger(s, i as u64)
    }
}
impl From<(SharedString, u64)> for ElementId {
    fn from((s, i): (SharedString, u64)) -> Self {
        ElementId::NamedInteger(s, i)
    }
}
impl From<(String, usize)> for ElementId {
    fn from((s, i): (String, usize)) -> Self {
        ElementId::NamedInteger(s.into(), i as u64)
    }
}

/// The id of an element and its stateful ancestors.
#[derive(Clone, Debug, Default, Eq, PartialEq, Hash)]
pub struct GlobalElementId(pub Vec<ElementId>);

/// GPUI's inspector id (development tooling): unused here.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct InspectorElementId;

impl GlobalElementId {
    pub(crate) fn hash64(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for id in &self.0 {
            id.hash64().hash(&mut h);
        }
        h.finish()
    }
}
