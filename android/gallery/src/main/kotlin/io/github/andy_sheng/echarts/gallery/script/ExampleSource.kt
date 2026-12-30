// The source of an example as an editor shows it. The twin of Sources/GalleryCore/Script/ExampleSource.swift: change both
// together.
//
// Up to 30 MB of a source is data that the website loads from a file, or a library such as d3, so that is folded: the
// text says `$data1`, and [ExampleScript] defines `$data1` before it runs the text.

package io.github.andy_sheng.echarts.gallery.script

import java.util.Locale

class ExampleSource(script: String) {

    /** What the text calls [name] */
    class Fold(
        val name: String,
        /** The expression that was there */
        val script: String,
    ) {
        /** The same for [ExampleScript], made once because it is long */
        val bytes: ByteArray = script.toByteArray()
    }

    /** For the editor */
    val text: String
    val folds: List<Fold>

    init {
        val folded = foldData(script.trim('\n', '\r') + "\n")
        text = folded.first
        folds = folded.second
    }

    /** [text], which may have been edited, as a script of its own, for the page with echarts.js */
    fun standalone(text: String): String =
        folds.filter { it.name in text }.joinToString("") { "var ${it.name} = ${it.script}; " } + text
}

// ---------------------------------------------------------------------- Folding

/** A longer line does not help anyone who reads the source. */
private const val LONG_LINE = 800

/** More than this makes the editor slow, even in short lines. */
private const val LONG_DATA = 20_000

/** An inlined library is shorter than that, but not a part of the example. */
private const val LONG_LIBRARY = 5000

/** A literal without references, long enough to be folded. Or a library. */
private class Literal(
    val start: Int, val end: Int, val isLibrary: Boolean = false, val itemCount: Int = 1,
    val children: List<Literal> = emptyList(),
    /** The longest part of a line that is in it */
    val lineLength: Int = 0,
) {
    val length get() = end - start
}

private fun foldData(source: String): Pair<String, List<ExampleSource.Fold>> {
    val folded = foldable(source)
    if (folded.isEmpty()) return source to emptyList()
    val text = StringBuilder()
    val folds = ArrayList<ExampleSource.Fold>()
    var end = 0
    for (literal in folded) {
        val name = "\$data${folds.size + 1}"
        val items = if (literal.isLibrary) "第三方库，" else if (literal.itemCount > 1) "${literal.itemCount} 项，" else ""
        text.append(source, end, literal.start).append("$name /* 已折叠：$items${size(literal.length)} */")
        folds.add(ExampleSource.Fold(name, source.substring(literal.start, literal.end)))
        end = literal.end
    }
    return text.append(source, end, source.length).toString() to folds
}

private fun size(bytes: Int): String = when {
    bytes >= 1_000_000 -> String.format(Locale.ROOT, "%.1f MB", bytes / 1e6)
    bytes >= 1000 -> "${Math.round(bytes / 1000.0)} KB"
    else -> "$bytes B"
}

/** An open bracket */
private class Level(
    val start: Int,
    /** Whether it is data: no call, no statement and no name of a variable */
    var isData: Boolean,
) {
    var commaCount = 0
    val literals = ArrayList<Literal>()
}

private val constants = setOf("true", "false", "null", "undefined", "NaN")

/** The parts to fold, in order */
private fun foldable(text: String): List<Literal> {
    val levels = arrayListOf(Level(0, false))
    val roots = ArrayList<Literal>()
    var statementStart = -1

    /** A literal that is not in a longer one */
    fun close(level: Level, end: Int) {
        if (!level.isData) {
            levels.last().isData = false
            roots += level.literals
            return
        }
        if (end - level.start < LONG_LINE) return
        var length = 0
        var longest = 0
        for (index in level.start until end) {
            length = if (text[index] == '\n') 0 else length + 1
            if (length > longest) longest = length
            // Enough to know, and a line may have millions of characters.
            if (length > LONG_LINE) break
        }
        levels.last().literals +=
            Literal(level.start, end, itemCount = level.commaCount + 1, children = level.literals, lineLength = longest)
    }

    val token = ScriptLexer(text)
    val after = ScriptLexer(text)  // one token ahead
    after.next()
    while (token.next()) {
        val next = if (after.next() && after.kind == ScriptToken.Kind.PUNCTUATION) text[after.start] else '\u0000'
        if (token.kind == ScriptToken.Kind.COMMENT) continue
        if (statementStart < 0) statementStart = token.start
        val length = token.end - token.start
        when (token.kind) {
            ScriptToken.Kind.COMMENT, ScriptToken.Kind.NUMBER -> {}
            ScriptToken.Kind.STRING -> {
                if (length > LONG_LINE && next != ':') {
                    levels.last().literals += Literal(token.start, token.end, lineLength = length)
                }
                if (text[token.start] == '`') levels.last().isData = false
            }
            ScriptToken.Kind.REGEX -> levels.last().isData = false
            // A key, or a constant
            ScriptToken.Kind.WORD, ScriptToken.Kind.KEYWORD ->
                if (next != ':' && (length > 9 || text.substring(token.start, token.end) !in constants)) {
                    levels.last().isData = false
                }
            ScriptToken.Kind.PUNCTUATION -> when (text[token.start]) {
                '[', '{' -> levels.add(Level(token.start, true))
                '(' -> levels.add(Level(token.start, false))
                ']', '}', ')' -> if (levels.size > 1) close(levels.removeAt(levels.size - 1), token.end)
                ',' -> levels.last().commaCount += 1
                ':', '-', '+' -> {}
                ';' -> if (levels.size > 1) levels.last().isData = false else {
                    val start = statementStart
                    statementStart = -1
                    // The wrapper that a library has for a page and for a module loader
                    if (token.start - start > LONG_LIBRARY &&
                        "define.amd" in text.substring(start, minOf(start + 1000, token.start))) {
                        roots.removeAll { it.start >= start }
                        roots.add(Literal(start, token.start, isLibrary = true))
                    }
                }
                else -> levels.last().isData = false
            }
        }
    }
    for (level in levels) roots += level.literals

    fun choose(literal: Literal): List<Literal> {
        if (literal.isLibrary) return listOf(literal)
        if (literal.lineLength <= LONG_LINE && literal.length <= LONG_DATA) return emptyList()
        val children = literal.children
        val isList = literal.itemCount >= 20 && children.none { it.length * 2L > literal.length }
        if (!isList && children.isNotEmpty()) {
            // An option, or an object with a few lists: only its data
            val parts = children.flatMap(::choose)
            val rest = literal.length - parts.sumOf { it.length }
            if (parts.isNotEmpty() && parts.size <= 12 && rest < 6000) return parts
        }
        return listOf(literal)
    }
    return roots.flatMap(::choose).sortedBy { it.start }
}
