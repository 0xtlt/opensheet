//! Actions, key bindings and key contexts: the keyboard dispatch GPUI apps
//! are written against, run by the bridge over PrismSDK key events.

use crate::events::Keystroke;
use crate::shared::SharedString;
use std::any::{Any, TypeId};
use std::rc::Rc;

/// A command, dispatched from a key binding, a menu or code.
pub trait Action: Any {
    fn boxed_clone(&self) -> Box<dyn Action>;
    fn partial_eq(&self, action: &dyn Action) -> bool;
    /// `namespace::Name`.
    fn name(&self) -> &'static str;
    fn as_any(&self) -> &dyn Any;
}

impl dyn Action {
    pub fn action_type(&self) -> TypeId {
        self.as_any().type_id()
    }
    pub fn downcast_ref<A: Action>(&self) -> Option<&A> {
        self.as_any().downcast_ref::<A>()
    }
}

impl Clone for Box<dyn Action> {
    fn clone(&self) -> Self {
        self.boxed_clone()
    }
}

impl std::fmt::Debug for dyn Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// `actions!(namespace, [A, B])`: unit actions.
#[macro_export]
macro_rules! actions {
    ($namespace:ident, [ $( $(#[$attr:meta])* $name:ident ),* $(,)? ]) => {
        $(
            $(#[$attr])*
            #[derive(Clone, PartialEq, Default, Debug)]
            pub struct $name;

            impl $crate::Action for $name {
                fn boxed_clone(&self) -> Box<dyn $crate::Action> {
                    Box::new(self.clone())
                }
                fn partial_eq(&self, action: &dyn $crate::Action) -> bool {
                    action.as_any().downcast_ref::<Self>().is_some_and(|a| a == self)
                }
                fn name(&self) -> &'static str {
                    concat!(stringify!($namespace), "::", stringify!($name))
                }
                fn as_any(&self) -> &dyn ::std::any::Any {
                    self
                }
            }
        )*
    };
}

/// The contexts of an element: `key_context("Grid")`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyContext(pub Vec<SharedString>);

impl KeyContext {
    pub fn new_with_defaults() -> Self {
        KeyContext::default()
    }
    pub fn add(&mut self, identifier: impl Into<SharedString>) {
        self.0.push(identifier.into());
    }
    pub fn contains(&self, identifier: &str) -> bool {
        self.0.iter().any(|i| i.as_ref() == identifier)
    }
    pub fn parse(source: &str) -> Result<KeyContext, String> {
        Ok(KeyContext(
            source
                .split_whitespace()
                .map(|s| SharedString::from(s.to_string()))
                .collect(),
        ))
    }
}

impl TryFrom<&str> for KeyContext {
    type Error = String;
    fn try_from(s: &str) -> Result<Self, String> {
        KeyContext::parse(s)
    }
}
impl TryFrom<&'static str> for Box<KeyContext> {
    type Error = String;
    fn try_from(s: &'static str) -> Result<Self, String> {
        KeyContext::parse(s).map(Box::new)
    }
}
impl TryFrom<String> for KeyContext {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        KeyContext::parse(&s)
    }
}
impl TryFrom<SharedString> for KeyContext {
    type Error = String;
    fn try_from(s: SharedString) -> Result<Self, String> {
        KeyContext::parse(&s)
    }
}

/// Which contexts a binding applies in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyBindingContextPredicate {
    Identifier(SharedString),
    Equal(SharedString, SharedString),
    NotEqual(SharedString, SharedString),
    Child(
        Box<KeyBindingContextPredicate>,
        Box<KeyBindingContextPredicate>,
    ),
    Not(Box<KeyBindingContextPredicate>),
    And(
        Box<KeyBindingContextPredicate>,
        Box<KeyBindingContextPredicate>,
    ),
    Or(
        Box<KeyBindingContextPredicate>,
        Box<KeyBindingContextPredicate>,
    ),
}

impl KeyBindingContextPredicate {
    /// Parses `"Grid"`, `"Workbook > Grid"`, `"!TextInput"`,
    /// `"A && B"`, `"A || B"`.
    pub fn parse(source: &str) -> Result<Self, String> {
        let source = source.trim();
        if let Some((a, b)) = source.split_once("||") {
            return Ok(Self::Or(
                Box::new(Self::parse(a)?),
                Box::new(Self::parse(b)?),
            ));
        }
        if let Some((a, b)) = source.split_once("&&") {
            return Ok(Self::And(
                Box::new(Self::parse(a)?),
                Box::new(Self::parse(b)?),
            ));
        }
        if let Some((a, b)) = source.rsplit_once('>') {
            return Ok(Self::Child(
                Box::new(Self::parse(a)?),
                Box::new(Self::parse(b)?),
            ));
        }
        if let Some((a, b)) = source.split_once("!=") {
            return Ok(Self::NotEqual(
                a.trim().to_string().into(),
                b.trim().to_string().into(),
            ));
        }
        if let Some((a, b)) = source.split_once("==") {
            return Ok(Self::Equal(
                a.trim().to_string().into(),
                b.trim().to_string().into(),
            ));
        }
        if let Some(rest) = source.strip_prefix('!') {
            return Ok(Self::Not(Box::new(Self::parse(rest)?)));
        }
        if source.is_empty() {
            return Err("empty context predicate".into());
        }
        Ok(Self::Identifier(source.to_string().into()))
    }

    /// Whether the predicate holds for a context stack (root first).
    pub fn eval(&self, contexts: &[KeyContext]) -> bool {
        let Some(last) = contexts.last() else {
            return false;
        };
        match self {
            Self::Identifier(name) => last.contains(name),
            Self::Equal(_, _) | Self::NotEqual(_, _) => false,
            Self::Child(parent, child) => {
                child.eval(contexts)
                    && (0..contexts.len() - 1)
                        .rev()
                        .any(|i| parent.eval(&contexts[..=i]))
            }
            Self::Not(p) => !p.eval(contexts),
            Self::And(a, b) => a.eval(contexts) && b.eval(contexts),
            Self::Or(a, b) => a.eval(contexts) || b.eval(contexts),
        }
    }

    /// How deep in the stack the binding matches (deeper wins).
    pub(crate) fn depth(&self, contexts: &[KeyContext]) -> Option<usize> {
        (1..=contexts.len())
            .rev()
            .find(|&n| self.eval(&contexts[..n]))
    }
}

/// A keystroke of a binding.
#[derive(Clone, Debug)]
pub struct KeybindingKeystroke(Keystroke);

impl KeybindingKeystroke {
    pub fn inner(&self) -> &Keystroke {
        &self.0
    }
}

/// A keystroke that dispatches an action, in a context.
pub struct KeyBinding {
    keystrokes: Vec<KeybindingKeystroke>,
    action: Box<dyn Action>,
    predicate: Option<Rc<KeyBindingContextPredicate>>,
}

impl Clone for KeyBinding {
    fn clone(&self) -> Self {
        KeyBinding {
            keystrokes: self.keystrokes.clone(),
            action: self.action.boxed_clone(),
            predicate: self.predicate.clone(),
        }
    }
}

impl KeyBinding {
    /// `KeyBinding::new("cmd-s", Save, Some("Workbook"))`. Panics on a
    /// keystroke that does not parse, like GPUI.
    pub fn new<A: Action>(keystrokes: &str, action: A, context: Option<&str>) -> Self {
        let keystrokes = keystrokes
            .split_whitespace()
            .map(|k| KeybindingKeystroke(Keystroke::parse(k).expect("a valid keystroke")))
            .collect();
        KeyBinding {
            keystrokes,
            action: Box::new(action),
            predicate: context
                .map(|c| Rc::new(KeyBindingContextPredicate::parse(c).expect("a valid context"))),
        }
    }
    pub fn keystrokes(&self) -> &[KeybindingKeystroke] {
        &self.keystrokes
    }
    pub fn action(&self) -> &dyn Action {
        &*self.action
    }
    pub fn predicate(&self) -> Option<Rc<KeyBindingContextPredicate>> {
        self.predicate.clone()
    }
}

/// Every key binding, in the order they were added.
#[derive(Default)]
pub struct Keymap {
    bindings: Vec<KeyBinding>,
}

impl Keymap {
    pub fn bindings(&self) -> impl DoubleEndedIterator<Item = &KeyBinding> {
        self.bindings.iter()
    }
    pub fn add_bindings(&mut self, bindings: impl IntoIterator<Item = KeyBinding>) {
        self.bindings.extend(bindings);
    }
    pub fn clear(&mut self) {
        self.bindings.clear();
    }

    /// The actions a keystroke triggers in a context stack, the binding
    /// matching the deepest context first (later bindings first among
    /// equals, like GPUI).
    pub(crate) fn actions_for(
        &self,
        keystroke: &Keystroke,
        contexts: &[KeyContext],
    ) -> Vec<Box<dyn Action>> {
        let mut found: Vec<(usize, usize, Box<dyn Action>)> = Vec::new();
        for (i, b) in self.bindings.iter().enumerate() {
            if b.keystrokes.len() != 1 || !keystroke.matches(b.keystrokes[0].inner()) {
                continue;
            }
            let depth = match &b.predicate {
                None => 0,
                Some(p) => match p.depth(contexts) {
                    Some(d) => d,
                    None => continue,
                },
            };
            found.push((depth, i, b.action.boxed_clone()));
        }
        found.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
        found.into_iter().map(|(_, _, a)| a).collect()
    }

    /// The first keystroke bound to an action (for menu shortcuts).
    pub(crate) fn keystroke_for(&self, action: &dyn Action) -> Option<Keystroke> {
        self.bindings
            .iter()
            .rev()
            .filter(|b| b.keystrokes.len() == 1 && b.action.partial_eq(action))
            .min_by_key(|b| b.predicate.is_some())
            .map(|b| b.keystrokes[0].inner().clone())
    }
}
