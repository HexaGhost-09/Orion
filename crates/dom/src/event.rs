//! DOM event primitives, target identifiers, listener registry, and propagation path.

use std::collections::{HashMap, HashSet};

use crate::{Document, NodeId};

/// Standard DOM event propagation phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum EventPhase {
    /// No event is currently being dispatched.
    #[default]
    None = 0,
    /// Event is propagating from the root toward the target.
    Capturing = 1,
    /// Event is being dispatched on the target itself.
    AtTarget = 2,
    /// Event is propagating from the target back toward the root.
    Bubbling = 3,
}

/// Identifies a DOM node or the global `window` as an event target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventTargetId {
    /// The global `window` object.
    Window,
    /// A node (including the `document` root node) in a [`Document`].
    Node(NodeId),
}

/// Engine-level representation of a DOM `Event`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomEvent {
    /// Case-sensitive event type name (e.g., `"click"`).
    pub event_type: String,
    /// Whether the event bubbles up through ancestors after the target phase.
    pub bubbles: bool,
    /// Whether [`Self::prevent_default`] can cancel the event's default action.
    pub cancelable: bool,
    /// Original target of the dispatched event.
    pub target: Option<EventTargetId>,
    /// Target whose listeners are currently being invoked.
    pub current_target: Option<EventTargetId>,
    /// Current propagation phase.
    pub event_phase: EventPhase,
    /// Whether [`Self::prevent_default`] was called on a cancelable event.
    pub default_prevented: bool,
    /// Whether [`Self::stop_propagation`] or [`Self::stop_immediate_propagation`] was called.
    pub propagation_stopped: bool,
    /// Whether [`Self::stop_immediate_propagation`] was called.
    pub immediate_propagation_stopped: bool,
}

impl DomEvent {
    /// Creates a new [`DomEvent`] with the given `event_type`, `bubbles`, and `cancelable` flags.
    #[must_use]
    pub fn new(event_type: impl Into<String>, bubbles: bool, cancelable: bool) -> Self {
        Self {
            event_type: event_type.into(),
            bubbles,
            cancelable,
            target: None,
            current_target: None,
            event_phase: EventPhase::None,
            default_prevented: false,
            propagation_stopped: false,
            immediate_propagation_stopped: false,
        }
    }

    /// Marks the event as default-prevented if [`Self::cancelable`] is `true`.
    pub fn prevent_default(&mut self) {
        if self.cancelable {
            self.default_prevented = true;
        }
    }

    /// Stops further propagation to subsequent targets in the propagation path.
    pub fn stop_propagation(&mut self) {
        self.propagation_stopped = true;
    }

    /// Stops both remaining listeners on the current target and further propagation.
    pub fn stop_immediate_propagation(&mut self) {
        self.propagation_stopped = true;
        self.immediate_propagation_stopped = true;
    }
}

/// Options controlling event listener registration and invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EventListenerOptions {
    /// Invoke during the capture phase instead of the bubble phase.
    pub capture: bool,
    /// Automatically remove the listener before its first invocation.
    pub once: bool,
}

/// Unique identifier for a registered event listener entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListenerId(u64);

#[derive(Debug, Clone)]
struct RegisteredListener<C> {
    id: ListenerId,
    callback: C,
    options: EventListenerOptions,
}

/// Registry storing event listeners keyed by `(EventTargetId, event_type)`.
#[derive(Debug, Clone)]
pub struct EventRegistry<C> {
    next_id: u64,
    listeners: HashMap<(EventTargetId, String), Vec<RegisteredListener<C>>>,
    active_ids: HashSet<ListenerId>,
}

impl<C> Default for EventRegistry<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C> EventRegistry<C> {
    /// Creates an empty [`EventRegistry`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            next_id: 1,
            listeners: HashMap::new(),
            active_ids: HashSet::new(),
        }
    }

    /// Returns `true` if `id` is still registered and has not been removed.
    #[must_use]
    pub fn is_active(&self, id: ListenerId) -> bool {
        self.active_ids.contains(&id)
    }

    /// Removes a listener by its [`ListenerId`]. Returns `true` if it was present.
    pub fn remove_by_id(&mut self, id: ListenerId) -> bool {
        if !self.active_ids.remove(&id) {
            return false;
        }
        for list in self.listeners.values_mut() {
            if let Some(pos) = list.iter().position(|entry| entry.id == id) {
                list.remove(pos);
                return true;
            }
        }
        false
    }

    /// Returns the number of listeners registered on `target` for `event_type`.
    #[must_use]
    pub fn listener_count(&self, target: EventTargetId, event_type: &str) -> usize {
        self.listeners
            .get(&(target, event_type.to_owned()))
            .map_or(0, Vec::len)
    }
}

impl<C: Clone + PartialEq> EventRegistry<C> {
    /// Registers a listener on `target` for `event_type`.
    ///
    /// Returns `false` if an identical `(target, event_type, callback, capture)` listener
    /// is already registered.
    pub fn add_listener(
        &mut self,
        target: EventTargetId,
        event_type: impl Into<String>,
        callback: C,
        options: EventListenerOptions,
    ) -> bool {
        let event_type = event_type.into();
        let list = self.listeners.entry((target, event_type)).or_default();
        if list
            .iter()
            .any(|entry| entry.callback == callback && entry.options.capture == options.capture)
        {
            return false;
        }

        let id = ListenerId(self.next_id);
        self.next_id += 1;
        self.active_ids.insert(id);
        list.push(RegisteredListener {
            id,
            callback,
            options,
        });
        true
    }

    /// Removes a listener matching `(target, event_type, callback, capture)`.
    ///
    /// Returns `true` if a matching listener was found and removed.
    pub fn remove_listener(
        &mut self,
        target: EventTargetId,
        event_type: &str,
        callback: &C,
        capture: bool,
    ) -> bool {
        let Some(list) = self.listeners.get_mut(&(target, event_type.to_owned())) else {
            return false;
        };
        if let Some(pos) = list
            .iter()
            .position(|entry| &entry.callback == callback && entry.options.capture == capture)
        {
            let removed = list.remove(pos);
            self.active_ids.remove(&removed.id);
            return true;
        }
        false
    }

    /// Snapshots matching listeners for `target`, `event_type`, and `phase` in registration order.
    #[must_use]
    pub fn snapshot_listeners(
        &self,
        target: EventTargetId,
        event_type: &str,
        phase: EventPhase,
    ) -> Vec<(ListenerId, C, bool)> {
        let Some(list) = self.listeners.get(&(target, event_type.to_owned())) else {
            return Vec::new();
        };

        list.iter()
            .filter(|entry| match phase {
                EventPhase::Capturing => entry.options.capture,
                EventPhase::AtTarget => true,
                EventPhase::Bubbling => !entry.options.capture,
                EventPhase::None => false,
            })
            .map(|entry| (entry.id, entry.callback.clone(), entry.options.once))
            .collect()
    }
}

/// Computes the ordered DOM propagation path from the topmost ancestor down to `target`.
///
/// For connected nodes in `doc`, the path starts with [`EventTargetId::Window`], followed
/// by [`EventTargetId::Node`] from the document root down to `target`.
#[must_use]
pub fn propagation_path(doc: &Document, target: EventTargetId) -> Vec<EventTargetId> {
    match target {
        EventTargetId::Window => vec![EventTargetId::Window],
        EventTargetId::Node(node_id) => {
            let mut chain = Vec::new();
            let mut current = Some(node_id);
            while let Some(id) = current {
                chain.push(EventTargetId::Node(id));
                current = doc.parent(id);
            }
            if chain.last() == Some(&EventTargetId::Node(doc.root())) {
                chain.push(EventTargetId::Window);
            }
            chain.reverse();
            chain
        }
    }
}
