// Ported from zrender/src/graphic/constants.ts and zrender/src/config.ts — keep in sync with upstream

// Bit masks to check which parts of element needs to be updated.
pub const REDRAW_BIT: u8 = 1;
pub const STYLE_CHANGED_BIT: u8 = 2;
pub const SHAPE_CHANGED_BIT: u8 = 4;

/// Determine when to turn on dark mode based on the luminance of backgroundColor
pub const DARK_MODE_THRESHOLD: f64 = 0.4;

/// Color of default dark label.
pub const DARK_LABEL_COLOR: &str = "#333";

/// Color of default light label.
pub const LIGHT_LABEL_COLOR: &str = "#ccc";

/// Color of default light label.
pub const LIGHTER_LABEL_COLOR: &str = "#eee";
