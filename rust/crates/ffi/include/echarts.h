/* The C interface of the chart core. Mirrors rust/crates/ffi/src — keep in sync.
 *
 * Everything is per thread: install the platform with ech_set_platform, then create charts; a chart and
 * every call on it stay on the thread that created it. Strings are NUL-terminated UTF-8 unless noted.
 * A panic of the core never crosses this border: it is logged through the platform and the call returns
 * a default. The chart that panicked may be broken; destroy it.
 */

#ifndef ECHARTS_H
#define ECHARTS_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ------------------------------------------------------------------ Values */

/* A value of JavaScript that crosses the border: an option, the arguments of a callback, a result. NULL bytes are
 * `undefined`, or nothing. The bytes have to live until the call returns; those of a result of this interface live
 * until the next call of the interface on the thread.
 *
 * The host can write JSON text. There a function is {"$callback": id}, and a typed array {"$typed": [1, 2, ...]}, where
 * null is NaN.
 *
 * The core writes a binary form, and the host can too: numbers do not become text, and there are NaN, Infinity,
 * undefined and functions. It begins with a byte that JSON never begins with. All numbers are little endian and not
 * aligned; `count` is a uint32_t, and a string is its count of bytes and the UTF-8.
 *
 *   0x80                      undefined
 *   0x81                      null
 *   0x82                      false
 *   0x83                      true
 *   0x84 double               a number
 *   0x85 string               a string
 *   0x86 count value...       an array
 *   0x87 count (string value)...   an object
 *   0x88 count double...      an array that has only numbers
 *   0x89 count double...      a typed array
 *   0x8A double               a function of the core: call it with ech_function_call
 *   0x8B double               a function of the host, by the id that the host gave it
 *
 * The core also writes these. A turn is one call of the host into the core, with all that happens inside of it.
 *
 *   0x8C turn number count (string value)...   an object that the host remembers under this number (uint32_t both),
 *                                              until it sees another turn
 *   0x8D turn number          the object of 0x8C again
 *   0x8E turn number          an object that belongs to the host, for `params.context` of a `renderItem`: empty when
 *                             the host sees the number for the first time in the turn, and the same one afterwards
 */
typedef struct ech_value {
    const uint8_t *bytes;
    size_t length;
} ech_value;

/* ------------------------------------------------------------------ The platform of a thread */

/* What the core needs from the system. Every function gets `ctx` back as its first argument and is
 * called on this thread. A NULL function keeps the built-in default of the core. */
typedef struct ech_platform {
    void *ctx;
    /* Milliseconds of a monotonic clock. Only differences matter. */
    double (*get_time)(void *ctx);
    /* The width of a text, given as UTF-16 units, in a CSS font like "12px sans-serif". */
    double (*measure_text)(void *ctx, const uint16_t *text, intptr_t length, const char *font);
    /* Writes the width and the height of the image into size[0], size[1] and returns true. When the
     * host has to load the image first, it returns false and calls ech_image_loaded once it has it. The
     * image is in a draw list only after that, and the host is asked again about once in a second as long
     * as something is painted that needs it. NULL: no image from a URL is painted. */
    bool (*image_size)(void *ctx, const char *src, double *size);
    /* A message for the developer, like a wrong option or a caught panic. */
    void (*log_message)(void *ctx, const char *message);
    /* Opens a link that the user has clicked, in a target like "_blank". */
    void (*open_link)(void *ctx, const char *link, const char *target);
    /* Calls ech_timer_fired(id) once, after the delay in milliseconds, on this thread. */
    void (*schedule_timer)(void *ctx, double id, double delay);
    /* Takes back a schedule_timer that has not fired. */
    void (*cancel_timer)(void *ctx, double id);
    /* Calls the function that the host keeps under `id`, which came with an option or with the result of another
     * function. `arguments` is an array. Put the result into `result` with ech_return_value, or leave it alone for
     * `undefined`. The function can call back into this interface, and it can destroy its chart. */
    void (*call)(void *ctx, double id, ech_value arguments, void *result);
    /* The core has no use for the function `id` any more: the option was replaced, or the chart destroyed. The host can
     * forget it. */
    void (*release)(void *ctx, double id);
} ech_platform;

/* Installs the platform functions for this thread, copying the struct. NULL restores all defaults. The core keeps the
 * widths of the texts that it has measured until this is called: call it again when the host has another font now. */
void ech_set_platform(const ech_platform *platform);

/* Returns a value from inside `call`: `result` is the slot that `call` was handed. */
void ech_return_value(void *result, ech_value value);

/* Calls a function of the core that the host found in a value. `arguments` is an array.
 *
 * It works until the outermost call of the host into the core, like ech_chart_set_option or ech_chart_frame, returns.
 * After that it logs a message and returns nothing. A function that was itself an argument, not a member of one, like
 * the callback of an asynchronous `formatter` of a tooltip, works until the same function of the host is called again,
 * the option is replaced, or the chart is destroyed. */
ech_value ech_function_call(double number, ech_value arguments);

/* The delay of a schedule_timer has passed. A cancelled or unknown id does nothing. */
void ech_timer_fired(double id);

/* The host has an image now that image_size did not have: what shows it is painted again, and a chart
 * whose layout depends on its size is laid out again. Call it on this thread, and not from inside of a
 * function of ech_platform. Returns whether any chart of this thread was waiting for the image. */
bool ech_image_loaded(const char *src);

/* ------------------------------------------------------------------ One chart */

/* A chart. Owned by the host; destroy it with ech_chart_destroy. */
typedef struct ech_chart ech_chart;

/* How one chart reaches its view. Every function gets `ctx` back as its first argument and is called on
 * the thread of the chart. NULL functions are skipped. */
typedef struct ech_chart_host {
    void *ctx;
    /* A finished frame of the draw list. The words are valid only during the call; hand them to the
     * reader or copy them, without another copy in between. */
    void (*present)(void *ctx, const uint32_t *words, size_t count);
    /* The chart starts (true) or stops (false) animating. While it is on, call ech_chart_frame once per
     * display frame: CADisplayLink, Choreographer. */
    void (*wants_frames)(void *ctx, bool wanted);
    /* Shows a CSS cursor name like "pointer" or "default". Only mouse platforms need it. */
    void (*set_cursor)(void *ctx, const char *cursor);
    /* An event that ech_chart_on or ech_chart_zr_on subscribed. */
    void (*event)(void *ctx, double id, const char *name, ech_value params);
    /* Writes the place of the left upper corner of the chart in its window into at[0], at[1], in points. An
     * image of connected charts has them at these places. */
    void (*place)(void *ctx, double *at);
    /* The user wants a file from `saveAsImage` of the toolbox, with a name like "echarts.png" and the type "png" or
     * "jpeg". The words are like those of ech_chart_get_image. They are valid only during the call. */
    void (*save_as_image)(void *ctx, const char *name, const char *type, const uint32_t *words, size_t count);
    /* Shows the data of the chart as a text over the chart, until hide_data_view is called with the `id`: the
     * `dataView` of the toolbox. `view` is an object with `title`, `text` or `html`, `readOnly`, `closeText`,
     * `refreshText`, `backgroundColor`, `textColor`, `textareaColor`, `textareaBorderColor`, `buttonColor` and
     * `buttonTextColor`. The user can edit the text and has a refresh button, unless it is `readOnly`. The host calls
     * ech_data_view_refresh or ech_data_view_close for the buttons. */
    void (*show_data_view)(void *ctx, double id, ech_value view);
    void (*hide_data_view)(void *ctx, double id);
} ech_chart_host;

/* Creates a chart that draws width × height points at `scale` pixels per point. `theme` and `locale`
 * are a registered name, an object, or nothing. The host struct is copied.
 *
 * If the size is not known yet, it is 0 × 0. The chart takes everything then, but it lays its option out only
 * when ech_chart_resize gives it a size, with the animation of the beginning. */
ech_chart *ech_chart_create(const ech_chart_host *host, double width, double height, double scale,
                            ech_value theme, ech_value locale);

/* Destroys the chart. The pointer is gone afterwards, and the host is not called for it any more. A callback of
 * the chart can do this too. */
void ech_chart_destroy(ech_chart *chart);

/* How large the pointer is, in points. Where it hits nothing exactly, it takes the nearest element in a
 * square of this size, so that a finger can hit a small symbol. 0 is a point. The default is that of
 * ECharts: 44 on iOS and Android and 0 elsewhere. (`useCoarsePointer` and `pointerSize` of ECharts) */
void ech_chart_set_pointer_size(ech_chart *chart, double size);

enum {
    ECH_NOT_MERGE = 1,
    ECH_LAZY_UPDATE = 2,
    ECH_SILENT = 4,
};

/* Sets the option. `replace_merge` names main types separated by commas, like "series,xAxis", or is NULL. */
void ech_chart_set_option(ech_chart *chart, ech_value option, uint32_t flags, const char *replace_merge);

/* appendData: more data for a series, while the chart shows or still paints the data before. Only the new
 * data is painted, which ECharts supports for the series with progressive rendering; the extents of the axes
 * stay as they are until the next update. `data` is a list of items, or an object of columns for a dataset of
 * columns. */
void ech_chart_append_data(ech_chart *chart, uint32_t series_index, ech_value data);

/* appendData with a typed array: the values of the first item, then the ones of the second and so on, or the
 * flat coordinates of a `lines` series. The data of the series has to be a typed array as well, which can be
 * empty, with the `dimensions` of the items next to it. The numbers are copied. */
void ech_chart_append_numbers(ech_chart *chart, uint32_t series_index, const double *numbers, size_t count);

/* The present option, which can be set again: a function in it is the one that the host has given. */
ech_value ech_chart_get_option(ech_chart *chart);

/* The description of the chart that the component `aria` of the option has made for accessibility, a string, or
 * nothing without one. */
ech_value ech_chart_get_aria_label(ech_chart *chart);

/* Removes all components and series. */
void ech_chart_clear(ech_chart *chart);

/* The size of the chart in points, and the pixels per point. */
double ech_chart_get_width(ech_chart *chart);
double ech_chart_get_height(ech_chart *chart);
double ech_chart_get_device_pixel_ratio(ech_chart *chart);

/* Resizes to width × height points at `scale` pixels per point. `opts` is nothing, or an object with `animation`, like
 * {"duration": 300} instead of no animation, and `silent`. */
void ech_chart_resize(ech_chart *chart, double width, double height, double scale, ech_value opts);

/* What an image of the chart shows, as a frame of the draw list, for getDataURL. With `connected` it is an image of
 * all charts of the group at their places, for getConnectedDataURL. `opts` is an object with `pixelRatio`,
 * `backgroundColor`, `connectedBackgroundColor` and `excludeComponents`, or nothing.
 *
 * The frame has all resources that it needs, so read it with a new reader. Its size is that of the image in points,
 * at `pixelRatio` pixels per point. It is valid until the next call of this function on the thread. NULL if there is
 * no image. */
const uint32_t *ech_chart_get_image(ech_chart *chart, ech_value opts, bool connected, size_t *count);

/* The user has pressed the refresh button of a data view: the chart takes the text, or the HTML, that the view shows
 * now. The core calls hide_data_view. */
void ech_data_view_refresh(double id, const char *content);

/* The user has closed a data view. The core calls hide_data_view. */
void ech_data_view_close(double id);

/* One frame of the display: advances the animations and paints what changed. Call it while wants_frames
 * is on, and any time to paint pending changes, such as before a snapshot. */
void ech_chart_frame(ech_chart *chart);

/* While hidden, the clock of the host rests and animations run out invisibly, like in a background
 * browser tab. The last state is painted when the chart becomes visible again. */
void ech_chart_set_visible(ech_chart *chart, bool visible);

/* Dispatches an action like {"type": "highlight", "seriesIndex": 0}. */
void ech_chart_dispatch_action(ech_chart *chart, ech_value payload, bool silent, bool flush);

/* Subscribes the event `name`, such as "click". `query` narrows it as upstream does — a string like
 * "series.line" or an object like {"seriesIndex": 1} — or is nothing. The host hears it through `event` of
 * ech_chart_host, with the `id` it chose here. The params of a mouse event have an `event` like those of
 * ech_chart_zr_on. */
void ech_chart_on(ech_chart *chart, const char *name, ech_value query, double id);

/* Unsubscribes. `name` NULL means every event; `id` below zero means every handler of the name. */
void ech_chart_off(ech_chart *chart, const char *name, double id);

/* getZr().on(name): the events of the whole canvas, also where there is no element: "click", "dblclick",
 * "mousedown", "mousemove", "mouseup", "mousewheel", "globalout", "contextmenu", "pinch", "rendered" and so on.
 * They come through `event` of ech_chart_host as well. An event has `offsetX`, `offsetY`, `which`, `wheelDelta`, the
 * function `stop`, `target` and `topTarget` if there is an element at the point, and `event` with `shiftKey`,
 * `ctrlKey` and `altKey`. */
void ech_chart_zr_on(ech_chart *chart, const char *name, double id);

/* Unsubscribes from the canvas, as ech_chart_off does. */
void ech_chart_zr_off(ech_chart *chart, const char *name, double id);

/* ------------------------------------------------------------------ Input
 * Coordinates are in the points of the chart, y down. which: 0 none, 1 left, 2 middle, 3 right.
 * modifiers: 1 shift, 2 ctrl, 4 alt. */

/* The pointer moved, with `which` held (0 for none). */
void ech_chart_mouse_move(ech_chart *chart, double x, double y, uint32_t which, uint32_t modifiers);

/* A button went down. Returns whether a listener prevented the default action of the context menu, so
 * the host does not open its own. */
bool ech_chart_mouse_down(ech_chart *chart, double x, double y, uint32_t which, uint32_t modifiers);

/* A button came up. click_count 2 makes the release a double click. */
void ech_chart_mouse_up(ech_chart *chart, double x, double y, uint32_t which, uint32_t modifiers,
                        uint32_t click_count);

/* The pointer left the view. button_held: a mouse button is physically down, so the leave waits. */
void ech_chart_mouse_exit(ech_chart *chart, double x, double y, bool button_held);

/* A scroll. dx / dy: the distance the content moves right / down, in points when `precise` (trackpad),
 * else in lines (mouse wheel). Returns whether the chart used the scroll; when it did not, let the
 * enclosing view scroll. */
bool ech_chart_wheel(ech_chart *chart, double x, double y, double dx, double dy, bool precise,
                     uint32_t modifiers);

/* A pinch step that the platform recognized. `scale` is the change since the previous call; 1 is no
 * change and is ignored. Returns whether the chart used it, like ech_chart_touch. */
bool ech_chart_pinch(ech_chart *chart, double x, double y, double scale);

/* Whether the host recognizes pinches itself and calls ech_chart_pinch (the default). Turn it off to
 * let the core recognize pinches from the touches instead. */
void ech_chart_set_host_recognizes_pinches(ech_chart *chart, bool host_does);

/* Touches changed. phase: 0 began, 1 moved, 2 ended, 3 cancelled. `touches` holds the changed touches
 * as id, x, y triples — count of them; the id of a finger stays the same from began to ended.
 * click_count 2 makes a quick tap a double click. `which` is the button of an indirect pointer, else 1.
 * Returns whether the chart uses the gesture: it drags something, like a map, the window of a dataZoom or a brush.
 * It stays true until the last finger is up. An enclosing scroll view must leave the gesture alone then; while it is
 * false, the scroll view may take it (send 3 for the touches then). Send all touches in either case: a tooltip follows
 * the finger without using the gesture. */
bool ech_chart_touch(ech_chart *chart, uint32_t phase, const double *touches, size_t count,
                     uint32_t click_count, uint32_t which, uint32_t modifiers);

/* ------------------------------------------------------------------ Coordinates */

/* convertToPixel: from the coordinates of the finder, like {"seriesIndex": 0}, to points. `opt` is what the
 * coordinate system takes, or nothing. */
ech_value ech_chart_convert_to_pixel(ech_chart *chart, ech_value finder, ech_value value, ech_value opt);

/* convertToLayout: from the coordinates of the finder to where a component or a series is laid out, like
 * {"rect": …, "contentRect": …} of a cell of a calendar or a matrix. */
ech_value ech_chart_convert_to_layout(ech_chart *chart, ech_value finder, ech_value value, ech_value opt);

/* convertFromPixel: from points back into the coordinates of the finder. */
ech_value ech_chart_convert_from_pixel(ech_chart *chart, ech_value finder, ech_value value, ech_value opt);

/* getVisual: the "color", "symbol", "symbolSize" and so on of a series, or of an item if the finder has a
 * `dataIndex`. */
ech_value ech_chart_get_visual(ech_chart *chart, ech_value finder, const char *visual_type);

/* The action that has the same effect as an event of ech_chart_on, for example to do it in another chart. */
ech_value ech_chart_make_action_from_event(ech_chart *chart, ech_value event);

/* Whether the point lies inside what the finder names, like {"gridIndex": 0}. */
bool ech_chart_contain_pixel(ech_chart *chart, ech_value finder, double x, double y);

/* ------------------------------------------------------------------ Loading, theme, group */

/* Shows the loading effect `name`, or "default" if it is NULL. `cfg` like {"text": "loading"}, or nothing. */
void ech_chart_show_loading(ech_chart *chart, const char *name, ech_value cfg);

/* Hides the loading animation. */
void ech_chart_hide_loading(ech_chart *chart);

/* Changes the theme: a registered name or an object. `opts` is nothing, or an object with `silent`. */
void ech_chart_set_theme(ech_chart *chart, ech_value theme, ech_value opts);

/* Puts the chart into a group for ech_connect. NULL leaves the group. */
void ech_chart_set_group(ech_chart *chart, const char *group);

/* The charts whose group is `group` follow the actions of each other, on this thread. */
void ech_connect(const char *group);

/* Ends ech_connect for the group. */
void ech_disconnect(const char *group);

/* Registers a theme for this thread, to be named at ech_chart_create or ech_chart_set_theme. */
void ech_register_theme(const char *name, ech_value theme);

/* Registers the texts of a language for this thread, to be named at ech_chart_create, where the name is not
 * case-sensitive. EN and ZH are always there. The object is the one of a file in `src/i18n` of ECharts, like
 * {"time": {"month": [...], ...}, "legend": ..., "toolbox": ..., "series": ..., "aria": ...}; what it leaves
 * out is English. */
void ech_register_locale(const char *name, ech_value locale);

/* Registers a transform for the datasets of this thread, whose name has a namespace like "ecStat:regression".
 * The core calls it through `call` of the platform with the `id`. The argument is {"upstream": source,
 * "upstreamList": [source, ...], "config": ...}, and the result is {"data": rows, "dimensions": [...]} or a list of
 * them. A source has `sourceFormat`, "arrayRows" or "objectRows", and the functions `cloneRawData()`, `count()`,
 * `getRawDataItem(index)`, `retrieveValue(index, dimensionIndex)`, `getDimensionInfo(dimension)`,
 * `cloneAllDimensionInfo()` and so on. */
void ech_register_transform(const char *type, double id);

/* Registers a map for this thread, to be named as `map` of a `geo` or of a map series. `map` is a GeoJSON,
 * {"geoJSON": …, "specialAreas": …}, or {"svg": "<svg …"} for a map whose regions are the elements of an SVG
 * with a `name`. A map with the same name is replaced for the charts that get an option after it. */
void ech_register_map(const char *name, ech_value map);

/* Registers a `renderItem` under a name for this thread, to be used as {"type": "custom", "renderItem": name}.
 * The core calls it through `call` of the platform with the `id` and [params, api]. */
void ech_register_custom_series(const char *type, double id);

/* Registers a shape for this thread, to be used as {"type": name, "shape": {...}} in a custom series and in
 * `graphic`. `shape` has the members with their defaults. The core calls the function `id` with [shape], the
 * members of one element, and it returns the path as a list of numbers: each command of a canvas and its
 * arguments, one after the other. It must depend on nothing else than the shape.
 *
 *   1 moveTo x y                      5 arc cx cy r startAngle endAngle anticlockwise (0 or 1)
 *   2 lineTo x y                      6 closePath
 *   3 bezierCurveTo x1 y1 x2 y2 x y   7 rect x y width height
 *   4 quadraticCurveTo x1 y1 x y
 */
void ech_register_shape(const char *name, ech_value shape, double id);

/* ------------------------------------------------------------------ The global functions */

/* Calls a global function of ECharts by its name without `echarts.`, with an array of its arguments. A callback
 * needs them to write numbers and dates like ECharts does. The result is valid until the next call of this
 * interface on the thread. A date is milliseconds since 1970.
 *
 *   format.  addCommas toCamelCase normalizeCssArray encodeHTML formatTpl getTooltipMarker formatTime
 *            capitalFirst truncateText getTextRect
 *   time.    parse format roundTime
 *   number.  linearMap round asc getPrecision getPrecisionSafe getPixelPrecision getPercentWithPrecision
 *            parsePercent remRadian isRadianAroundZero parseDate quantity quantityExponent nice quantile
 *            isNumeric numericToNumber
 *   graphic. clipPointsByRect clipRectByRect
 *   color.   parse lift toHex fastLerp lerp modifyHSL modifyAlpha stringify lum random liftColor
 *   getMap   version (which is not a function in ECharts)
 */
ech_value ech_call(const char *name, ech_value arguments);

#ifdef __cplusplus
}
#endif

#endif /* ECHARTS_H */
