package com.bittery.mobile.platform

import android.graphics.Bitmap
import android.graphics.BitmapFactory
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
import com.bittery.mobile.ui.components.PictureLook
import com.bittery.mobile.ui.components.lookOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.async

private const val KNOWN_PICTURES = 400

class Picture(val bitmap: Bitmap, val look: PictureLook)

/**
 * The pictures of websites and Vaults, from the person's own Server. They tell which services somebody uses, so they
 * stay in memory: nothing of them is written to this phone.
 */
class Pictures(private val core: CoreClient, private val scope: CoroutineScope) {
	private val pictures = LruCache<String, Deferred<Picture?>>(KNOWN_PICTURES)
	private val loading = Dispatchers.Default.limitedParallelism(4)

	fun ofWebsite(serverUrl: String, host: String) = of("$serverUrl/favicon/${Uri.encode(host)}")

	/** Loads and reads a picture once. `null` means that there is none, and the letter or the sign stays. */
	fun of(address: String): Deferred<Picture?> = synchronized(pictures) { pictures[address] ?: scope.async(loading) { load(address) }.also { pictures.put(address, it) } }

	/** After a Lock nothing here tells any more which websites were in the list. */
	fun forget() = synchronized(pictures) { pictures.evictAll() }

	private suspend fun load(address: String): Picture? {
		val bytes = core.picture(address) ?: return null
		val bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: return null
		return lookOf(bitmap)?.let { Picture(bitmap, it) }
	}
}

val LocalPictures = staticCompositionLocalOf<Pictures> { error("Outside of the app") }

/** What is known already is there at once, so that a row that comes back does not blink. */
@OptIn(ExperimentalCoroutinesApi::class)
@Composable
fun Deferred<Picture?>?.loaded(): Picture? {
	var picture by remember(this) { mutableStateOf(this?.takeIf { it.isCompleted && !it.isCancelled }?.getCompleted()) }
	LaunchedEffect(this) { picture = this@loaded?.await() }
	return picture
}
