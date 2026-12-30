// The images that options name by URL. The same as Sources/ECharts/ImageLoading.swift.
//
// The core asks for the size of an image when it lays out or paints an element that has one. An image that is not here
// yet is loaded, and `Native.imageLoaded` tells the core when it arrives: the element is painted then, and the chart is
// laid out again if its layout depends on the size.

package io.github.andy_sheng.echarts

import android.Manifest
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Base64
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit

/**
 * The images of all charts, by their source: what an option has as `image`, or after `image://` in a symbol.
 *
 * `data:` URLs, files (a path, `file:`, or `file:///android_asset/` for the assets of the app), `content:`,
 * `android.resource:` and `http(s):` URLs load by themselves. An image of a server needs the permission
 * `android.permission.INTERNET` in the manifest of the app; this library does not add it. Set [loader] for anything else,
 * or to use the loader and the cache of your app. Call everything here on the main thread.
 */
object EChartsImages {

    /**
     * Loads the image of a source and calls the function once, on any thread, with null if there is none. It is called on
     * the main thread and must not block it. [load] is the default.
     *
     *     EChartsImages.loader = { source, done ->
     *         if (source.startsWith("icon:")) done(icons[source]) else EChartsImages.load(source, done)
     *     }
     */
    var loader: (source: String, done: (Bitmap?) -> Unit) -> Unit = ::load

    /** How many bytes of pixels are kept for charts that will ask again. A chart keeps the images that it shows itself. */
    var cacheLimit: Long = Runtime.getRuntime().maxMemory() / 8
        set(value) {
            field = value
            trim()
        }

    /** Gives the image of a source, for example before a chart asks for it. Charts that wait for it are painted again. */
    fun put(source: String, bitmap: Bitmap) {
        store(source, bitmap)
        Native.imageLoaded(source)
    }

    /** Forgets all images, and which ones could not be loaded. Charts keep the ones that they show. */
    fun removeAll() {
        cache.clear()
        failures.clear()
    }

    /** The default [loader]. A message says why an image could not be loaded. */
    fun load(source: String, done: (Bitmap?) -> Unit) {
        val isRemote = source.startsWith("http:", ignoreCase = true) || source.startsWith("https:", ignoreCase = true)
        if (isRemote && context?.checkSelfPermission(Manifest.permission.INTERNET) == PackageManager.PERMISSION_DENIED) {
            // (One message for all of them)
            fail("", "Images from a server need <uses-permission android:name=\"android.permission.INTERNET\" /> in the " +
                "manifest of the app, or a loader of its own in EChartsImages.loader. The first one is ${name(source)}")
            return done(null)
        }
        workers.execute {
            val bitmap = try {
                decode(if (isRemote) download(source) else read(source)) ?: throw IOException("the format is unknown")
            } catch (e: Exception) {
                fail(source, "The image ${name(source)} could not be loaded: ${e.message ?: e}")
                null
            } catch (e: OutOfMemoryError) {
                fail(source, "The image ${name(source)} is too large for the memory")
                null
            }
            done(bitmap)
        }
    }

    private fun name(source: String) = if (source.length > 100) source.take(100) + "…" else source

    // ------------------------------------------------------------------ Loading, beside the main thread

    private val workers = ThreadPoolExecutor(4, 4, 10, TimeUnit.SECONDS, LinkedBlockingQueue()) { work ->
        Thread(work, "ECharts images").apply { isDaemon = true }
    }.apply { allowCoreThreadTimeOut(true) }

    private fun download(source: String): ByteArray {
        var url = URL(source)
        repeat(5) {
            val connection = url.openConnection() as HttpURLConnection
            connection.connectTimeout = 15_000
            connection.readTimeout = 15_000
            try {
                val status = connection.responseCode
                val location = connection.getHeaderField("Location")
                if (status in 300..399 && location != null) {
                    // (`HttpURLConnection` does not go from http to https by itself.)
                    url = URL(url, location)
                    return@repeat
                }
                if (status !in 200..299) throw IOException("the server answered with the status $status")
                return connection.inputStream.use { it.readBytes() }
            } finally {
                connection.disconnect()
            }
        }
        throw IOException("the server redirects too often")
    }

    private const val ASSETS = "file:///android_asset/"

    private fun read(source: String): ByteArray {
        if (source.startsWith("data:")) return bytesOfDataUrl(source) ?: throw IOException("the data URL is malformed")
        if (source.startsWith("/")) return File(source).readBytes()
        val context = context ?: throw IOException("there is no context")
        val stream = when {
            source.startsWith(ASSETS) -> context.assets.open(Uri.decode(source.removePrefix(ASSETS)))
            else -> context.contentResolver.openInputStream(Uri.parse(source))
        }
        return (stream ?: throw FileNotFoundException(source)).use { it.readBytes() }
    }

    /** `data:[<mime>][;base64],<payload>` */
    private fun bytesOfDataUrl(source: String): ByteArray? {
        val comma = source.indexOf(',')
        if (comma < 0) return null
        val payload = source.substring(comma + 1)
        if (!source.regionMatches(comma - 7, ";base64", 0, 7)) return Uri.decode(payload).toByteArray()
        return try {
            Base64.decode(payload, Base64.DEFAULT)
        } catch (_: IllegalArgumentException) {
            null
        }
    }

    // TODO: the orientation of a photo (EXIF) is not applied, which browsers do.
    private fun decode(bytes: ByteArray): Bitmap? = BitmapFactory.decodeByteArray(bytes, 0, bytes.size)

    // ------------------------------------------------------------------ For the charts

    private class Entry(val bitmap: Bitmap, var used: Long)

    private val cache = HashMap<String, Entry>()
    private val loading = HashSet<String>()

    /** When a source could not be loaded */
    private val failures = HashMap<String, Long>()

    /** The sources whose failure is known to the developer */
    private val logged = HashSet<String>()

    private val main = Handler(Looper.getMainLooper())

    /** The context of the app; a test replaces it. */
    internal var context: Context? = null

    /** The first chart that has a context gives it. */
    internal fun attach(context: Context) {
        if (this.context != null) return
        this.context = (context.applicationContext ?: context).also { it.registerComponentCallbacks(memory) }
    }

    /** The time in milliseconds; a test replaces it. */
    internal var now: () -> Long = SystemClock::uptimeMillis

    /** A chart that needs the image asks again, for example when it is painted. It is loaded again after this time. */
    private const val RETRY_AFTER = 30_000L

    /** The image, or null if it is not here. Then it is loaded, and the core is told when it arrives. */
    internal fun image(source: String): Bitmap? {
        cache[source]?.let {
            it.used = now()
            return it.bitmap
        }
        if (source in loading) return null
        failures[source]?.let { if (now() - it < RETRY_AFTER) return null }
        smallImage(source)?.let {
            store(source, it)
            return it
        }

        loading.add(source)
        // A loader that has the image at once calls back before it returns.
        var returned = false
        var bitmap: Bitmap? = null
        loader(source) { loaded ->
            onMain {
                if (!loading.remove(source)) return@onMain
                if (loaded == null) {
                    failures[source] = now()
                    return@onMain
                }
                store(source, loaded)
                if (returned) Native.imageLoaded(source) else bitmap = cache[source]?.bitmap
            }
        }
        returned = true
        return bitmap
    }

    /** An icon in the option itself is decoded at once, so that the first frame has it. */
    private fun smallImage(source: String): Bitmap? {
        if (source.length > 64 shl 10 || !source.startsWith("data:")) return null
        val bytes = bytesOfDataUrl(source) ?: return null
        val about = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, about)
        return if (about.outWidth > 0 && about.outWidth * about.outHeight.toLong() <= 512 * 512) decode(bytes) else null
    }

    private fun store(source: String, bitmap: Bitmap) {
        loading.remove(source)
        failures.remove(source)
        // The canvas of a chart is a bitmap, and pixels that only the GPU has cannot be drawn there.
        val readable = if (bitmap.config == Bitmap.Config.HARDWARE) bitmap.copy(Bitmap.Config.ARGB_8888, false) else bitmap
        cache[source] = Entry(readable, now())
        trim()
    }

    /** Removes what was not used for the longest time. An image that has just arrived stays: the core knows its size, and
     * the next frame needs it. */
    private fun trim(limit: Long = cacheLimit) {
        var bytes = cache.values.sumOf { it.bitmap.allocationByteCount.toLong() }
        if (bytes <= limit) return
        for ((source, entry) in cache.entries.sortedBy { it.value.used }.map { it.key to it.value }) {
            if (bytes <= limit || now() - entry.used < 2000) return
            cache.remove(source)
            bytes -= entry.bitmap.allocationByteCount
        }
    }

    private val memory = object : ComponentCallbacks2 {
        override fun onTrimMemory(level: Int) {
            if (level >= ComponentCallbacks2.TRIM_MEMORY_BACKGROUND) trim(0)
        }

        override fun onConfigurationChanged(configuration: Configuration) {}

        @Deprecated("Android calls it on old versions.")
        override fun onLowMemory() = trim(0)
    }

    private fun fail(source: String, message: String) = onMain {
        if (logged.add(source)) EChartsPlatform.log(message)
    }

    private fun onMain(work: () -> Unit) {
        if (Looper.myLooper() == Looper.getMainLooper()) work() else main.post(work)
    }
}
