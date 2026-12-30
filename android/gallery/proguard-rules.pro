# script_engine.c calls these two by their names, and is found by the names of the others.
-keepclassmembers class io.github.andy_sheng.echarts.gallery.script.ScriptEngine {
    byte[] call(int, byte[]);
    void release(int);
}
-keepclasseswithmembernames class io.github.andy_sheng.echarts.gallery.script.ScriptEngine { native <methods>; }
