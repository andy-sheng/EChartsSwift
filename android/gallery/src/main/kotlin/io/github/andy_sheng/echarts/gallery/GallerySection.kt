// How the gallery groups and searches the examples. The twin of Sources/GalleryCore/GallerySection.swift.

package io.github.andy_sheng.echarts.gallery

import org.json.JSONArray

/** A category of the website, or the demos of the port */
class GallerySection(val id: String, val title: String, val examples: List<GalleryExample>) {

    companion object {
        val all: List<GallerySection> by lazy {
            val titles = JSONArray(GalleryFiles.readText("gallery/sections.json")).objects()
                .associate { it.getString("id") to it.getString("title") }
            group(GalleryExample.all, titles)
        }

        /** [titles] has the categories in the order of the website. */
        internal fun group(all: List<GalleryExample>, titles: Map<String, String>): List<GallerySection> {
            val examples = HashMap<String, ArrayList<GalleryExample>>()
            for (example in all) {
                if (!example.isOfficial) continue
                for (category in listOf(example.category) + example.alsoIn) {
                    examples.getOrPut(category, ::ArrayList).add(example)
                }
            }
            val others = examples.keys.filter { it !in titles }.sorted()
            return (titles.keys + others).mapNotNull { id ->
                examples[id]?.let { GallerySection(id, titles[id] ?: id, it) }
            } + GallerySection("port", "移植用例", all.filter { !it.isOfficial })
        }

        /** The examples that contain all words of [query], in their title, their name or their category */
        fun matching(query: String, sections: List<GallerySection> = all): List<GallerySection> {
            // An input method may put narrow spaces between the syllables that it is still composing.
            val words = query.lowercase().split(Regex("""[\s\p{Z}]+""")).filter { it.isNotEmpty() }
            if (words.isEmpty()) return sections
            return sections.mapNotNull { section ->
                val examples = section.examples.filter { example ->
                    val text = "${section.title} ${section.id} ${example.name} ${example.summary}".lowercase()
                    words.all { it in text }
                }
                if (examples.isEmpty()) null else GallerySection(section.id, section.title, examples)
            }
        }
    }
}
