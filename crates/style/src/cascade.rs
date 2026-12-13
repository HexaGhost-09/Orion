//! Stylesheet association, cascade ordering, and DOM style computation.

use std::collections::HashMap;

use css::{parse_declarations, parse_stylesheet, Declaration, Property, Specificity, Stylesheet};
use dom::{Document, Node, NodeId};

use crate::computed::{ComputedStyle, INITIAL_FONT_SIZE_PX};
use crate::matching::matches_selector_list;

/// Origin of a stylesheet in the CSS cascade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Origin {
    /// Browser/engine default user-agent stylesheet.
    UserAgent = 0,
    /// Page author stylesheet (`<style>` or external CSS).
    Author = 1,
}

/// Collection of user-agent and author [`Stylesheet`]s associated with a document.
#[derive(Debug, Clone, Default)]
pub struct StylesheetSet {
    user_agent: Vec<Stylesheet>,
    author: Vec<Stylesheet>,
}

impl StylesheetSet {
    /// Creates an empty [`StylesheetSet`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a [`StylesheetSet`] preloaded with minimal HTML user-agent defaults
    /// (for example block display on `html`, `body`, `div`, `p`, `h1`..`h6`).
    #[must_use]
    pub fn with_default_html_ua() -> Self {
        let mut set = Self::new();
        let ua_css = "
            html, body, div, p, section, article, header, footer, main, nav, aside,
            ul, ol, li, figure, figcaption, blockquote, pre, form, hr,
            h1, h2, h3, h4, h5, h6 { display: block; }
            head, style, script, meta, link, title { display: none; }
            h1 { font-size: 32px; font-weight: bold; }
            h2 { font-size: 24px; font-weight: bold; }
            h3 { font-size: 18px; font-weight: bold; }
        ";
        set.add_user_agent(parse_stylesheet(ua_css));
        set
    }

    /// Adds a user-agent [`Stylesheet`].
    pub fn add_user_agent(&mut self, stylesheet: Stylesheet) {
        self.user_agent.push(stylesheet);
    }

    /// Adds an author [`Stylesheet`].
    pub fn add_author(&mut self, stylesheet: Stylesheet) {
        self.author.push(stylesheet);
    }

    /// Extracts and parses all `<style>` elements in `doc` as author stylesheets.
    pub fn collect_from_document(&mut self, doc: &Document) {
        for style_id in doc.get_elements_by_tag_name("style") {
            let css_text = doc.text_content(style_id);
            if !css_text.trim().is_empty() {
                self.add_author(parse_stylesheet(&css_text));
            }
        }
    }
}

/// Map from DOM [`NodeId`] to its resolved [`ComputedStyle`].
#[derive(Debug, Clone, Default)]
pub struct StyleMap {
    styles: HashMap<NodeId, ComputedStyle>,
}

impl StyleMap {
    /// Returns the [`ComputedStyle`] for `node_id`, if it is an element in the map.
    #[must_use]
    pub fn get(&self, node_id: NodeId) -> Option<&ComputedStyle> {
        self.styles.get(&node_id)
    }

    /// Returns the number of styled elements.
    #[must_use]
    pub fn len(&self) -> usize {
        self.styles.len()
    }

    /// Returns `true` if no elements have been styled.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.styles.is_empty()
    }
}

struct MatchedDeclaration<'a> {
    important: bool,
    origin: Origin,
    specificity: Specificity,
    order: usize,
    declaration: &'a Declaration,
}

/// Computes styles for every element in `doc` using `stylesheets` and inline
/// `style` attributes.
#[must_use]
pub fn compute_styles(doc: &Document, stylesheets: &StylesheetSet) -> StyleMap {
    let mut styles: HashMap<NodeId, ComputedStyle> = HashMap::new();
    let mut root_font_size_px = INITIAL_FONT_SIZE_PX;
    let doc_element = doc.document_element();

    for node_id in doc.descendants(doc.root()) {
        let Some(el) = doc.get(node_id).and_then(Node::as_element) else {
            continue;
        };

        let parent_style = doc
            .parent(node_id)
            .and_then(|pid| styles.get(&pid))
            .cloned();
        let mut computed = ComputedStyle::inherit_from(parent_style.as_ref());

        let mut matched: Vec<MatchedDeclaration<'_>> = Vec::new();
        let mut order = 0usize;

        for sheet in &stylesheets.user_agent {
            collect_matching_rules(
                doc,
                node_id,
                sheet,
                Origin::UserAgent,
                &mut order,
                &mut matched,
            );
        }
        for sheet in &stylesheets.author {
            collect_matching_rules(
                doc,
                node_id,
                sheet,
                Origin::Author,
                &mut order,
                &mut matched,
            );
        }

        let inline_decls = el
            .get_attribute("style")
            .map(parse_declarations)
            .unwrap_or_default();
        for decl in &inline_decls {
            matched.push(MatchedDeclaration {
                important: decl.important,
                origin: Origin::Author,
                specificity: Specificity::new(u32::MAX, 0, 0),
                order,
                declaration: decl,
            });
            order += 1;
        }

        matched.sort_by(|a, b| {
            a.important
                .cmp(&b.important)
                .then_with(|| a.origin.cmp(&b.origin))
                .then_with(|| a.specificity.cmp(&b.specificity))
                .then_with(|| a.order.cmp(&b.order))
        });

        // Apply `font-size` and `color` first so `em` units and `currentColor`
        // (such as omitted border colors) on the same element use the final resolved values.
        for item in &matched {
            if matches!(
                item.declaration.property,
                Property::FontSize | Property::Color
            ) {
                computed.apply_declaration(
                    item.declaration,
                    parent_style.as_ref(),
                    root_font_size_px,
                );
            }
        }
        if Some(node_id) == doc_element {
            root_font_size_px = computed.font_size_px;
        }

        for item in &matched {
            if !matches!(
                item.declaration.property,
                Property::FontSize | Property::Color
            ) {
                computed.apply_declaration(
                    item.declaration,
                    parent_style.as_ref(),
                    root_font_size_px,
                );
            }
        }

        styles.insert(node_id, computed);
    }

    StyleMap { styles }
}

fn collect_matching_rules<'a>(
    doc: &Document,
    node_id: NodeId,
    sheet: &'a Stylesheet,
    origin: Origin,
    order: &mut usize,
    out: &mut Vec<MatchedDeclaration<'a>>,
) {
    for rule in &sheet.rules {
        if let Some(specificity) = matches_selector_list(doc, node_id, &rule.selectors) {
            for decl in &rule.declarations {
                out.push(MatchedDeclaration {
                    important: decl.important,
                    origin,
                    specificity,
                    order: *order,
                    declaration: decl,
                });
                *order += 1;
            }
        }
    }
}
