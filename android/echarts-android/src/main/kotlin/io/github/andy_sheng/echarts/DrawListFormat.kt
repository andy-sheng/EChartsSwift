// The draw list: a frame as an array of 32-bit words. Mirrors rust/crates/drawlist/src/format.rs —
// keep in sync; the unit test compares every constant with that file.
//
// WORDS. A word is an integer or a 32-bit float.
//   color     0xAARRGGBB, not premultiplied — the layout of an Android color int
//   string    the number of UTF-16 code units, then two units per word, the first one in the low half
//   matrix    a, b, c, d, e, f: x' = a*x + c*y + e, y' = b*x + d*y + f
//
// FRAME
//   header     8 words: magic, version, width (float), height (float), dpr (float), background color,
//              number of the words in the resource section, number of the words in the drawing section
//   resources  Execute once, in order, for EVERY frame, also if it is not drawn.
//              Each one is an opcode, the number of its arguments, and the arguments.
//   drawing    Replay as often as wanted until the next frame.
//              Each one is a word `opcode | argumentCount << 8` and the arguments.
//
// The units are those of the chart: dp on Android. y goes down. The host scales by `dpr` before it draws.

package io.github.andy_sheng.echarts

object DrawListFormat {
    /** "ECDL" */
    const val MAGIC = 0x4C444345
    const val VERSION = 1
    const val HEADER_WORDS = 8

    // ------------------------------------------------------------------ Resources

    /** id, then the segments: a verb followed by its points, as floats. */
    const val DEFINE_PATH = 1
    const val DELETE_PATH = 2
    /** id, string */
    const val DEFINE_TEXT = 3
    const val DELETE_TEXT = 4
    /** id, size (float), flags (1 bold, 2 italic), family (0 sans-serif, 1 serif, 2 monospace,
     *  3 named), the name of the family as a string (empty unless named) */
    const val DEFINE_FONT = 5
    const val DELETE_FONT = 6
    /** id, then x, y, width, height of each rect, as floats */
    const val DEFINE_RECTS = 7
    /** id, size (float), then the center x, y of each square, as floats. Rects. */
    const val DEFINE_SQUARES = 8
    const val DELETE_RECTS = 9
    /** id, string: a URL, a path or a data URI. The host loads it when it likes. */
    const val DEFINE_IMAGE_URL = 10
    /** id, width, height (integers), then one color per pixel, row by row from the top */
    const val DEFINE_IMAGE_PIXELS = 11
    /** id, width, height, dpr (floats), then drawing instructions on a transparent bitmap of
     *  width * dpr × height * dpr pixels. */
    const val DEFINE_IMAGE_SCENE = 12
    const val DELETE_IMAGE = 13
    /** id, flags (1: clear first), fade (float), then drawing instructions. A surface is a transparent
     *  bitmap of the size of the frame whose pixels stay from frame to frame. */
    const val UPDATE_SURFACE = 14
    const val DELETE_SURFACE = 15

    // ------------------------------------------------------------------ Path verbs

    const val MOVE = 0
    const val LINE = 1
    const val QUAD = 2
    const val CUBIC = 3
    const val CLOSE = 4

    // ------------------------------------------------------------------ Drawing
    // SAVE and RESTORE cover transform, clip, opacity, shadow and blend mode. The paint and the stroke
    // style stay until set again; they are undefined at the start of a drawing section, a scene, a
    // surface update and a layer.

    const val SAVE = 32
    const val RESTORE = 33
    /** matrix, to concatenate */
    const val TRANSFORM = 34
    /** the alpha (float) of the following fills, strokes, texts and images */
    const val OPACITY = 35
    /** blur, offset x, offset y (floats), color — in units of the frame, whatever the transform is;
     *  color 0 for no shadow */
    const val SHADOW = 36
    /** 0 source-over, 1 lighter, 2 multiply, 3 screen, 4 overlay, 5 darken, 6 lighten, 7 color-dodge,
     *  8 color-burn, 9 hard-light, 10 soft-light, 11 difference, 12 exclusion, 13 hue, 14 saturation,
     *  15 color, 16 luminosity, 17 destination-out, 18 copy, 19 xor */
    const val BLEND = 37
    /** path id, then a matrix or nothing */
    const val CLIP_PATH = 38
    /** nothing that follows is visible */
    const val CLIP_ALL = 39

    /** color */
    const val PAINT_COLOR = 40
    /** x, y, x2, y2, then offset and color of each stop */
    const val PAINT_LINEAR_GRADIENT = 41
    /** x, y, radius, then offset and color of each stop */
    const val PAINT_RADIAL_GRADIENT = 42
    /** image id, repeat (1 x, 2 y, 3 both), alpha, x, y, rotation, scale x, scale y (floats) */
    const val PAINT_PATTERN = 43
    /** width, cap (0 butt, 1 round, 2 square) | join (0 miter, 1 round, 2 bevel) << 8, miter limit,
     *  dash offset, then the dash lengths */
    const val STROKE_STYLE = 44

    /** path id, with the nonzero winding rule. Then nothing, or the number of subpaths of each shape if the path is made of
     *  many shapes, like the symbols of a large series. A host can draw those in parts; Skia is fast without that. */
    const val FILL_PATH = 45
    /** like FILL_PATH */
    const val STROKE_PATH = 46
    /** rects id, then 1 to paint them like one path, 0 one after the other */
    const val FILL_RECTS = 47
    /** text id, font id, x, y (floats), align (0 left, 1 center, 2 right) | baseline (0 alphabetic,
     *  1 top, 2 middle, 3 bottom) << 8, 1 to stroke */
    const val DRAW_TEXT = 48
    /** image id, source x, y, width, height in pixels (width 0: all of it), x, y, width, height */
    const val DRAW_IMAGE = 49

    /** up to END_LAYER on an empty surface of the size of the frame, which is then drawn. The transform
     *  and the clip stay; there is no opacity, shadow or blend mode. */
    const val BEGIN_LAYER = 50
    const val END_LAYER = 51
    /** surface id, over the whole frame */
    const val DRAW_SURFACE = 52
}
