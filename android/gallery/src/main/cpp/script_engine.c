// script_engine.c — QuickJS behind the Kotlin class ScriptEngine. Hand-written, not a translation.
//
// One engine is one runtime with one context, used by one thread at a time. A value crosses the border as bytes, because an
// option may hold tens of thousands of numbers and a JNI call for each would take long. The form is that of ScriptValues.kt,
// in the byte order of the device (every Android device is little-endian):
//
//   tag       followed by
//   0..3      undefined, null, false, true
//   4 5       a number (double), a string (int count of bytes, UTF-8)
//   6 7       an array (int count, values), an object (int count, then a text like that of a string and a value for each)
//   8 9       an array that has only numbers, a typed array: int count, doubles
//   10        a date: double, milliseconds
//   11        a function of the script: int, its number in `kept`
//   12        a function of the app: int, its number in Kotlin
//   13        a <canvas> of the prelude: width and height as doubles, and the value of its `ops`
//   14        an object that comes again: int, its number; then like an object (only to the script)
//   15        the object with this number (only to the script)
//   16        an error: byte whether the time was over, the message, the stack (each like the text of a string)

#include <jni.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "quickjs.h"

enum {
    TAG_UNDEFINED, TAG_NULL, TAG_FALSE, TAG_TRUE, TAG_NUMBER, TAG_STRING, TAG_ARRAY, TAG_OBJECT, TAG_NUMBERS,
    TAG_TYPED_ARRAY, TAG_DATE, TAG_FUNCTION_OF_SCRIPT, TAG_FUNCTION_OF_APP, TAG_CANVAS, TAG_OBJECT_TO_KEEP,
    TAG_OBJECT_AGAIN, TAG_ERROR
};

#define STACK_SIZE (2 << 20)
#define MAX_DEPTH 200

// Values that Kotlin names by their number
typedef struct {
    JSValue *values;
    int count, capacity;
    int free;  // the first free place, or -1; a free place holds the next one
} Table;

typedef struct {
    JavaVM *vm;
    jobject host;  // ScriptEngine
    jmethodID call, release;
    JSRuntime *rt;
    JSContext *ctx;
    JSClassID function_class;
    Table functions;
    Table objects;
    JSValue image_prototype, canvas_prototype;
    int depth;
    // A script that runs longer than `limit` seconds without a call of the app is stopped, such as `while (true)`: the page
    // runs the source while it is being typed, on the main thread.
    double limit;
    double start;
    bool is_over;
    int64_t quarter;  // The last answer of timezone_offset
    int offset;
} Engine;

static double now(void) {
    struct timespec time;
    clock_gettime(CLOCK_MONOTONIC, &time);
    return time.tv_sec + time.tv_nsec / 1e9;
}

static JNIEnv *environment(Engine *engine) {
    JNIEnv *env = NULL;
    (*engine->vm)->GetEnv(engine->vm, (void **)&env, JNI_VERSION_1_6);
    return env;
}

static int on_interrupt(JSContext *ctx, void *opaque) {
    Engine *engine = opaque;
    if (now() - engine->start > engine->limit) engine->is_over = true;
    return engine->is_over;
}

// In minutes, from the local time to UTC. A script asks seven times to format one date, and the lookup of the system took an
// eighth of the time of official-bar-large. So the last answer is kept for its quarter of an hour: a time zone only changes its
// offset between two of them.
static int timezone_offset(void *opaque, int64_t milliseconds) {
    Engine *engine = opaque;
    int64_t quarter = milliseconds / 900000 - (milliseconds % 900000 < 0);
    if (quarter != engine->quarter) {
        time_t seconds = milliseconds / 1000;
        struct tm local;
        localtime_r(&seconds, &local);
        engine->offset = (int)(-local.tm_gmtoff / 60);
        engine->quarter = quarter;
    }
    return engine->offset;
}

// ---------------------------------------------------------------------------- Tables

static int table_add(Table *table, JSValue value) {
    if (table->free < 0) {
        if (table->count == table->capacity) {
            table->capacity = table->capacity ? table->capacity * 2 : 64;
            table->values = realloc(table->values, table->capacity * sizeof(JSValue));
        }
        table->values[table->count] = value;
        return table->count++;
    }
    int index = table->free;
    table->free = JS_VALUE_GET_INT(table->values[index]);
    table->values[index] = value;
    return index;
}

static JSValueConst table_get(Table *table, int index) {
    return index >= 0 && index < table->count && JS_IsObject(table->values[index]) ? table->values[index] : JS_UNDEFINED;
}

static void table_remove(JSContext *ctx, Table *table, int index) {
    if (!JS_IsObject(table_get(table, index))) return;
    JSValue value = table->values[index];
    table->values[index] = JS_NewInt32(ctx, table->free);
    table->free = index;
    // (Last, because it may lead to other changes of the table.)
    JS_FreeValue(ctx, value);
}

static void table_close(JSContext *ctx, Table *table) {
    for (int i = 0; i < table->count; i++) JS_FreeValue(ctx, table->values[i]);
    free(table->values);
}

// ---------------------------------------------------------------------------- From the script to the app

typedef struct {
    uint8_t *bytes;
    size_t count, capacity;
} Writer;

static uint8_t *writer_reserve(Writer *writer, size_t count) {
    if (writer->count + count > writer->capacity) {
        writer->capacity = writer->capacity * 2 > writer->count + count ? writer->capacity * 2 : writer->count + count + 256;
        writer->bytes = realloc(writer->bytes, writer->capacity);
    }
    uint8_t *at = writer->bytes + writer->count;
    writer->count += count;
    return at;
}

static void write_byte(Writer *writer, uint8_t byte) { *writer_reserve(writer, 1) = byte; }
static void write_int(Writer *writer, int32_t number) { memcpy(writer_reserve(writer, 4), &number, 4); }
static void write_double(Writer *writer, double number) { memcpy(writer_reserve(writer, 8), &number, 8); }

static void write_text(Writer *writer, const char *text, size_t length) {
    write_int(writer, (int32_t)length);
    memcpy(writer_reserve(writer, length), text, length);
}

static void write_string(Engine *engine, Writer *writer, JSValueConst value) {
    size_t length = 0;
    const char *text = JS_ToCStringLen(engine->ctx, &length, value);
    // (An object may refuse to become a string.)
    if (!text) JS_FreeValue(engine->ctx, JS_GetException(engine->ctx));
    write_text(writer, text ? text : "", text ? length : 0);
    JS_FreeCString(engine->ctx, text);
}

// A property, or undefined if its getter fails
static JSValue get(JSContext *ctx, JSValueConst object, const char *name) {
    JSValue value = JS_GetPropertyStr(ctx, object, name);
    if (!JS_IsException(value)) return value;
    JS_FreeValue(ctx, JS_GetException(ctx));
    return JS_UNDEFINED;
}

static double get_number(JSContext *ctx, JSValueConst object, const char *name) {
    JSValue value = get(ctx, object, name);
    double number = 0;
    if (JS_IsNumber(value)) JS_ToFloat64(ctx, &number, value);
    JS_FreeValue(ctx, value);
    return number;
}

static void write_value(Engine *engine, Writer *writer, JSValueConst value, int depth);

static void write_array(Engine *engine, Writer *writer, JSValueConst array, int depth) {
    JSContext *ctx = engine->ctx;
    int64_t length = 0;
    JS_GetLength(ctx, array, &length);
    size_t start = writer->count;
    write_byte(writer, TAG_NUMBERS);
    write_int(writer, (int32_t)length);
    bool has_only_numbers = true;
    for (int64_t i = 0; i < length; i++) {
        JSValue item = JS_GetPropertyUint32(ctx, array, (uint32_t)i);
        if (JS_IsException(item)) {
            JS_FreeValue(ctx, JS_GetException(ctx));
            item = JS_UNDEFINED;
        }
        if (has_only_numbers && !JS_IsNumber(item)) {
            // Each number so far gets a tag of its own.
            has_only_numbers = false;
            writer->bytes[start] = TAG_ARRAY;
            writer_reserve(writer, (size_t)i);
            uint8_t *items = writer->bytes + start + 5;
            for (int64_t at = i - 1; at >= 0; at--) {
                memmove(items + at * 9 + 1, items + at * 8, 8);
                items[at * 9] = TAG_NUMBER;
            }
        }
        if (has_only_numbers) {
            double number = 0;
            JS_ToFloat64(ctx, &number, item);
            write_double(writer, number);
        } else {
            write_value(engine, writer, item, depth + 1);
        }
        JS_FreeValue(ctx, item);
    }
}

static bool write_typed_array(Engine *engine, Writer *writer, JSValueConst array) {
    JSContext *ctx = engine->ctx;
    int type = JS_GetTypedArrayType(array);
    if (type < 0) return false;
    size_t offset = 0, byte_count = 0, item_size = 0, buffer_size = 0;
    JSValue buffer = JS_GetTypedArrayBuffer(ctx, array, &offset, &byte_count, &item_size);
    uint8_t *bytes = JS_IsException(buffer) ? NULL : JS_GetArrayBuffer(ctx, &buffer_size, buffer);
    if (!bytes) JS_FreeValue(ctx, JS_GetException(ctx));
    size_t count = bytes && item_size && offset + byte_count <= buffer_size ? byte_count / item_size : 0;
    write_byte(writer, TAG_TYPED_ARRAY);
    write_int(writer, (int32_t)count);
    uint8_t *to = writer_reserve(writer, count * 8);
#define COPY(Number)                                                 \
    for (size_t i = 0; i < count; i++) {                             \
        Number number;                                               \
        memcpy(&number, bytes + offset + i * sizeof(Number), sizeof(Number)); \
        double converted = (double)number;                           \
        memcpy(to + i * 8, &converted, 8);                           \
    }                                                                \
    break
    if (count) switch (type) {
        case JS_TYPED_ARRAY_FLOAT64: COPY(double);
        case JS_TYPED_ARRAY_FLOAT32: COPY(float);
        case JS_TYPED_ARRAY_INT8: COPY(int8_t);
        case JS_TYPED_ARRAY_INT16: COPY(int16_t);
        case JS_TYPED_ARRAY_INT32: COPY(int32_t);
        case JS_TYPED_ARRAY_UINT16: COPY(uint16_t);
        case JS_TYPED_ARRAY_UINT32: COPY(uint32_t);
        case JS_TYPED_ARRAY_BIG_INT64: COPY(int64_t);
        case JS_TYPED_ARRAY_BIG_UINT64: COPY(uint64_t);
        case JS_TYPED_ARRAY_UINT8:
        case JS_TYPED_ARRAY_UINT8C: COPY(uint8_t);
        default: memset(to, 0, count * 8);
    }
#undef COPY
    JS_FreeValue(ctx, buffer);
    return true;
}

static bool has_prototype(JSContext *ctx, JSValueConst object, JSValueConst prototype) {
    if (!JS_IsObject(prototype)) return false;
    JSValue own = JS_GetPrototype(ctx, object);
    bool is_it = JS_IsObject(own) && JS_VALUE_GET_PTR(own) == JS_VALUE_GET_PTR(prototype);
    JS_FreeValue(ctx, own);
    return is_it;
}

static void write_object(Engine *engine, Writer *writer, JSValueConst object, int depth) {
    JSContext *ctx = engine->ctx;
    if (JS_IsArray(object)) return write_array(engine, writer, object, depth);
    if (JS_GetClassID(object) == engine->function_class) {
        write_byte(writer, TAG_FUNCTION_OF_APP);
        return write_int(writer, (int32_t)(intptr_t)JS_GetOpaque(object, engine->function_class) - 1);
    }
    if (JS_IsFunction(ctx, object)) {
        write_byte(writer, TAG_FUNCTION_OF_SCRIPT);
        return write_int(writer, table_add(&engine->functions, JS_DupValue(ctx, object)));
    }
    if (JS_IsDate(object)) {
        double time = 0;
        if (JS_ToFloat64(ctx, &time, object)) JS_FreeValue(ctx, JS_GetException(ctx));
        write_byte(writer, TAG_DATE);
        return write_double(writer, time);
    }
    if (write_typed_array(engine, writer, object)) return;
    if (has_prototype(ctx, object, engine->image_prototype)) {
        JSValue src = get(ctx, object, "src");
        write_byte(writer, TAG_STRING);
        write_string(engine, writer, src);
        return JS_FreeValue(ctx, src);
    }
    if (has_prototype(ctx, object, engine->canvas_prototype)) {
        write_byte(writer, TAG_CANVAS);
        write_double(writer, get_number(ctx, object, "width"));
        write_double(writer, get_number(ctx, object, "height"));
        JSValue ops = get(ctx, object, "ops");
        write_value(engine, writer, ops, depth + 1);
        return JS_FreeValue(ctx, ops);
    }

    JSPropertyEnum *names = NULL;
    uint32_t count = 0;
    if (JS_GetOwnPropertyNames(ctx, &names, &count, object, JS_GPN_STRING_MASK | JS_GPN_ENUM_ONLY)) {
        JS_FreeValue(ctx, JS_GetException(ctx));
        count = 0;
    }
    write_byte(writer, TAG_OBJECT);
    write_int(writer, (int32_t)count);
    for (uint32_t i = 0; i < count; i++) {
        size_t length = 0;
        const char *name = JS_AtomToCStringLen(ctx, &length, names[i].atom);
        write_text(writer, name ? name : "", name ? length : 0);
        JS_FreeCString(ctx, name);
        JSValue value = JS_GetProperty(ctx, object, names[i].atom);
        if (JS_IsException(value)) {
            JS_FreeValue(ctx, JS_GetException(ctx));
            value = JS_UNDEFINED;
        }
        write_value(engine, writer, value, depth + 1);
        JS_FreeValue(ctx, value);
    }
    if (names) JS_FreePropertyEnum(ctx, names, count);
}

static void write_value(Engine *engine, Writer *writer, JSValueConst value, int depth) {
    double number = 0;
    if (depth > MAX_DEPTH) return write_byte(writer, TAG_UNDEFINED);
    if (JS_IsNumber(value)) {
        JS_ToFloat64(engine->ctx, &number, value);
        write_byte(writer, TAG_NUMBER);
        write_double(writer, number);
    } else if (JS_IsString(value)) {
        write_byte(writer, TAG_STRING);
        write_string(engine, writer, value);
    } else if (JS_IsBool(value)) {
        write_byte(writer, JS_ToBool(engine->ctx, value) ? TAG_TRUE : TAG_FALSE);
    } else if (JS_IsNull(value)) {
        write_byte(writer, TAG_NULL);
    } else if (JS_IsObject(value)) {
        write_object(engine, writer, value, depth);
    } else {
        write_byte(writer, TAG_UNDEFINED);
    }
}

// Takes the exception of the context.
static void write_error(Engine *engine, Writer *writer) {
    JSContext *ctx = engine->ctx;
    JSValue exception = JS_GetException(ctx);
    write_byte(writer, TAG_ERROR);
    write_byte(writer, engine->is_over);
    write_string(engine, writer, exception);
    JSValue stack = JS_IsObject(exception) ? get(ctx, exception, "stack") : JS_UNDEFINED;
    if (JS_IsString(stack)) write_string(engine, writer, stack); else write_text(writer, "", 0);
    JS_FreeValue(ctx, stack);
    JS_FreeValue(ctx, exception);
}

// ---------------------------------------------------------------------------- From the app to the script

typedef struct {
    const uint8_t *at;
} Reader;

static int32_t read_int(Reader *reader) {
    int32_t number;
    memcpy(&number, reader->at, 4);
    reader->at += 4;
    return number;
}

static double read_double(Reader *reader) {
    double number;
    memcpy(&number, reader->at, 8);
    reader->at += 8;
    return number;
}

static JSValue read_value(Engine *engine, Reader *reader);

static JSValue read_text(Engine *engine, Reader *reader) {
    int32_t length = read_int(reader);
    JSValue text = JS_NewStringLen(engine->ctx, (const char *)reader->at, length);
    reader->at += length;
    return text;
}

static void read_members(Engine *engine, Reader *reader, JSValueConst object) {
    int32_t count = read_int(reader);
    for (int32_t i = 0; i < count; i++) {
        int32_t length = read_int(reader);
        JSAtom name = JS_NewAtomLen(engine->ctx, (const char *)reader->at, length);
        reader->at += length;
        JS_DefinePropertyValue(engine->ctx, object, name, read_value(engine, reader), JS_PROP_C_W_E);
        JS_FreeAtom(engine->ctx, name);
    }
}

static JSValue read_value(Engine *engine, Reader *reader) {
    JSContext *ctx = engine->ctx;
    switch (*reader->at++) {
        case TAG_NULL: return JS_NULL;
        case TAG_FALSE: return JS_FALSE;
        case TAG_TRUE: return JS_TRUE;
        case TAG_NUMBER: return JS_NewNumber(ctx, read_double(reader));
        case TAG_STRING: return read_text(engine, reader);
        case TAG_ARRAY: {
            JSValue array = JS_NewArray(ctx);
            int32_t count = read_int(reader);
            for (int32_t i = 0; i < count; i++) JS_SetPropertyUint32(ctx, array, i, read_value(engine, reader));
            return array;
        }
        case TAG_NUMBERS: {
            JSValue array = JS_NewArray(ctx);
            int32_t count = read_int(reader);
            for (int32_t i = 0; i < count; i++) JS_SetPropertyUint32(ctx, array, i, JS_NewNumber(ctx, read_double(reader)));
            return array;
        }
        case TAG_OBJECT: {
            JSValue object = JS_NewObject(ctx);
            read_members(engine, reader, object);
            return object;
        }
        case TAG_DATE: return JS_NewDate(ctx, read_double(reader));
        case TAG_FUNCTION_OF_SCRIPT: return JS_DupValue(ctx, table_get(&engine->functions, read_int(reader)));
        case TAG_FUNCTION_OF_APP: {
            JSValue function = JS_NewObjectClass(ctx, engine->function_class);
            // (Not NULL for the first one)
            JS_SetOpaque(function, (void *)(intptr_t)(read_int(reader) + 1));
            return function;
        }
        case TAG_OBJECT_TO_KEEP: {
            // Kotlin gives the numbers from 0 on, and uses one again after a while.
            int index = read_int(reader);
            JSValue object = JS_NewObject(ctx);
            table_remove(ctx, &engine->objects, index);
            engine->objects.free = -1;
            while (index >= engine->objects.count) table_add(&engine->objects, JS_UNDEFINED);
            engine->objects.values[index] = JS_DupValue(ctx, object);
            read_members(engine, reader, object);
            return object;
        }
        case TAG_OBJECT_AGAIN: return JS_DupValue(ctx, table_get(&engine->objects, read_int(reader)));
        default: return JS_UNDEFINED;
    }
}

// ---------------------------------------------------------------------------- Functions of the app

static JSValue call_app(
    JSContext *ctx, JSValueConst function, JSValueConst this_value, int argc, JSValueConst *argv, int flags
) {
    Engine *engine = JS_GetContextOpaque(ctx);
    JNIEnv *env = environment(engine);
    Writer writer = {0};
    write_byte(&writer, TAG_ARRAY);
    write_int(&writer, argc);
    for (int i = 0; i < argc; i++) write_value(engine, &writer, argv[i], 0);
    jbyteArray arguments = (*env)->NewByteArray(env, (jsize)writer.count);
    if (arguments) (*env)->SetByteArrayRegion(env, arguments, 0, (jsize)writer.count, (jbyte *)writer.bytes);
    free(writer.bytes);
    jint number = (jint)(intptr_t)JS_GetOpaque(function, engine->function_class) - 1;
    jbyteArray result = arguments
        ? (*env)->CallObjectMethod(env, engine->host, engine->call, number, arguments) : NULL;
    (*env)->DeleteLocalRef(env, arguments);
    // The time that the chart takes to draw is not the script's.
    engine->start = now();
    if ((*env)->ExceptionCheck(env)) {
        (*env)->ExceptionDescribe(env);
        (*env)->ExceptionClear(env);
        return JS_ThrowInternalError(ctx, "the app has failed");
    }
    if (!result) return JS_UNDEFINED;

    jsize count = (*env)->GetArrayLength(env, result);
    uint8_t *bytes = malloc(count);
    (*env)->GetByteArrayRegion(env, result, 0, count, (jbyte *)bytes);
    (*env)->DeleteLocalRef(env, result);
    JSValue value;
    Reader reader = {bytes};
    if (bytes[0] == TAG_ERROR) {
        reader.at += 2;
        value = JS_NewError(ctx);
        JS_DefinePropertyValueStr(ctx, value, "message", read_text(engine, &reader), JS_PROP_C_W_E);
        value = JS_Throw(ctx, value);
    } else {
        value = read_value(engine, &reader);
    }
    free(bytes);
    return value;
}

static void finalize_function(JSRuntime *rt, JSValueConst function) {
    Engine *engine = JS_GetRuntimeOpaque(rt);
    intptr_t number = (intptr_t)JS_GetOpaque(function, engine->function_class);
    JNIEnv *env = environment(engine);
    if (number) (*env)->CallVoidMethod(env, engine->host, engine->release, (jint)(number - 1));
}

// ---------------------------------------------------------------------------- The functions of ScriptEngine

static void enter(Engine *engine) {
    if (engine->depth++ == 0) {
        // The engine is made on one thread and used on another.
        JS_UpdateStackTop(engine->rt);
        engine->is_over = false;
    }
    engine->start = now();
}

static jbyteArray bytes_of(JNIEnv *env, Writer *writer) {
    jbyteArray array = (*env)->NewByteArray(env, (jsize)writer->count);
    if (array) (*env)->SetByteArrayRegion(env, array, 0, (jsize)writer->count, (jbyte *)writer->bytes);
    free(writer->bytes);
    return array;
}

// The end of a call from Kotlin, whose result is `value`. Returns null for undefined.
static jbyteArray leave(Engine *engine, JNIEnv *env, JSValue value) {
    Writer writer = {0};
    if (JS_IsException(value)) write_error(engine, &writer);
    else if (!JS_IsUndefined(value)) write_value(engine, &writer, value, 0);
    JS_FreeValue(engine->ctx, value);
    if (engine->depth == 1) {
        // What waits for a Promise
        JSContext *ctx;
        while (JS_IsJobPending(engine->rt)) {
            if (JS_ExecutePendingJob(engine->rt, &ctx) < 0) JS_FreeValue(ctx, JS_GetException(ctx));
        }
    }
    engine->depth--;
    return writer.count ? bytes_of(env, &writer) : NULL;
}

#define EXPORT(result, name) JNIEXPORT result JNICALL Java_io_github_andy_1sheng_echarts_gallery_script_ScriptEngine_##name

EXPORT(jlong, create)(JNIEnv *env, jobject host) {
    Engine *engine = calloc(1, sizeof(Engine));
    (*env)->GetJavaVM(env, &engine->vm);
    engine->host = (*env)->NewWeakGlobalRef(env, host);
    jclass class = (*env)->GetObjectClass(env, host);
    engine->call = (*env)->GetMethodID(env, class, "call", "(I[B)[B");
    engine->release = (*env)->GetMethodID(env, class, "release", "(I)V");
    engine->functions.free = engine->objects.free = -1;
    engine->limit = 1e9;
    engine->image_prototype = engine->canvas_prototype = JS_UNDEFINED;

    engine->quarter = INT64_MIN;
    JSRuntimeOptions options = {
        .version = JS_RUNTIME_OPTIONS_VERSION, .timezone_offset = timezone_offset, .clock_opaque = engine,
    };
    engine->rt = JS_NewRuntime3(&options);
    JS_SetRuntimeOpaque(engine->rt, engine);
    JS_SetMaxStackSize(engine->rt, STACK_SIZE);
    JS_SetInterruptHandler(engine->rt, on_interrupt, engine);
    engine->ctx = JS_NewContext(engine->rt);
    JS_SetContextOpaque(engine->ctx, engine);

    JSClassDef definition = {"Function", .finalizer = finalize_function, .call = call_app};
    JS_NewClassID(engine->rt, &engine->function_class);
    JS_NewClass(engine->rt, engine->function_class, &definition);
    JSValue global = JS_GetGlobalObject(engine->ctx), function = get(engine->ctx, global, "Function");
    JS_SetClassProto(engine->ctx, engine->function_class, get(engine->ctx, function, "prototype"));
    JS_FreeValue(engine->ctx, function);
    JS_FreeValue(engine->ctx, global);
    return (jlong)(intptr_t)engine;
}

EXPORT(void, destroy)(JNIEnv *env, jobject host, jlong handle) {
    Engine *engine = (Engine *)(intptr_t)handle;
    JS_UpdateStackTop(engine->rt);
    table_close(engine->ctx, &engine->functions);
    table_close(engine->ctx, &engine->objects);
    JS_FreeValue(engine->ctx, engine->image_prototype);
    JS_FreeValue(engine->ctx, engine->canvas_prototype);
    JS_FreeContext(engine->ctx);
    JS_FreeRuntime(engine->rt);
    (*env)->DeleteWeakGlobalRef(env, engine->host);
    free(engine);
}

static JSValue evaluate(Engine *engine, JNIEnv *env, jbyteArray source, jstring name, int flags) {
    jsize count = (*env)->GetArrayLength(env, source);
    // (With the zero at its end that the parser needs)
    char *text = calloc(1, count + 1);
    (*env)->GetByteArrayRegion(env, source, 0, count, (jbyte *)text);
    const char *file = (*env)->GetStringUTFChars(env, name, NULL);
    JSValue value = JS_Eval(engine->ctx, text, count, file, JS_EVAL_TYPE_GLOBAL | flags);
    (*env)->ReleaseStringUTFChars(env, name, file);
    free(text);
    return value;
}

// The value of a source in UTF-8
EXPORT(jbyteArray, evaluate)(JNIEnv *env, jobject host, jlong handle, jbyteArray source, jstring name) {
    Engine *engine = (Engine *)(intptr_t)handle;
    enter(engine);
    return leave(engine, env, evaluate(engine, env, source, name, 0));
}

// Defines a global variable. The source is JSON for most data, which is read in a part of the time that a script takes; else it
// is an expression.
EXPORT(jbyteArray, define)(JNIEnv *env, jobject host, jlong handle, jstring name, jbyteArray source) {
    Engine *engine = (Engine *)(intptr_t)handle;
    JSContext *ctx = engine->ctx;
    enter(engine);
    jsize count = (*env)->GetArrayLength(env, source);
    // (With room for the brackets, and with the zero at its end that the parsers need)
    char *text = calloc(1, count + 3);
    (*env)->GetByteArrayRegion(env, source, 0, count, (jbyte *)text + 1);
    JSValue value = JS_ParseJSON(ctx, text + 1, count, "data.json");
    if (JS_IsException(value)) {
        JS_FreeValue(ctx, JS_GetException(ctx));
        text[0] = '(';
        text[count + 1] = ')';
        value = JS_Eval(ctx, text, count + 2, "data.js", JS_EVAL_TYPE_GLOBAL);
    }
    free(text);
    if (JS_IsException(value)) return leave(engine, env, value);
    const char *key = (*env)->GetStringUTFChars(env, name, NULL);
    JSValue global = JS_GetGlobalObject(ctx);
    JS_SetPropertyStr(ctx, global, key, value);
    JS_FreeValue(ctx, global);
    (*env)->ReleaseStringUTFChars(env, name, key);
    return leave(engine, env, JS_UNDEFINED);
}

EXPORT(void, setTimeLimit)(JNIEnv *env, jobject host, jlong handle, jdouble seconds) {
    ((Engine *)(intptr_t)handle)->limit = seconds;
}

// A source that `load` runs without reading it again, or null if it has an error
EXPORT(jbyteArray, compile)(JNIEnv *env, jobject host, jlong handle, jbyteArray source, jstring name) {
    Engine *engine = (Engine *)(intptr_t)handle;
    enter(engine);
    JSValue function = evaluate(engine, env, source, name, JS_EVAL_FLAG_COMPILE_ONLY);
    Writer writer = {0};
    size_t count = 0;
    uint8_t *code = JS_IsException(function) ? NULL
        : JS_WriteObject(engine->ctx, &count, function, JS_WRITE_OBJ_BYTECODE);
    if (code) memcpy(writer_reserve(&writer, count), code, count);
    js_free(engine->ctx, code);
    leave(engine, env, JS_IsException(function) ? function : (JS_FreeValue(engine->ctx, function), JS_UNDEFINED));
    return writer.count ? bytes_of(env, &writer) : NULL;
}

EXPORT(jbyteArray, load)(JNIEnv *env, jobject host, jlong handle, jbyteArray code) {
    Engine *engine = (Engine *)(intptr_t)handle;
    enter(engine);
    jsize count = (*env)->GetArrayLength(env, code);
    jbyte *bytes = (*env)->GetByteArrayElements(env, code, NULL);
    JSValue function = JS_ReadObject(engine->ctx, (uint8_t *)bytes, count, JS_READ_OBJ_BYTECODE);
    (*env)->ReleaseByteArrayElements(env, code, bytes, JNI_ABORT);
    JSValue value = JS_IsException(function) ? function : JS_EvalFunction(engine->ctx, function);
    if (JS_IsException(value)) return leave(engine, env, value);
    // What a script ends with is of no use, and may be large.
    JS_FreeValue(engine->ctx, value);
    return leave(engine, env, JS_UNDEFINED);
}

// The classes of the prelude that stand in for `HTMLImageElement` and `HTMLCanvasElement`
EXPORT(void, setClasses)(JNIEnv *env, jobject host, jlong handle, jint image, jint canvas) {
    Engine *engine = (Engine *)(intptr_t)handle;
    engine->image_prototype = get(engine->ctx, table_get(&engine->functions, image), "prototype");
    engine->canvas_prototype = get(engine->ctx, table_get(&engine->functions, canvas), "prototype");
}

// Calls a function of the script. `arguments` is an array.
EXPORT(jbyteArray, callFunction)(JNIEnv *env, jobject host, jlong handle, jint number, jbyteArray arguments) {
    Engine *engine = (Engine *)(intptr_t)handle;
    enter(engine);
    jsize size = (*env)->GetArrayLength(env, arguments);
    uint8_t small[1024], *bytes = size > (jsize)sizeof(small) ? malloc(size) : small;
    (*env)->GetByteArrayRegion(env, arguments, 0, size, (jbyte *)bytes);
    Reader reader = {bytes + 1};
    int count = read_int(&reader);
    JSValue few[8], *values = count > 8 ? malloc(count * sizeof(JSValue)) : few;
    for (int i = 0; i < count; i++) values[i] = read_value(engine, &reader);
    if (bytes != small) free(bytes);
    // It may be forgotten while it runs.
    JSValue function = JS_DupValue(engine->ctx, table_get(&engine->functions, number));
    JSValue value = JS_Call(engine->ctx, function, JS_UNDEFINED, count, (JSValueConst *)values);
    JS_FreeValue(engine->ctx, function);
    for (int i = 0; i < count; i++) JS_FreeValue(engine->ctx, values[i]);
    if (values != few) free(values);
    return leave(engine, env, value);
}

EXPORT(void, forget)(JNIEnv *env, jobject host, jlong handle, jint number) {
    Engine *engine = (Engine *)(intptr_t)handle;
    table_remove(engine->ctx, &engine->functions, number);
}
