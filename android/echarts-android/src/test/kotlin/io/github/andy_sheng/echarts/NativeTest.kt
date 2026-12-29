// The JVM finds a native method by its name, package included, and only when it is called. So a name that differs between
// Kotlin and Rust would be a crash in the app.

package io.github.andy_sheng.echarts

import java.io.File
import java.lang.reflect.Modifier
import org.junit.Assert.assertEquals
import org.junit.Test

class NativeTest {
    @Test
    fun rustHasEveryNativeMethod() {
        var folder: File? = File("").absoluteFile
        while (folder != null && !File(folder, "rust/crates/ffi/src/jni.rs").exists()) {
            folder = folder.parentFile
        }
        val source = File(folder, "rust/crates/ffi/src/jni.rs").readText()
        val exported = Regex("fn (Java_\\w+)").findAll(source).map { it.groupValues[1] }.toSortedSet()

        // `_` is `_1` in the name of a native method, and a dot is `_`.
        val prefix = "Java_" + Native::class.java.name.replace("_", "_1").replace('.', '_') + "_"
        val declared = Native::class.java.declaredMethods.filter { Modifier.isNative(it.modifiers) }
        assertEquals(declared.map { prefix + it.name }.toSortedSet(), exported)
    }
}
