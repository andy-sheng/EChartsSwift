// Splits JavaScript into tokens, to colour it and to find its data. The twin of
// Sources/GalleryCore/Script/ScriptLexer.swift: change both together.

package io.github.andy_sheng.echarts.gallery.script

/** A token of a source, from [start] to before [end]. White space is left out. */
class ScriptToken(val kind: Kind, val start: Int, val end: Int) {
    enum class Kind { COMMENT, STRING, REGEX, NUMBER, WORD, KEYWORD, PUNCTUATION }

    val length get() = end - start
}

private val keywords = setOf(
    "async", "await", "break", "case", "catch", "class", "const", "continue", "default", "delete", "do", "else",
    "extends", "false", "finally", "for", "function", "if", "in", "instanceof", "let", "new", "null", "of", "return",
    "static", "super", "switch", "this", "throw", "true", "try", "typeof", "undefined", "var", "void", "while",
    "yield",
)
private const val LONGEST_KEYWORD = 10

private fun isSpace(char: Char) = when (char) {
    in '\u0009'..'\u000D', ' ', '\u00A0', '\u2028', '\u2029', '\u3000', '\uFEFF' -> true
    else -> false
}

private fun isWord(char: Char) = when (char) {
    in '0'..'9', in 'A'..'Z', in 'a'..'z', '$', '_' -> true
    else -> char.code > 0x7F && !isSpace(char)
}

/** Goes from token to token. The data of an example has millions, so a list of them would take more memory than an app gets. */
class ScriptLexer(private val text: CharSequence) {
    var kind = ScriptToken.Kind.PUNCTUATION
        private set
    var start = 0
        private set
    var end = 0
        private set
    private var last: ScriptToken.Kind? = null  // the last one that is not a comment, and its last character
    private var lastChar = '\u0000'

    /** After a value a slash divides, elsewhere it starts a regular expression. */
    private fun startsRegex(): Boolean = when (last) {
        ScriptToken.Kind.NUMBER, ScriptToken.Kind.STRING, ScriptToken.Kind.REGEX, ScriptToken.Kind.WORD -> false
        ScriptToken.Kind.PUNCTUATION -> lastChar !in ")]}"
        else -> true
    }

    /** Whether there is another token. An unfinished one, such as a string without its closing quote, ends with its line or
     * with the source. */
    fun next(): Boolean {
        val count = text.length
        var i = end
        while (i < count && isSpace(text[i])) i += 1
        if (i == count) return false
        start = i
        val char = text[i]
        val next = if (i + 1 < count) text[i + 1] else '\u0000'
        kind = ScriptToken.Kind.PUNCTUATION
        when {
            char == '/' && next == '/' -> {
                kind = ScriptToken.Kind.COMMENT
                while (i < count && text[i] != '\n') i += 1
            }
            char == '/' && next == '*' -> {
                kind = ScriptToken.Kind.COMMENT
                i += 2
                while (i < count && !(text[i] == '/' && text[i - 1] == '*' && i > start + 2)) i += 1
                i = minOf(i + 1, count)
            }
            char == '"' || char == '\'' || char == '`' -> {
                kind = ScriptToken.Kind.STRING
                i += 1
                while (i < count && text[i] != char) {
                    if (text[i] == '\\') i += 1
                    else if (text[i] == '\n' && char != '`') break
                    i += 1
                }
                i = minOf(i + 1, count)
            }
            char == '/' && startsRegex() -> {
                kind = ScriptToken.Kind.REGEX
                i += 1
                var inClass = false
                while (i < count && text[i] != '\n' && (inClass || text[i] != '/')) {
                    when (text[i]) {
                        '\\' -> i += 1
                        '[' -> inClass = true
                        ']' -> inClass = false
                    }
                    i += 1
                }
                i = minOf(i + 1, count)
                while (i < count && isWord(text[i])) i += 1
            }
            char in '0'..'9' || char == '.' && next in '0'..'9' -> {
                kind = ScriptToken.Kind.NUMBER
                while (i < count && (isWord(text[i]) || text[i] == '.' ||
                        (text[i] == '+' || text[i] == '-') && text[i - 1] in "eE" && next !in "xX")) i += 1
            }
            isWord(char) -> {
                while (i < count && isWord(text[i])) i += 1
                kind = if (i - start <= LONGEST_KEYWORD && text.substring(start, i) in keywords) {
                    ScriptToken.Kind.KEYWORD
                } else ScriptToken.Kind.WORD
            }
            else -> i += 1
        }
        end = i
        if (kind != ScriptToken.Kind.COMMENT) {
            last = kind
            lastChar = text[i - 1]
        }
        return true
    }
}

fun scriptTokens(text: CharSequence): List<ScriptToken> {
    val lexer = ScriptLexer(text)
    val tokens = ArrayList<ScriptToken>()
    while (lexer.next()) tokens.add(ScriptToken(lexer.kind, lexer.start, lexer.end))
    return tokens
}

private val punctuation = mapOf(
    '，' to ',', '。' to '.', '：' to ':', '；' to ';', '（' to '(', '）' to ')', '「' to '{', '」' to '}', '【' to '[',
    '】' to ']', '《' to '<', '》' to '>', '！' to '!', '？' to '?', '＝' to '=', '＋' to '+', '＊' to '*', '／' to '/',
    '｜' to '|', '＆' to '&', '‘' to '\'', '’' to '\'', '“' to '"', '”' to '"',
)

/**
 * What to insert at [position] for a character that a Chinese keyboard types where JavaScript needs `,` or `}`. null if it
 * stays: in a string or a comment it is text. Only the quotes are replaced there as well, to end the string.
 */
fun scriptPunctuation(char: Char, position: Int, source: CharSequence, tokens: List<ScriptToken>): Char? {
    val replacement = punctuation[char] ?: return null
    if (replacement == '\'' || replacement == '"') return replacement
    val isText = tokens.any { token ->
        if (token.start >= position || position > token.end) return@any false
        when (token.kind) {
            ScriptToken.Kind.COMMENT -> position < token.end || source[token.start + 1] == '/'  // to the line's end
            ScriptToken.Kind.STRING -> {
                val isClosed = token.length > 1 && source[token.end - 1] == source[token.start]
                position < token.end || !isClosed
            }
            else -> false
        }
    }
    return if (isText) null else replacement
}
