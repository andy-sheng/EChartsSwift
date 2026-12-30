// The constants of DrawListFormat against rust/crates/drawlist/src/format.rs, name by name.
// Tests/EChartsTests/DrawListFormatParityTests.swift does the same for the Swift player.

package io.github.andy_sheng.echarts

import java.io.File
import java.lang.reflect.Modifier
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DrawListFormatTest {

    @Test
    fun `every constant matches the Rust format`() {
        val rust = rustConstants()
        assertTrue("format.rs did not parse", rust.size > 30)

        val kotlin = DrawListFormat::class.java.declaredFields
            .filter { Modifier.isStatic(it.modifiers) && it.type == Int::class.javaPrimitiveType }
            .associate { it.isAccessible = true; it.name to it.getInt(null) }

        for ((name, value) in rust) {
            assertEquals("DrawListFormat.$name", value, kotlin[name])
        }
        for (name in kotlin.keys) {
            assertTrue("$name is not in format.rs", rust.containsKey(name))
        }
    }

    /** `pub const NAME: u32 = value;` of format.rs, hex and underscores included. */
    private fun rustConstants(): Map<String, Int> {
        val file = formatRs()
        val pattern = Regex("""pub const (\w+): (?:u32|usize) = (0x[0-9a-fA-F_]+|[0-9_]+);""")
        return pattern.findAll(file.readText()).associate { match ->
            val literal = match.groupValues[2].replace("_", "")
            val value = if (literal.startsWith("0x")) literal.substring(2).toLong(16) else literal.toLong()
            match.groupValues[1] to value.toInt()
        }
    }

    private fun formatRs(): File {
        var dir: File? = File("").absoluteFile
        while (dir != null) {
            val candidate = File(dir, "rust/crates/drawlist/src/format.rs")
            if (candidate.isFile) return candidate
            dir = dir.parentFile
        }
        throw AssertionError("rust/crates/drawlist/src/format.rs not found above ${File("").absolutePath}")
    }
}
