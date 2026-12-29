// RenderCore — the draw list: a frame as data, for a host that is not written in Swift.
// Hand-written, not a translation.
//
// `DrawListRecorder` writes it and a host replays it with the 2D API of its platform. So a host needs no knowledge
// of zrender, only one function that is a `switch` over the instructions below. `DrawListReader` is that function
// for a `SceneCanvas`: it documents the meaning, and the tests compare it with direct drawing.
//
// WORDS. A frame is an array of 32-bit words. A word is an integer or a 32-bit float.
//   color     0xAARRGGBB, not premultiplied
//   string    the number of UTF-16 code units, then two units per word, the first one in the low half
//   matrix    a, b, c, d, e, f: x' = a*x + c*y + e, y' = b*x + d*y + f
//
// FRAME
//   header     8 words: magic, version, width (float), height (float), dpr (float), background color,
//              number of the words in the resource section, number of the words in the drawing section
//   resources  Instructions that define and delete resources and update surfaces. The host has to execute them once,
//              in order, for EVERY frame it gets, also if it does not draw that frame.
//              Each one is an opcode, the number of its arguments, and the arguments.
//   drawing    Instructions that draw the frame. The host can replay them as often as it likes until the next frame.
//              Each one is a word `opcode | argumentCount << 8` and the arguments.
//
// Ids are positive, one range for each kind of resource, and are not used again.
//
// The units are those of the chart: points on Apple platforms, dp on Android. y goes down. The host scales by `dpr`
// before it draws. The values are those of `SceneCanvas`; read there what the operations mean.

import Foundation

public enum DrawListFormat {
    /// "ECDL"
    public static let magic: UInt32 = 0x4C44_4345
    public static let version: UInt32 = 1
    public static let headerWords = 8
}

/// Instructions of the resource section.
public enum DrawListResource: UInt32 {
    /// id, then the segments: a `DrawListVerb` followed by its points, as floats.
    case definePath = 1
    case deletePath = 2
    /// id, string
    case defineText = 3
    case deleteText = 4
    /// id, size (float), flags (1 bold, 2 italic), family (0 sans-serif, 1 serif, 2 monospace, 3 named),
    /// the name of the family as a string (empty unless named)
    case defineFont = 5
    case deleteFont = 6
    /// id, then x, y, width, height of each rect, as floats
    case defineRects = 7
    /// id, size (float), then the center x, y of each square, as floats. The same kind of resource as rects.
    case defineSquares = 8
    case deleteRects = 9
    /// id, string: what the app has set as the image, a URL, a path or a data URI. The host loads it when it likes.
    case defineImageURL = 10
    /// id, width, height (integers), then one color per pixel, row by row from the top
    case defineImagePixels = 11
    /// id, width, height, dpr (floats), then drawing instructions. The host draws them on a transparent bitmap of
    /// width * dpr × height * dpr pixels.
    case defineImageScene = 12
    case deleteImage = 13
    /// id, flags (1: clear the surface first), fade (float), then drawing instructions. A surface is a transparent
    /// bitmap of the size of the frame whose pixels stay from frame to frame. It is created with the first update.
    /// Before drawing, its pixels are multiplied by `fade`.
    case updateSurface = 14
    case deleteSurface = 15
}

/// Segments of a path. The first one of a path is always `move`.
public enum DrawListVerb: UInt32 {
    /// x, y
    case move = 0
    /// x, y
    case line = 1
    /// control x, y, end x, y
    case quad = 2
    /// control 1 x, y, control 2 x, y, end x, y
    case cubic = 3
    case close = 4
}

/// Instructions of the drawing section.
///
/// `save` and `restore` cover transform, clip, opacity, shadow and blend mode. The paint and the stroke style are not
/// part of that state: they stay as they are until they are set again. At the beginning of a drawing section, of a
/// scene, of a surface update and of a layer they are undefined, and after a layer as well.
public enum DrawListOp: UInt32 {
    case save = 32
    case restore = 33
    /// matrix, to concatenate
    case transform = 34
    /// alpha (float)
    case opacity = 35
    /// blur, offset x, offset y (floats), color. In units of the frame, whatever the transform is.
    /// The color is 0 for no shadow.
    case shadow = 36
    /// raw value of `BlendMode`
    case blend = 37
    /// path id, then a matrix or nothing
    case clipPath = 38
    /// Nothing that follows is visible.
    case clipAll = 39

    /// color
    case paintColor = 40
    /// x, y, x2, y2, then offset and color of each stop
    case paintLinearGradient = 41
    /// x, y, radius, then offset and color of each stop
    case paintRadialGradient = 42
    /// image id, repeat (1: in x, 2: in y, 3: both), alpha, x, y, rotation, scale x, scale y (floats).
    /// The image, one unit per pixel, is scaled, then rotated, then moved.
    case paintPattern = 43
    /// width, cap (`LineCap`) | join (`LineJoin`) << 8, miter limit, dash offset, then the dash lengths
    case strokeStyle = 44

    /// path id, with the nonzero winding rule. Then nothing, or a number: the path is made of many shapes, like the
    /// symbols of a large series, and each one has so many subpaths. The host can draw such a path in parts if that is
    /// faster, but a translucent paint must not add up where the parts overlap.
    case fillPath = 45
    /// like `fillPath`
    case strokePath = 46
    /// rects id, then 1 to paint them like one path: where they overlap, a translucent paint does not add up.
    /// 0 to paint one after the other.
    case fillRects = 47
    /// text id, font id, x, y (floats), align (`TextAlign`) | baseline (`TextBaseline`) << 8, 1 to stroke
    case drawText = 48
    /// image id, source x, y, width, height in pixels of the image (width 0: all of it), x, y, width, height
    case drawImage = 49

    /// What follows is drawn on an empty surface of the size of the frame, up to `endLayer`, which draws the result.
    /// The transform and the clip stay as they are, and there is no opacity, shadow or blend mode.
    case beginLayer = 50
    case endLayer = 51
    /// surface id. It covers the whole frame.
    case drawSurface = 52
}
