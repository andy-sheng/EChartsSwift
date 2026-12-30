// The pictures of the first page. The twin of Sources/GalleryCore/GalleryThumbnail.swift.

package io.github.andy_sheng.echarts.gallery

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** A picture that Tools/GalleryTool has drawn with the Rust core, put into the app by its build script */
class GalleryThumbnail private constructor(
    val image: Bitmap,
    /** The background of the chart, for a card with other proportions */
    val edge: Int,
) {
    companion object {
        /** All pictures would take 250 MB. This is enough for a few screens. */
        private val cache = object : LruCache<String, GalleryThumbnail>(48 shl 20) {
            override fun sizeOf(key: String, value: GalleryThumbnail) = value.image.width * value.image.height * 4
        }
        private val dispatcher = Dispatchers.IO.limitedParallelism(3)

        fun cached(name: String): GalleryThumbnail? = cache[name]

        /** null if there is no picture */
        suspend fun load(name: String): GalleryThumbnail? = cached(name) ?: withContext(dispatcher) {
            val decoded = try {
                GalleryFiles.assets.open("thumbnails/$name.png").use(BitmapFactory::decodeStream)
            } catch (_: IOException) {
                null
            } ?: return@withContext null
            // The first pixel but one is the background, if the chart has no other there.
            val edge = decoded.getPixel(1, 1) or (0xFF shl 24)
            // In the memory of the GPU, so that nothing is copied when it is shown
            val image = decoded.copy(Bitmap.Config.HARDWARE, false) ?: decoded
            GalleryThumbnail(image, edge).also { cache.put(name, it) }
        }
    }
}
