package com.bittery.mobile.platform

import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.net.Uri
import android.util.LruCache
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.ui.components.PictureLook
import com.bittery.mobile.ui.components.lookOf
import java.nio.ByteBuffer
import kotlin.math.max
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.async

private const val KNOWN_PICTURES = 400

/** Larger than any place that shows one. */
private const val LONGEST_SIDE = 256

/** No sign of a website is as large as this, but a few bytes can say that they are. */
private const val TOO_LARGE = 8192

class Picture(val bitmap: Bitmap, val look: PictureLook)

/** Somebody else has made it. Whatever cannot be drawn is no picture. */
fun readPicture(bytes: ByteArray): Picture? =
	try {
		val bitmap =
			ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(bytes))) { decoder, info, _ ->
				val longest = max(info.size.width, info.size.height)
				require(longest <= TOO_LARGE)
				decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
				if (longest > LONGEST_SIDE) decoder.setTargetSize((info.size.width * LONGEST_SIDE / longest).coerceAtLeast(1), (info.size.height * LONGEST_SIDE / longest).coerceAtLeast(1))
			}
		lookOf(bitmap)?.let { Picture(bitmap, it) }
	} catch (_: Exception) {
		null
	} catch (_: OutOfMemoryError) {
		null
	}

/**
 * The pictures of websites and Vaults, from the person's own Server. They tell which services somebody uses, so they
 * stay in memory: nothing of them is written to this phone.
 */
class Pictures(private val core: CoreClient, private val scope: CoroutineScope) {
	private val pictures = LruCache<String, Deferred<Picture?>>(KNOWN_PICTURES)
	private val loading = Dispatchers.Default.limitedParallelism(4)

	/** [server] is [AccountStatus.iconServer]. Without one nobody is asked, whatever page it is. */
	fun ofWebsite(server: String?, host: String) = server?.let { of("$it/favicon/${Uri.encode(host)}") }

	/** Loads and reads a picture once. `null` means that there is none, and the letter or the sign stays. */
	fun of(address: String): Deferred<Picture?> = synchronized(pictures) { pictures[address] ?: scope.async(loading) { load(address) }.also { pictures.put(address, it) } }

	/** After a Lock nothing here tells any more which websites were in the list. */
	fun forget() = synchronized(pictures) { pictures.evictAll() }

	private suspend fun load(address: String): Picture? = core.picture(address)?.let(::readPicture)
}

/** The Server that has the pictures of websites, or nothing if the person does not want them on this phone. */
val AccountStatus.iconServer get() = displayIdentity?.serverUrl?.takeUnless { hidesWebsiteIcons }

/** [iconServer] of the Account that is open. */
val LocalIconServer = staticCompositionLocalOf<String?> { null }

val LocalPictures = staticCompositionLocalOf<Pictures> { error("Outside of the app") }

/** What is known already is there at once, so that a row that comes back does not blink. */
@OptIn(ExperimentalCoroutinesApi::class)
@Composable
fun Deferred<Picture?>?.loaded(): Picture? {
	var picture by remember(this) { mutableStateOf(this?.takeIf { it.isCompleted && !it.isCancelled }?.getCompleted()) }
	LaunchedEffect(this) { picture = this@loaded?.await() }
	return picture
}
