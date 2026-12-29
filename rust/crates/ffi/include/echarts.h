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
     * host has to load the image first, it returns false and calls ech_image_loaded once it has it. */
    bool (*image_size)(void *ctx, const char *src, double *size);
    /* A message for the developer, like a wrong option or a caught panic. */
    void (*log_message)(void *ctx, const char *message);
    /* Opens a link that the user has clicked, in a target like "_blank". */
    void (*open_link)(void *ctx, const char *link, const char *target);
    /* Calls ech_timer_fired(id) once, after the delay in milliseconds, on this thread. */
    void (*schedule_timer)(void *ctx, double id, double delay);
    /* Takes back a schedule_timer that has not fired. */
    void (*cancel_timer)(void *ctx, double id);
    /* Calls the option callback the host keeps under `id`, with the arguments as a JSON array. Put the
     * JSON result into `result` with ech_return_string, or leave it alone for `undefined`. */
    void (*call)(void *ctx, double id, const char *arguments_json, void *result);
} ech_platform;

/* Installs the platform functions for this thread, copying the struct. NULL restores all defaults. */
void ech_set_platform(const ech_platform *platform);

/* Returns a UTF-8 string from inside `call`: `result` is the slot that `call` was handed. */
void ech_return_string(void *result, const char *utf8);

/* The delay of a schedule_timer has passed. A cancelled or unknown id does nothing. */
void ech_timer_fired(double id);

/* The size of an image that image_size could not give is known now: the charts that show it lay it out
 * and paint it again. Returns whether any chart of this thread was waiting for it. */
bool ech_image_loaded(const char *src);

/* Frees a string returned by this interface, such as by ech_chart_get_option. */
void ech_string_free(char *string);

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
    /* An event that ech_chart_on subscribed. `params_json` is JSON. */
    void (*event)(void *ctx, double id, const char *name, const char *params_json);
} ech_chart_host;

/* Creates a chart that draws width × height points at `scale` pixels per point. `theme` and `locale`
 * are a registered name, a JSON object, or NULL. The host struct is copied. */
ech_chart *ech_chart_create(const ech_chart_host *host, double width, double height, double scale,
                            const char *theme, const char *locale);

/* Destroys the chart. The pointer is gone afterwards. */
void ech_chart_destroy(ech_chart *chart);

enum {
    ECH_NOT_MERGE = 1,
    ECH_LAZY_UPDATE = 2,
    ECH_SILENT = 4,
};

/* Sets the option from JSON. `replace_merge` names main types separated by commas, like "series,xAxis",
 * or is NULL. A function inside the option is sent as {"$callback": id}; the core calls it back through
 * `call` of the platform. A typed array is sent as {"$typed": [1, 2, ...]}, where null is NaN. */
void ech_chart_set_option(ech_chart *chart, const char *option_json, uint32_t flags,
                          const char *replace_merge);

/* appendData: more data for a series, while the chart shows or still paints the data before. Only the new
 * data is painted, which ECharts supports for the series with progressive rendering; the extents of the axes
 * stay as they are until the next update. `data_json` is a list of items, or an object of columns for a
 * dataset of columns. */
void ech_chart_append_data(ech_chart *chart, uint32_t series_index, const char *data_json);

/* appendData with a typed array, without JSON: the values of the first item, then the ones of the second and
 * so on, or the flat coordinates of a `lines` series. The data of the series has to be a typed array as well,
 * {"$typed": []} in the option for an empty one, with the `dimensions` of the items next to it. The numbers
 * are copied. */
void ech_chart_append_numbers(ech_chart *chart, uint32_t series_index, const double *numbers, size_t count);

/* The present option as JSON; free it with ech_string_free. A function inside the option, such as a
 * revived $callback, is written as null. */
char *ech_chart_get_option(ech_chart *chart);

/* The description of the chart that the component `aria` of the option has made for accessibility, or
 * NULL without one; free it with ech_string_free. */
char *ech_chart_get_aria_label(ech_chart *chart);

/* Resizes to width × height points at `scale` pixels per point. */
void ech_chart_resize(ech_chart *chart, double width, double height, double scale);

/* One frame of the display: advances the animations and paints what changed. Call it while wants_frames
 * is on, and any time to paint pending changes, such as before a snapshot. */
void ech_chart_frame(ech_chart *chart);

/* While hidden, the clock of the host rests and animations run out invisibly, like in a background
 * browser tab. The last state is painted when the chart becomes visible again. */
void ech_chart_set_visible(ech_chart *chart, bool visible);

/* Dispatches an action like {"type": "highlight", "seriesIndex": 0}. */
void ech_chart_dispatch_action(ech_chart *chart, const char *payload_json, bool silent, bool flush);

/* Subscribes the event `name`, such as "click". `query_json` narrows it as upstream does — a string
 * like "\"series.line\"" or an object like {"seriesIndex": 1} — or is NULL. The host hears it through
 * `event` of ech_chart_host, with the `id` it chose here. */
void ech_chart_on(ech_chart *chart, const char *name, const char *query_json, double id);

/* Unsubscribes. `name` NULL means every event; `id` below zero means every handler of the name. */
void ech_chart_off(ech_chart *chart, const char *name, double id);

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
 * change and is ignored. */
void ech_chart_pinch(ech_chart *chart, double x, double y, double scale);

/* Whether the host recognizes pinches itself and calls ech_chart_pinch (the default). Turn it off to
 * let the core recognize pinches from the touches instead. */
void ech_chart_set_host_recognizes_pinches(ech_chart *chart, bool host_does);

/* Touches changed. phase: 0 began, 1 moved, 2 ended, 3 cancelled. `touches` holds the changed touches
 * as id, x, y triples — count of them; the id of a finger stays the same from began to ended.
 * click_count 2 makes a quick tap a double click. `which` is the button of an indirect pointer, else 1.
 * Returns whether the chart used the touch — it began on an element or a listener prevented the
 * default — so an enclosing scroll view can take the rest. */
bool ech_chart_touch(ech_chart *chart, uint32_t phase, const double *touches, size_t count,
                     uint32_t click_count, uint32_t which, uint32_t modifiers);

/* ------------------------------------------------------------------ Coordinates */

/* convertToPixel: from the coordinates of the finder, like {"seriesIndex": 0}, to points. `value_json`
 * is the value as JSON; the result is JSON. Free it with ech_string_free. */
char *ech_chart_convert_to_pixel(ech_chart *chart, const char *finder_json, const char *value_json);

/* convertFromPixel: from points back into the coordinates of the finder. Free with ech_string_free. */
char *ech_chart_convert_from_pixel(ech_chart *chart, const char *finder_json, const char *value_json);

/* Whether the point lies inside what the finder names, like {"gridIndex": 0}. */
bool ech_chart_contain_pixel(ech_chart *chart, const char *finder_json, double x, double y);

/* ------------------------------------------------------------------ Loading, theme, group */

/* Shows the loading animation. cfg_json like {"text": "loading"}, or NULL for the default. */
void ech_chart_show_loading(ech_chart *chart, const char *cfg_json);

/* Hides the loading animation. */
void ech_chart_hide_loading(ech_chart *chart);

/* Changes the theme: a registered name or a JSON object. */
void ech_chart_set_theme(ech_chart *chart, const char *theme);

/* Puts the chart into a group for ech_connect. NULL leaves the group. */
void ech_chart_set_group(ech_chart *chart, const char *group);

/* The charts whose group is `group` follow the actions of each other, on this thread. */
void ech_connect(const char *group);

/* Ends ech_connect for the group. */
void ech_disconnect(const char *group);

/* Registers a theme for this thread, to be named at ech_chart_create or ech_chart_set_theme. */
void ech_register_theme(const char *name, const char *theme_json);

/* Registers the texts of a language for this thread, to be named at ech_chart_create, where the name is not
 * case-sensitive. EN and ZH are always there. The object is the one of a file in `src/i18n` of ECharts, like
 * {"time": {"month": [...], ...}, "legend": ..., "toolbox": ..., "series": ..., "aria": ...}; what it leaves
 * out is English. */
void ech_register_locale(const char *name, const char *locale_json);

/* Registers a transform for the datasets of this thread, whose name has a namespace like
 * "ecStat:regression". The core calls it through `call` of the platform with the `id`. The arguments are
 * [{"upstreamList": [source, ...], "config": ...}], and the result is {"data": rows, "dimensions": [...]}
 * or a list of them. A source is {"sourceFormat": "arrayRows" or "objectRows", "startIndex": n,
 * "data": rows, "dimensions": [{"index", "name", "displayName"}, ...]}, where the first `startIndex` rows
 * are the header. */
void ech_register_transform(const char *type, double id);

/* Registers a map for this thread, to be named as `map` of a `geo` or of a map series. `map_json` is a
 * GeoJSON, {"geoJSON": …, "specialAreas": …}, or {"svg": "<svg …"} for a map whose regions are the elements
 * of an SVG with a `name`. A map with the same name is replaced for the charts that get an option after it. */
void ech_register_map(const char *name, const char *map_json);

#ifdef __cplusplus
}
#endif

#endif /* ECHARTS_H */
