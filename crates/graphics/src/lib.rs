//! Foundational graphics and media contracts.
//!
//! These backend-independent descriptors do not decode images, parse/render SVG,
//! execute Canvas commands, or decode/play media yet.

use std::fmt;

/// Stable identifier for a graphics resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResourceId(pub u64);

/// Pixel dimensions for an image resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSize {
    pub width: u32,
    pub height: u32,
}

/// Metadata passed between loading, decoding, and rendering layers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageResource {
    pub id: ResourceId,
    pub mime_type: Option<String>,
    pub size: Option<ImageSize>,
    pub encoded_bytes: usize,
}

/// Image resource lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceState {
    Pending,
    Ready,
    Failed,
    Released,
}

/// Bounded SVG source container. Parsing and rendering remain deferred.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SvgSource {
    source: String,
}

impl SvgSource {
    pub const MAX_SOURCE_BYTES: usize = 4 * 1024 * 1024;

    pub fn new(source: String) -> Result<Self, GraphicsError> {
        if source.len() > Self::MAX_SOURCE_BYTES {
            return Err(GraphicsError::ResourceTooLarge);
        }
        let trimmed = source.trim_start();
        if !trimmed.starts_with("<svg") && !trimmed.starts_with("<?xml") {
            return Err(GraphicsError::InvalidSvgRoot);
        }
        Ok(Self { source })
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.source
    }
}

/// Backend-independent Canvas 2D command vocabulary.
#[derive(Debug, Clone, PartialEq)]
pub enum CanvasCommand {
    Save,
    Restore,
    ClearRect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    },
    FillRect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: [u8; 4],
    },
    StrokeRect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: [u8; 4],
        line_width: f32,
    },
}

/// Media resource kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Audio,
    Video,
}

/// Host-neutral media source metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaSource {
    pub id: ResourceId,
    pub kind: MediaKind,
    pub mime_type: Option<String>,
    pub duration_millis: Option<u64>,
}

/// Validation errors for graphics descriptors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsError {
    ResourceTooLarge,
    InvalidSvgRoot,
}

impl fmt::Display for GraphicsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ResourceTooLarge => f.write_str("graphics resource exceeds size limit"),
            Self::InvalidSvgRoot => f.write_str("SVG source has no recognizable root"),
        }
    }
}

impl std::error::Error for GraphicsError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_source_rejects_unrecognized_content() {
        assert_eq!(
            SvgSource::new("<html/>".to_owned()),
            Err(GraphicsError::InvalidSvgRoot)
        );
    }

    #[test]
    fn canvas_commands_are_backend_independent_data() {
        let command = CanvasCommand::FillRect {
            x: 1.0,
            y: 2.0,
            width: 3.0,
            height: 4.0,
            color: [1, 2, 3, 255],
        };
        assert!(matches!(command, CanvasCommand::FillRect { .. }));
    }
}
