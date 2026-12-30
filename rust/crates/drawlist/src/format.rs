//! The draw list: a frame as an array of 32-bit words.
//!
//! WORDS. A word is an integer or a 32-bit float.
//!   color     0xAARRGGBB, not premultiplied
//!   string    the number of UTF-16 code units, then two units per word, the first one in the low half
//!   matrix    a, b, c, d, e, f: x' = a*x + c*y + e, y' = b*x + d*y + f
//!
//! FRAME
//!   header     8 words: magic, version, width (float), height (float), dpr (float), background color,
//!              number of the words in the resource section, number of the words in the drawing section
//!   resources  Instructions that define and delete resources and update surfaces. The host has to execute them once,
//!              in order, for EVERY frame it gets, also if it does not draw that frame.
//!              Each one is an opcode, the number of its arguments, and the arguments.
//!   drawing    Instructions that draw the frame. The host can replay them as often as it likes until the next frame.
//!              Each one is a word `opcode | argumentCount << 8` and the arguments.
//!
//! Ids are positive, one range for each kind of resource, and are not used again.
//!
//! The units are those of the chart: points on Apple platforms, dp on Android. y goes down. The host scales by `dpr`
//! before it draws.

/// "ECDL"
pub const MAGIC: u32 = 0x4C44_4345;
pub const VERSION: u32 = 1;
pub const HEADER_WORDS: usize = 8;

/// Instructions of the resource section.
pub mod resource {
    /// id, then the segments: a verb followed by its points, as floats.
    pub const DEFINE_PATH: u32 = 1;
    pub const DELETE_PATH: u32 = 2;
    /// id, string
    pub const DEFINE_TEXT: u32 = 3;
    pub const DELETE_TEXT: u32 = 4;
    /// id, size (float), flags (1 bold, 2 italic), family (0 sans-serif, 1 serif, 2 monospace, 3 named),
    /// the name of the family as a string (empty unless named)
    pub const DEFINE_FONT: u32 = 5;
    pub const DELETE_FONT: u32 = 6;
    /// id, then x, y, width, height of each rect, as floats
    pub const DEFINE_RECTS: u32 = 7;
    /// id, size (float), then the center x, y of each square, as floats. The same kind of resource as rects.
    pub const DEFINE_SQUARES: u32 = 8;
    pub const DELETE_RECTS: u32 = 9;
    /// id, string: what the app has set as the image, a URL, a path or a data URI. The host has the image already: it gave
    /// its size. It has to keep it until the id is deleted.
    pub const DEFINE_IMAGE_URL: u32 = 10;
    /// id, width, height (integers), then one color per pixel, row by row from the top
    pub const DEFINE_IMAGE_PIXELS: u32 = 11;
    /// id, width, height, dpr (floats), then drawing instructions. The host draws them on a transparent bitmap of
    /// width * dpr × height * dpr pixels.
    pub const DEFINE_IMAGE_SCENE: u32 = 12;
    pub const DELETE_IMAGE: u32 = 13;
    /// id, flags (1: clear the surface first), fade (float), then drawing instructions. A surface is a transparent
    /// bitmap of the size of the frame whose pixels stay from frame to frame. It is created with the first update.
    /// Before drawing, its pixels are multiplied by `fade`.
    pub const UPDATE_SURFACE: u32 = 14;
    pub const DELETE_SURFACE: u32 = 15;
}

/// Segments of a path. The first one of a path is always `MOVE`.
pub mod verb {
    /// x, y
    pub const MOVE: u32 = 0;
    /// x, y
    pub const LINE: u32 = 1;
    /// control x, y, end x, y
    pub const QUAD: u32 = 2;
    /// control 1 x, y, control 2 x, y, end x, y
    pub const CUBIC: u32 = 3;
    pub const CLOSE: u32 = 4;
}

/// Instructions of the drawing section.
///
/// `SAVE` and `RESTORE` cover transform, clip, opacity, shadow and blend mode. The paint and the stroke style are not
/// part of that state: they stay as they are until they are set again. At the beginning of a drawing section, of a
/// scene, of a surface update and of a layer they are undefined, and after a layer as well.
pub mod op {
    pub const SAVE: u32 = 32;
    pub const RESTORE: u32 = 33;
    /// matrix, to concatenate
    pub const TRANSFORM: u32 = 34;
    /// The alpha (float) of the following fills, strokes, texts and images
    pub const OPACITY: u32 = 35;
    /// blur, offset x, offset y (floats), color. In units of the frame, whatever the transform is.
    /// The color is 0 for no shadow.
    pub const SHADOW: u32 = 36;
    /// 0 source-over, 1 lighter, 2 multiply, 3 screen, 4 overlay, 5 darken, 6 lighten, 7 color-dodge, 8 color-burn,
    /// 9 hard-light, 10 soft-light, 11 difference, 12 exclusion, 13 hue, 14 saturation, 15 color, 16 luminosity,
    /// 17 destination-out, 18 copy, 19 xor
    pub const BLEND: u32 = 37;
    /// path id, then a matrix or nothing. Intersects the clip with the path, whose points are transformed by the matrix
    /// and then by the present transform.
    pub const CLIP_PATH: u32 = 38;
    /// Nothing that follows is visible.
    pub const CLIP_ALL: u32 = 39;

    /// color
    pub const PAINT_COLOR: u32 = 40;
    /// x, y, x2, y2, then offset and color of each stop. The end colors extend beyond the gradient.
    pub const PAINT_LINEAR_GRADIENT: u32 = 41;
    /// x, y, radius, then offset and color of each stop
    pub const PAINT_RADIAL_GRADIENT: u32 = 42;
    /// image id, repeat (1: in x, 2: in y, 3: both), alpha, x, y, rotation, scale x, scale y (floats).
    /// The image, one unit per pixel, is scaled, then rotated, then moved.
    pub const PAINT_PATTERN: u32 = 43;
    /// width, cap (0 butt, 1 round, 2 square) | join (0 miter, 1 round, 2 bevel) << 8, miter limit, dash offset, then the
    /// dash lengths
    pub const STROKE_STYLE: u32 = 44;

    /// path id, with the nonzero winding rule. Then nothing, or a number: the path is made of many shapes, like the symbols
    /// of a large series, and each one has so many subpaths. The host can draw such a path in parts if that is faster, but
    /// a translucent paint must not add up where the parts overlap.
    pub const FILL_PATH: u32 = 45;
    /// like `FILL_PATH`
    pub const STROKE_PATH: u32 = 46;
    /// rects id, then 1 to paint them like one path: where they overlap, a translucent paint does not add up.
    /// 0 to paint one after the other.
    pub const FILL_RECTS: u32 = 47;
    /// text id, font id, x, y (floats), align (0 left, 1 center, 2 right) | baseline (0 alphabetic, 1 top, 2 middle,
    /// 3 bottom) << 8, 1 to stroke
    pub const DRAW_TEXT: u32 = 48;
    /// image id, source x, y, width, height in pixels of the image (width 0: all of it), x, y, width, height
    pub const DRAW_IMAGE: u32 = 49;

    /// What follows is drawn on an empty surface of the size of the frame, up to `END_LAYER`, which draws the result.
    /// The transform and the clip stay as they are, and there is no opacity, shadow or blend mode.
    pub const BEGIN_LAYER: u32 = 50;
    pub const END_LAYER: u32 = 51;
    /// surface id. It covers the whole frame.
    pub const DRAW_SURFACE: u32 = 52;
}

pub(crate) fn float(value: f64) -> u32 {
    (value as f32).to_bits()
}

pub(crate) fn encode_string(string: &str, words: &mut Vec<u32>) {
    let count = words.len();
    words.push(0);
    let mut units = string.encode_utf16();
    let mut length = 0;
    while let Some(low) = units.next() {
        let high = units.next();
        length += 1 + high.is_some() as u32;
        words.push(low as u32 | (high.unwrap_or(0) as u32) << 16);
    }
    words[count] = length;
}
