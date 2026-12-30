// The parts of the gallery that need no device: the lexer, the folding, the editor and the search. The twins of the last tests
// of ExampleScriptTests.swift.

package io.github.andy_sheng.echarts.gallery

import io.github.andy_sheng.echarts.gallery.script.ExampleSource
import io.github.andy_sheng.echarts.gallery.script.ScriptHighlighter
import io.github.andy_sheng.echarts.gallery.script.ScriptToken
import io.github.andy_sheng.echarts.gallery.script.scriptIndentation
import io.github.andy_sheng.echarts.gallery.script.scriptPunctuation
import io.github.andy_sheng.echarts.gallery.script.scriptTokens
import java.io.File
import org.json.JSONArray
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SourceTest {
    private val assets = File("../../assets")
    private val all = GalleryExample.parse(File(assets, "examples/index.json").readText())

    @Test
    fun chinesePunctuationIsCodeOutsideOfStrings() {
        fun typed(char: Char, source: String): Char {
            val at = source.indexOf('|')  // the cursor
            val text = source.removeRange(at, at + 1)
            return scriptPunctuation(char, at, text, scriptTokens(text)) ?: char
        }
        assertEquals('}', typed('」', "option = { a: 1 |"))
        assertEquals(',', typed('，', "a: 'x'|"))
        assertEquals('，', typed('，', "a: '|'"))
        assertEquals('，', typed('，', "a: '你好|"))
        assertEquals('，', typed('，', "a: '你好|\n b: 1"))
        assertEquals('\'', typed('’', "a: '你好|"))
        assertEquals('。', typed('。', "// 说明|"))
        assertEquals(';', typed('；', "/* 说明 */|"))
        assertEquals('好', typed('好', "a: |"))
    }

    @Test
    fun bigDataIsFoldedAndComesBack() {
        val numbers = (0 until 900).joinToString(",")
        val source = ExampleSource(
            """
            // data: [1, 2]
            var twice = function (x) { return x * 2; };
            option = { title: { text: 'big' }, series: [{ type: 'pie', data: [$numbers].map(twice) }] };
            """.trimIndent()
        )
        assertEquals(listOf("\$data1"), source.folds.map { it.name })
        assertTrue(source.text, "data: \$data1 /* 已折叠：900 项" in source.text)
        assertTrue("// data: [1, 2]" in source.text)
        assertTrue(source.standalone(source.text).startsWith("var \$data1 = [0,1,2,"))
    }

    @Test
    fun aShortSourceIsNotChanged() {
        val script = "var re = /[\"']/g; // it's\noption = { a: `\${1}`, b: 'x' };\n"
        assertEquals(script, ExampleSource(script).text)
        assertTrue(ExampleSource(script).folds.isEmpty())
    }

    /** What the editor shows of any example is short, and nothing is lost. */
    @Test
    fun allSourcesFitIntoTheEditor() {
        assertTrue(all.size > 400)
        for (example in all) {
            // (Those with base64 need Android.)
            val script = File(assets, "examples/${example.name}.js").readText()
            if ("{{base64:" in script) continue
            val expanded = GalleryExample.expand(script) { File(assets, it).readBytes() }
            assertFalse(example.name, "{{data" in expanded)
            val source = ExampleSource(expanded)
            assertTrue("${example.name} ${source.text.length}", source.text.length < 70_000)
            assertTrue(example.name, source.text.lines().all { it.length < 2000 })
            var restored = source.text
            for (fold in source.folds.reversed()) {
                val at = restored.indexOf(fold.name + " /* ")
                restored = restored.replaceRange(at, restored.indexOf("*/", at) + 2, fold.script)
            }
            assertEquals(example.name, expanded.trim('\n', '\r') + "\n", restored)
        }
    }

    /** The colours after a number of edits are those of the whole source. */
    @Test
    fun theHighlighterFindsWhatAnEditChanges() {
        val edits = listOf(
            "option = { a: 'x', b: 12 };", "option = { a: 'xy', b: 12 };", "option = { a: 'xy, b: 12 };",
            "/* option = { a: 'xy, b: 12 };", "/* option */ = { a: 'xy', b: 12 };\n\n// 12",
            "/* option */ = { a: 'xy', b: 12 };\n\n// 12", "", "12",
        )
        val highlighter = ScriptHighlighter()
        var colours = emptyList<ScriptToken.Kind?>()
        var last = ""
        for (text in edits) {
            // What a text field does: the text outside of the edit keeps its colours.
            val start = last.commonPrefixWith(text).length
            val end = last.drop(start).commonSuffixWith(text.drop(start)).length
            val new = (colours.take(start) + List(text.length - end - start) { null } + colours.takeLast(end)).toMutableList()
            last = text
            highlighter.update(text)?.let { change ->
                for (index in change.start until change.end) new[index] = null
                for (token in change.tokens) for (index in token.start until token.end) new[index] = token.kind
            }
            colours = new
            val expected = arrayOfNulls<ScriptToken.Kind>(text.length)
            for (token in scriptTokens(text)) for (index in token.start until token.end) expected[index] = token.kind
            // An edit in a gap between two tokens changes no token.
            assertArrayEquals(text, expected, colours.toTypedArray())
            assertEquals(text.split("\n").size, highlighter.lineStarts.size)
            assertNull("nothing has changed", highlighter.update(text))
        }
    }

    @Test
    fun theNextLineIsIndented() {
        assertEquals("  ", scriptIndentation("option = {"))
        assertEquals("      ", scriptIndentation("    data: [ "))
        assertEquals("    ", scriptIndentation("    name: 'x',"))
        assertEquals("", scriptIndentation(""))
    }

    @Test
    fun examplesAreFoundByAllWords() {
        val titles = JSONArray(File(assets, "gallery/sections.json").readText()).objects()
            .associate { it.getString("id") to it.getString("title") }
        val sections = GallerySection.group(all, titles)
        assertEquals("line", sections.first().id)
        assertEquals("port", sections.last().id)
        assertTrue("each category has a title", sections.all { it.id == "port" || it.id in titles })
        assertEquals(sections.size, GallerySection.matching(" ", sections).size)
        assertEquals(all.map { it.name }.toSet(), sections.flatMap { it.examples }.map { it.name }.toSet())
        for (query in listOf("折线图 堆叠", "LINE stack", "line\u2006stack")) {
            val found = GallerySection.matching(query, sections).flatMap { it.examples }.map { it.name }
            assertTrue(query, "official-line-stack" in found)
            assertFalse(query, "official-line-simple" in found)
        }
        assertTrue(GallerySection.matching("no such example", sections).isEmpty())
    }
}
