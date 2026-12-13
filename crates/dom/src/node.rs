//! DOM node types, element attributes, and document-type metadata.

/// Arena identifier for a [`Node`] stored in a [`Document`](crate::Document).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub(crate) usize);

impl NodeId {
    /// Returns the zero-based arena index of this node.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}

/// Name/value pair attached to an [`ElementData`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    /// Attribute name (ASCII-lowercased for HTML elements).
    pub name: String,
    /// Decoded attribute value.
    pub value: String,
}

impl Attribute {
    /// Creates a new [`Attribute`] with the given name and value.
    #[must_use]
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// Metadata for a `<!DOCTYPE ...>` node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentTypeData {
    /// Document type name (typically `"html"`).
    pub name: String,
    /// Optional public identifier (empty string when absent).
    pub public_id: String,
    /// Optional system identifier (empty string when absent).
    pub system_id: String,
}

impl DocumentTypeData {
    /// Creates a new [`DocumentTypeData`].
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        public_id: impl Into<String>,
        system_id: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            public_id: public_id.into(),
            system_id: system_id.into(),
        }
    }
}

/// Tag name and attributes for an element node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementData {
    /// Element tag name (ASCII-lowercased for HTML elements).
    pub tag_name: String,
    /// Ordered list of element attributes.
    pub attributes: Vec<Attribute>,
}

impl ElementData {
    /// Creates a new [`ElementData`] with no attributes.
    #[must_use]
    pub fn new(tag_name: impl Into<String>) -> Self {
        Self {
            tag_name: tag_name.into(),
            attributes: Vec::new(),
        }
    }

    /// Creates a new [`ElementData`] with the given attributes.
    #[must_use]
    pub fn with_attributes(tag_name: impl Into<String>, attributes: Vec<Attribute>) -> Self {
        Self {
            tag_name: tag_name.into(),
            attributes,
        }
    }

    /// Returns the value of the first attribute matching `name` (ASCII case-insensitive).
    #[must_use]
    pub fn get_attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|attr| attr.name.eq_ignore_ascii_case(name))
            .map(|attr| attr.value.as_str())
    }

    /// Returns `true` if an attribute matching `name` (ASCII case-insensitive) exists.
    #[must_use]
    pub fn has_attribute(&self, name: &str) -> bool {
        self.attributes
            .iter()
            .any(|attr| attr.name.eq_ignore_ascii_case(name))
    }

    /// Sets or updates an attribute by name (ASCII case-insensitive).
    pub fn set_attribute(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some(existing) = self
            .attributes
            .iter_mut()
            .find(|attr| attr.name.eq_ignore_ascii_case(&name))
        {
            existing.value = value;
        } else {
            self.attributes.push(Attribute { name, value });
        }
    }

    /// Removes the attribute matching `name` (ASCII case-insensitive) and returns its value.
    pub fn remove_attribute(&mut self, name: &str) -> Option<String> {
        let idx = self
            .attributes
            .iter()
            .position(|attr| attr.name.eq_ignore_ascii_case(name))?;
        Some(self.attributes.remove(idx).value)
    }

    /// Returns the element's `id` attribute value, if present.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.get_attribute("id")
    }

    /// Returns an iterator over whitespace-separated class tokens in the `class` attribute.
    pub fn classes(&self) -> impl Iterator<Item = &str> {
        self.get_attribute("class")
            .unwrap_or("")
            .split_ascii_whitespace()
    }

    /// Returns `true` if the element's `class` attribute contains `class_name`.
    #[must_use]
    pub fn has_class(&self, class_name: &str) -> bool {
        !class_name.is_empty() && self.classes().any(|token| token == class_name)
    }
}

/// Variant data stored inside a DOM [`Node`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    /// Root document container.
    Document,
    /// Document type declaration (`<!DOCTYPE ...>`).
    DocumentType(DocumentTypeData),
    /// Element node (`<tag ...>`).
    Element(ElementData),
    /// Character data text node.
    Text(String),
    /// HTML comment node (`<!-- ... -->`).
    Comment(String),
}

impl NodeKind {
    /// Returns `true` if this node is a [`NodeKind::Document`].
    #[must_use]
    pub const fn is_document(&self) -> bool {
        matches!(self, Self::Document)
    }

    /// Returns `true` if this node is a [`NodeKind::DocumentType`].
    #[must_use]
    pub const fn is_doctype(&self) -> bool {
        matches!(self, Self::DocumentType(_))
    }

    /// Returns `true` if this node is a [`NodeKind::Element`].
    #[must_use]
    pub const fn is_element(&self) -> bool {
        matches!(self, Self::Element(_))
    }

    /// Returns `true` if this node is a [`NodeKind::Text`].
    #[must_use]
    pub const fn is_text(&self) -> bool {
        matches!(self, Self::Text(_))
    }

    /// Returns `true` if this node is a [`NodeKind::Comment`].
    #[must_use]
    pub const fn is_comment(&self) -> bool {
        matches!(self, Self::Comment(_))
    }

    /// Returns [`ElementData`] if this node is an element.
    #[must_use]
    pub const fn as_element(&self) -> Option<&ElementData> {
        match self {
            Self::Element(data) => Some(data),
            _ => None,
        }
    }

    /// Returns mutable [`ElementData`] if this node is an element.
    #[must_use]
    pub fn as_element_mut(&mut self) -> Option<&mut ElementData> {
        match self {
            Self::Element(data) => Some(data),
            _ => None,
        }
    }

    /// Returns [`DocumentTypeData`] if this node is a document type.
    #[must_use]
    pub const fn as_doctype(&self) -> Option<&DocumentTypeData> {
        match self {
            Self::DocumentType(data) => Some(data),
            _ => None,
        }
    }

    /// Returns the text slice if this node is a [`NodeKind::Text`].
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(data) => Some(data.as_str()),
            _ => None,
        }
    }

    /// Returns mutable text content if this node is a [`NodeKind::Text`].
    #[must_use]
    pub fn as_text_mut(&mut self) -> Option<&mut String> {
        match self {
            Self::Text(data) => Some(data),
            _ => None,
        }
    }

    /// Returns the comment slice if this node is a [`NodeKind::Comment`].
    #[must_use]
    pub fn as_comment(&self) -> Option<&str> {
        match self {
            Self::Comment(data) => Some(data.as_str()),
            _ => None,
        }
    }
}

/// A single node in a [`Document`](crate::Document) tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// Stable arena identifier.
    pub id: NodeId,
    /// Node payload.
    pub kind: NodeKind,
    /// Parent node identifier, or `None` for the root or detached nodes.
    pub parent: Option<NodeId>,
    /// Ordered child node identifiers.
    pub children: Vec<NodeId>,
}

impl Node {
    /// Returns [`ElementData`] if this node is an element.
    #[must_use]
    pub const fn as_element(&self) -> Option<&ElementData> {
        self.kind.as_element()
    }

    /// Returns mutable [`ElementData`] if this node is an element.
    #[must_use]
    pub fn as_element_mut(&mut self) -> Option<&mut ElementData> {
        self.kind.as_element_mut()
    }
}
