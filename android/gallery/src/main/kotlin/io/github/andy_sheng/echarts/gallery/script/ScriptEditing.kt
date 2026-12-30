// What the editor of a source needs to know about it. The twin of Sources/GalleryCore/Script/ScriptEditing.swift.

package io.github.andy_sheng.echarts.gallery.script

/** The tokens and the lines of a source that is being edited. It finds the part whose colours an edit has changed. */
class ScriptHighlighter {
    /** Where the lines start */
    var lineStarts = intArrayOf(0)
        private set
    var tokens: List<ScriptToken> = emptyList()
        private set
    private var length = 0

    /** The part to colour again, with its tokens. The text between the tokens has no colour. */
    class Change(val start: Int, val end: Int, val tokens: List<ScriptToken>)

    /** null if nothing has changed */
    fun update(text: CharSequence): Change? {
        val starts = ArrayList<Int>()
        starts.add(0)
        for (index in text.indices) if (text[index] == '\n') starts.add(index + 1)
        lineStarts = starts.toIntArray()
        val old = tokens
        val new = scriptTokens(text)
        tokens = new
        val common = minOf(old.size, new.size)
        var first = 0
        while (first < common && old[first].kind == new[first].kind && old[first].start == new[first].start &&
            old[first].end == new[first].end) first += 1
        // From the end the ranges have moved by the length of the change.
        val shift = text.length - length
        var last = 0
        while (last < common - first) {
            val a = old[old.size - 1 - last]
            val b = new[new.size - 1 - last]
            if (a.kind != b.kind || a.start + shift != b.start || a.length != b.length) break
            last += 1
        }
        length = text.length
        val start = if (first > 0) new[first - 1].end else 0
        val end = if (last > 0) new[new.size - last].start else text.length
        return if (start < end) Change(start, end, new.subList(first, new.size - last)) else null
    }
}

/** The spaces at the start of the line after [line]: those of [line], and a step more after an open bracket. */
fun scriptIndentation(line: String): String {
    val indent = line.takeWhile { it == ' ' }
    val last = line.lastOrNull { it != ' ' }
    return if (last != null && last in "{[(") "$indent  " else indent
}
