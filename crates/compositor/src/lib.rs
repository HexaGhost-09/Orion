//! Backend-independent compositing primitives.
//!
//! Models layer identity, bounds, ordering, and damage regions. GPU submission,
//! scrolling, surface allocation, and presentation are future work.

/// Stable identifier for a compositor layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LayerId(pub u64);

/// Axis-aligned compositor-space rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

/// Composited surface/layer description.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub id: LayerId,
    pub bounds: Rect,
    pub z_index: i32,
    pub opacity: f32,
    pub visible: bool,
}

/// Region that must be repainted after content or geometry changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamageRect(pub Rect);

/// Ordered scene snapshot submitted to a compositor backend.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CompositorScene {
    layers: Vec<Layer>,
    damage: Vec<DamageRect>,
}

impl CompositorScene {
    pub fn add_layer(&mut self, layer: Layer) -> Result<(), SceneError> {
        if !layer.bounds.is_valid() {
            return Err(SceneError::InvalidBounds);
        }
        if !layer.opacity.is_finite() || !(0.0..=1.0).contains(&layer.opacity) {
            return Err(SceneError::InvalidOpacity);
        }
        if self.layers.iter().any(|item| item.id == layer.id) {
            return Err(SceneError::DuplicateLayer);
        }
        self.layers.push(layer);
        self.layers.sort_by_key(|item| (item.z_index, item.id));
        Ok(())
    }

    pub fn add_damage(&mut self, damage: DamageRect) -> Result<(), SceneError> {
        if !damage.0.is_valid() {
            return Err(SceneError::InvalidBounds);
        }
        self.damage.push(damage);
        Ok(())
    }

    #[must_use]
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    #[must_use]
    pub fn damage(&self) -> &[DamageRect] {
        &self.damage
    }

    pub fn clear_damage(&mut self) {
        self.damage.clear();
    }
}

/// Validation failures for a compositor scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneError {
    InvalidBounds,
    InvalidOpacity,
    DuplicateLayer,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_are_kept_in_stable_paint_order() {
        let mut scene = CompositorScene::default();
        for (id, z_index) in [(LayerId(2), 2), (LayerId(1), 1)] {
            scene
                .add_layer(Layer {
                    id,
                    bounds: Rect {
                        x: 0.0,
                        y: 0.0,
                        width: 10.0,
                        height: 10.0,
                    },
                    z_index,
                    opacity: 1.0,
                    visible: true,
                })
                .unwrap();
        }
        assert_eq!(scene.layers()[0].id, LayerId(1));
    }
}
