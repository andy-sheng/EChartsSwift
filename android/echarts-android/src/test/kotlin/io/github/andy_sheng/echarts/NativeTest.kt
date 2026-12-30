// The JVM finds a native method by its name, package included, and only when it is called. So a name that differs between
// Kotlin and Rust would be a crash in the app.

package io.github.andy_sheng.echarts

import java.io.File
import java.lang.reflect.Modifier
import org.junit.Assert.assertEquals
import org.junit.Test

class NativeTest {
    private val repository = generateSequence(File("").absoluteFile) { it.parentFile }
        .first { File(it, "rust/crates/ffi/src/jni.rs").exists() }
    private val source = File(repository, "rust/crates/ffi/src/jni.rs").readText()

    @Test
    fun rustHasEveryNativeMethod() {
        val exported = Regex("fn (Java_\\w+)").findAll(source).map { it.groupValues[1] }.toSortedSet()

        // `_` is `_1` in the name of a native method, and a dot is `_`.
        val prefix = "Java_" + Native::class.java.name.replace("_", "_1").replace('.', '_') + "_"
        val declared = Native::class.java.declaredMethods.filter { Modifier.isNative(it.modifiers) }
        assertEquals(declared.map { prefix + it.name }.toSortedSet(), exported)
    }

    /** R8 would rename or remove what only Rust calls, and the app would find out when it runs. */
    @Test
    fun anAppThatShrinksItsCodeKeepsWhatRustCalls() {
        val called = Regex("\"(\\w+)\",\\s*\"\\(").findAll(source).map { it.groupValues[1] }.toSortedSet()
        val interfaces = listOf(Platform::class.java, ChartHost::class.java)
        assertEquals(interfaces.flatMap { it.declaredMethods.toList() }.map { it.name }.toSortedSet(), called)

        val rules = File(repository, "android/echarts-android/consumer-rules.pro").readLines()
        val expected = interfaces.map { "-keep interface ${it.name} { <methods>; }" } +
            "-keepclasseswithmembernames class ${Native::class.java.name} { native <methods>; }"
        assertEquals(expected, rules.filter { it.startsWith("-") })
    }
}
