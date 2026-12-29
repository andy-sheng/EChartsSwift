# For apps that shrink their code with R8; the library brings these rules along.
#
# rust/crates/ffi/src/jni.rs calls the methods of these interfaces by their names, and R8 sees no caller of them.
-keep interface io.github.andy_sheng.echarts.Platform { <methods>; }
-keep interface io.github.andy_sheng.echarts.ChartHost { <methods>; }

# The functions of the core are found by the names of the class and of its methods.
-keepclasseswithmembernames class io.github.andy_sheng.echarts.Native { native <methods>; }
