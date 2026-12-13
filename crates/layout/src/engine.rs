//! Layout tree construction and block/inline normal-flow calculation.

use css::{BorderStyle, Display};
use dom::{Document, NodeId, NodeKind};
use style::{ComputedSize, ComputedStyle, StyleMap};

use crate::box_model::{EdgeSizes, Rect, Viewport};
use crate::text::{layout_text_lines, line_height, measure_text_width};
use crate::tree::{BoxKind, LayoutBox, LayoutNodeId, LayoutTree};

/// Maximum recursion depth for layout tree construction and formatting to
/// prevent stack overflow on deeply nested hostile documents.
const MAX_LAYOUT_DEPTH: usize = 512;

/// Builds a [`LayoutTree`] from `doc` and `styles` and calculates positions and
/// dimensions for the given `viewport`.
#[must_use]
pub fn layout_document(doc: &Document, styles: &StyleMap, viewport: Viewport) -> LayoutTree {
    let mut builder = LayoutBuilder {
        doc,
        styles,
        boxes: Vec::new(),
    };

    let root = doc
        .document_element()
        .and_then(|root_dom| builder.build_element_box(root_dom, 0));

    let mut tree = LayoutTree {
        boxes: builder.boxes,
        root,
        viewport,
    };

    if let Some(root_id) = root {
        let containing = Rect::new(0.0, 0.0, viewport.width, viewport.height);
        layout_block(&mut tree, root_id, containing, 0);
    }

    tree
}

struct LayoutBuilder<'a> {
    doc: &'a Document,
    styles: &'a StyleMap,
    boxes: Vec<LayoutBox>,
}

impl LayoutBuilder<'_> {
    fn alloc_box(
        &mut self,
        dom_node: Option<NodeId>,
        kind: BoxKind,
        style: ComputedStyle,
    ) -> LayoutNodeId {
        let id = LayoutNodeId(self.boxes.len());
        self.boxes.push(LayoutBox {
            id,
            dom_node,
            kind,
            style,
            dimensions: Default::default(),
            lines: Vec::new(),
            overflow_x: false,
            overflow_y: false,
            children: Vec::new(),
        });
        id
    }

    fn build_element_box(&mut self, dom_id: NodeId, depth: usize) -> Option<LayoutNodeId> {
        if depth >= MAX_LAYOUT_DEPTH {
            return None;
        }
        let style = self.styles.get(dom_id)?.clone();
        if style.display == Display::None {
            return None;
        }

        let kind = match style.display {
            Display::Inline => BoxKind::InlineNode,
            Display::InlineBlock => BoxKind::InlineBlockNode,
            // Block, Flex, Grid currently use BlockNode until Flexbox/Grid are implemented.
            Display::Block | Display::Flex | Display::Grid => BoxKind::BlockNode,
            Display::None => return None,
        };

        let box_id = self.alloc_box(Some(dom_id), kind.clone(), style.clone());
        let mut raw_children = Vec::new();

        for &child_dom in self.doc.children(dom_id) {
            let Some(child_node) = self.doc.get(child_dom) else {
                continue;
            };
            match &child_node.kind {
                NodeKind::Element(_) => {
                    if let Some(child_box) = self.build_element_box(child_dom, depth + 1) {
                        raw_children.push(child_box);
                    }
                }
                NodeKind::Text(text) => {
                    if !text.trim().is_empty() || kind.is_inline_level() {
                        let text_box = self.alloc_box(
                            Some(child_dom),
                            BoxKind::TextRun(text.clone()),
                            style.clone(),
                        );
                        raw_children.push(text_box);
                    }
                }
                NodeKind::Document | NodeKind::DocumentType(_) | NodeKind::Comment(_) => {}
            }
        }

        let final_children = if kind.is_block_level() {
            self.normalize_block_children(raw_children, &style)
        } else {
            raw_children
        };

        self.boxes[box_id.0].children = final_children;
        Some(box_id)
    }

    /// If a block container has both block-level and inline-level children,
    /// wraps contiguous inline-level runs in [`BoxKind::AnonymousBlock`].
    fn normalize_block_children(
        &mut self,
        children: Vec<LayoutNodeId>,
        parent_style: &ComputedStyle,
    ) -> Vec<LayoutNodeId> {
        let has_block = children
            .iter()
            .any(|&id| self.boxes[id.0].kind.is_block_level());
        let has_inline = children
            .iter()
            .any(|&id| self.boxes[id.0].kind.is_inline_level());

        if !(has_block && has_inline) {
            return children;
        }

        let mut normalized = Vec::new();
        let mut inline_run = Vec::new();

        for child_id in children {
            if self.boxes[child_id.0].kind.is_block_level() {
                if !inline_run.is_empty() {
                    let anon_style = ComputedStyle::inherit_from(Some(parent_style));
                    let anon_id = self.alloc_box(None, BoxKind::AnonymousBlock, anon_style);
                    self.boxes[anon_id.0].children = std::mem::take(&mut inline_run);
                    normalized.push(anon_id);
                }
                normalized.push(child_id);
            } else {
                inline_run.push(child_id);
            }
        }

        if !inline_run.is_empty() {
            let anon_style = ComputedStyle::inherit_from(Some(parent_style));
            let anon_id = self.alloc_box(None, BoxKind::AnonymousBlock, anon_style);
            self.boxes[anon_id.0].children = inline_run;
            normalized.push(anon_id);
        }

        normalized
    }
}

fn resolve_px(size: ComputedSize, containing_len: f32) -> f32 {
    match size {
        ComputedSize::Auto => 0.0,
        ComputedSize::Px(v) => v,
        ComputedSize::Percent(p) => (p / 100.0) * containing_len,
    }
}

fn resolve_edges(
    style: &ComputedStyle,
    containing_width: f32,
) -> (EdgeSizes, EdgeSizes, EdgeSizes) {
    let padding = EdgeSizes {
        top: resolve_px(style.padding.top, containing_width).max(0.0),
        right: resolve_px(style.padding.right, containing_width).max(0.0),
        bottom: resolve_px(style.padding.bottom, containing_width).max(0.0),
        left: resolve_px(style.padding.left, containing_width).max(0.0),
    };

    let bw = if style.border.style == BorderStyle::None {
        0.0
    } else {
        style.border.width_px.max(0.0)
    };
    let border = EdgeSizes {
        top: bw,
        right: bw,
        bottom: bw,
        left: bw,
    };

    let margin = EdgeSizes {
        top: resolve_px(style.margin.top, containing_width),
        right: resolve_px(style.margin.right, containing_width),
        bottom: resolve_px(style.margin.bottom, containing_width),
        left: resolve_px(style.margin.left, containing_width),
    };

    (margin, border, padding)
}

fn layout_block(tree: &mut LayoutTree, box_id: LayoutNodeId, containing: Rect, depth: usize) {
    if depth >= MAX_LAYOUT_DEPTH {
        return;
    }
    let style = tree.boxes[box_id.0].style.clone();
    let (mut margin, border, padding) = resolve_edges(&style, containing.width);

    let horizontal_chrome = border.horizontal() + padding.horizontal();
    let content_width = match style.width {
        ComputedSize::Auto => (containing.width - margin.horizontal() - horizontal_chrome).max(0.0),
        ComputedSize::Px(w) => w.max(0.0),
        ComputedSize::Percent(p) => ((p / 100.0) * containing.width).max(0.0),
    };

    // Handle `margin: auto` horizontal centering when width is explicitly set.
    if !matches!(style.width, ComputedSize::Auto) {
        let used = content_width + horizontal_chrome;
        let remaining = (containing.width - used).max(0.0);
        match (style.margin.left, style.margin.right) {
            (ComputedSize::Auto, ComputedSize::Auto) => {
                margin.left = remaining * 0.5;
                margin.right = remaining * 0.5;
            }
            (ComputedSize::Auto, _) => {
                margin.left = (remaining - margin.right).max(0.0);
            }
            (_, ComputedSize::Auto) => {
                margin.right = (remaining - margin.left).max(0.0);
            }
            _ => {}
        }
    }

    let content_x = containing.x + margin.left + border.left + padding.left;
    let content_y = containing.y + margin.top + border.top + padding.top;

    {
        let dims = &mut tree.boxes[box_id.0].dimensions;
        dims.margin = margin;
        dims.border = border;
        dims.padding = padding;
        dims.content = Rect::new(content_x, content_y, content_width, 0.0);
    }

    let children = tree.boxes[box_id.0].children.clone();
    let content_rect = Rect::new(content_x, content_y, content_width, 0.0);

    let (auto_height, max_child_right) = if children.is_empty() {
        (0.0, content_x)
    } else if tree.boxes[children[0].0].kind.is_block_level() {
        layout_block_children(tree, &children, content_rect, depth)
    } else {
        layout_inline_children(tree, &children, content_rect, &style, depth)
    };

    let (final_height, explicit_height) = match style.height {
        ComputedSize::Auto => (auto_height, false),
        ComputedSize::Px(h) => (h.max(0.0), true),
        ComputedSize::Percent(p) => (((p / 100.0) * containing.height).max(0.0), true),
    };

    let bx = &mut tree.boxes[box_id.0];
    bx.dimensions.content.height = final_height;
    bx.overflow_x = max_child_right > (content_x + content_width + 0.01);
    bx.overflow_y = explicit_height && auto_height > (final_height + 0.01);
}

fn layout_block_children(
    tree: &mut LayoutTree,
    children: &[LayoutNodeId],
    containing: Rect,
    depth: usize,
) -> (f32, f32) {
    let mut cursor_y = containing.y;
    let mut max_right = containing.x;

    for &child_id in children {
        let child_containing =
            Rect::new(containing.x, cursor_y, containing.width, containing.height);
        layout_block(tree, child_id, child_containing, depth + 1);

        let margin_box = tree.boxes[child_id.0].dimensions.margin_box();
        cursor_y += margin_box.height;
        max_right = max_right.max(margin_box.right());
    }

    (cursor_y - containing.y, max_right)
}

fn layout_inline_children(
    tree: &mut LayoutTree,
    children: &[LayoutNodeId],
    containing: Rect,
    container_style: &ComputedStyle,
    depth: usize,
) -> (f32, f32) {
    if depth >= MAX_LAYOUT_DEPTH {
        return (0.0, containing.x);
    }
    let mut cursor_x = containing.x;
    let mut cursor_y = containing.y;
    let mut current_line_height = line_height(container_style.font_size_px);
    let mut max_right = containing.x;

    for &child_id in children {
        let kind = tree.boxes[child_id.0].kind.clone();
        match kind {
            BoxKind::TextRun(text) => {
                let remaining_w = (containing.right() - cursor_x).max(0.0);
                let font_size = tree.boxes[child_id.0].style.font_size_px;
                let align = container_style.text_align;

                // If the first word doesn't fit on the current line and we're not
                // at line start, wrap to a new line first.
                let first_word_w = text
                    .split_ascii_whitespace()
                    .next()
                    .map_or(0.0, |w| measure_text_width(w, font_size));
                if cursor_x > containing.x && remaining_w < first_word_w {
                    cursor_x = containing.x;
                    cursor_y += current_line_height;
                    current_line_height = line_height(font_size);
                }

                let (lines, used_w, used_h) = layout_text_lines(
                    &text,
                    containing.width,
                    font_size,
                    cursor_x,
                    cursor_y,
                    align,
                );

                let bx = &mut tree.boxes[child_id.0];
                bx.dimensions.content = Rect::new(cursor_x, cursor_y, used_w, used_h);
                if let Some(last_line) = lines.last() {
                    max_right = max_right.max(last_line.rect.right());
                    if lines.len() > 1 {
                        cursor_y = last_line.rect.y;
                        cursor_x = last_line.rect.right();
                    } else {
                        cursor_x += last_line.rect.width;
                    }
                    current_line_height = current_line_height.max(last_line.rect.height);
                }
                bx.lines = lines;
                bx.overflow_x = max_right > (containing.right() + 0.01);
            }
            BoxKind::InlineBlockNode => {
                let style = tree.boxes[child_id.0].style.clone();
                let (margin, border, padding) = resolve_edges(&style, containing.width);
                let inner_w = match style.width {
                    ComputedSize::Auto => containing.width,
                    ComputedSize::Px(w) => w.max(0.0),
                    ComputedSize::Percent(p) => ((p / 100.0) * containing.width).max(0.0),
                };
                let outer_w =
                    inner_w + margin.horizontal() + border.horizontal() + padding.horizontal();
                if cursor_x > containing.x && cursor_x + outer_w > containing.right() {
                    cursor_x = containing.x;
                    cursor_y += current_line_height;
                    current_line_height = line_height(container_style.font_size_px);
                }
                layout_block(
                    tree,
                    child_id,
                    Rect::new(cursor_x, cursor_y, outer_w, containing.height),
                    depth + 1,
                );
                let mb = tree.boxes[child_id.0].dimensions.margin_box();
                cursor_x += mb.width;
                current_line_height = current_line_height.max(mb.height);
                max_right = max_right.max(mb.right());
            }
            BoxKind::InlineNode => {
                let grand_children = tree.boxes[child_id.0].children.clone();
                let inline_style = tree.boxes[child_id.0].style.clone();
                let (margin, border, padding) = resolve_edges(&inline_style, containing.width);

                let start_x = cursor_x + margin.left + border.left + padding.left;
                let start_y = cursor_y + margin.top + border.top + padding.top;
                let (inner_h, inner_right) = layout_inline_children(
                    tree,
                    &grand_children,
                    Rect::new(
                        start_x,
                        start_y,
                        (containing.right() - start_x).max(0.0),
                        0.0,
                    ),
                    &inline_style,
                    depth + 1,
                );
                let inner_w = (inner_right - start_x).max(0.0);

                let bx = &mut tree.boxes[child_id.0];
                bx.dimensions.margin = margin;
                bx.dimensions.border = border;
                bx.dimensions.padding = padding;
                bx.dimensions.content = Rect::new(start_x, start_y, inner_w, inner_h);

                cursor_x = inner_right + padding.right + border.right + margin.right;
                current_line_height = current_line_height.max(bx.dimensions.margin_box().height);
                max_right = max_right.max(bx.dimensions.margin_box().right());
            }
            BoxKind::BlockNode | BoxKind::AnonymousBlock => {}
        }
    }

    let total_height = if children.is_empty() {
        0.0
    } else {
        (cursor_y - containing.y) + current_line_height
    };

    (total_height, max_right)
}
