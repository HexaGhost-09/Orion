//! Render tree traversal converting a [`LayoutTree`] into a [`DisplayList`].

use css::{BorderStyle, Color};
use layout::{BoxKind, LayoutNodeId, LayoutTree, Rect};

use crate::display_list::{DisplayCommand, DisplayList};

/// Maximum recursion depth for paint traversal to prevent stack overflow on
/// hostile deeply nested trees.
const MAX_PAINT_DEPTH: usize = 512;

/// Traverses `tree` in CSS painting order and builds a backend-independent [`DisplayList`].
#[must_use]
pub fn build_display_list(tree: &LayoutTree) -> DisplayList {
    let mut list = DisplayList::new();
    let viewport = tree.viewport();
    let viewport_rect = Rect::new(0.0, 0.0, viewport.width.max(0.0), viewport.height.max(0.0));

    list.push(DisplayCommand::PushClip {
        rect: viewport_rect,
    });
    list.push(DisplayCommand::FillRect {
        rect: viewport_rect,
        color: Color::WHITE,
    });

    if let Some(root_id) = tree.root() {
        paint_box(tree, root_id, &mut list, 0);
    }

    list.push(DisplayCommand::PopClip);
    list
}

fn paint_box(tree: &LayoutTree, box_id: LayoutNodeId, list: &mut DisplayList, depth: usize) {
    if depth >= MAX_PAINT_DEPTH {
        return;
    }
    let Some(bx) = tree.get(box_id) else {
        return;
    };

    if !matches!(bx.kind, BoxKind::TextRun(_) | BoxKind::AnonymousBlock) {
        let border_box = bx.dimensions.border_box();
        if bx.style.background_color.a > 0 && border_box.width > 0.0 && border_box.height > 0.0 {
            list.push(DisplayCommand::FillRect {
                rect: border_box,
                color: bx.style.background_color,
            });
        }

        if bx.style.border.style != BorderStyle::None
            && bx.style.border.width_px > 0.0
            && bx.style.border.color.a > 0
            && border_box.width > 0.0
            && border_box.height > 0.0
        {
            list.push(DisplayCommand::DrawBorder {
                rect: border_box,
                widths: bx.dimensions.border,
                style: bx.style.border.style,
                color: bx.style.border.color,
            });
        }
    }

    let needs_clip = bx.overflow_x || bx.overflow_y;
    if needs_clip {
        list.push(DisplayCommand::PushClip {
            rect: bx.dimensions.padding_box(),
        });
    }

    if matches!(bx.kind, BoxKind::TextRun(_)) {
        for line in &bx.lines {
            if !line.text.is_empty() && bx.style.color.a > 0 {
                list.push(DisplayCommand::DrawText {
                    text: line.text.clone(),
                    rect: line.rect,
                    color: bx.style.color,
                    font_size_px: bx.style.font_size_px,
                });
            }
        }
    }

    for &child_id in &bx.children {
        paint_box(tree, child_id, list, depth + 1);
    }

    if needs_clip {
        list.push(DisplayCommand::PopClip);
    }
}
