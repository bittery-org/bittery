package com.bittery.mobile.platform

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.os.Build
import java.net.Inet6Address
import java.net.InetAddress
import java.net.UnknownHostException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Whether Android keeps the app away from a Server that is in the network of the person. */
fun interface LocalNetwork {
	suspend fun isClosedFor(address: String): Boolean
}

/** Since Android 17 an app reaches such a Server only if the person allows it. */
class AndroidLocalNetwork(private val context: Context) : LocalNetwork {
	override suspend fun isClosedFor(address: String): Boolean {
		if (Build.VERSION.SDK_INT < Build.VERSION_CODES.CINNAMON_BUN) return false
		val isAllowed = context.checkSelfPermission(Manifest.permission.ACCESS_LOCAL_NETWORK) == PERMISSION_GRANTED
		return !isAllowed && isInLocalNetwork(hostOf(address))
	}
}

/** Endings that no Server in the internet has. */
private val AT_HOME = listOf(".local", ".lan", ".home", ".home.arpa", ".internal", ".fritz.box")

/** The host of an address as somebody types it, with or without what stands around it. */
fun hostOf(address: String): String {
	// Behind the # stands what opens the Server, and nothing of where it is.
	val rest = address.trim().substringBefore('#').substringAfter("://").substringBefore('/').substringAfterLast('@')
	return if (rest.startsWith('[')) rest.drop(1).substringBefore(']') else rest.substringBefore(':')
}

/** Also a name of the internet may lead home, so it is looked up. */
suspend fun isInLocalNetwork(host: String): Boolean =
	withContext(Dispatchers.IO) {
		if (host.isEmpty() || host == "localhost") return@withContext false
		if (AT_HOME.any { host.endsWith(it, ignoreCase = true) }) return@withContext true
		try {
			InetAddress.getAllByName(host).any { it.isSiteLocalAddress || it.isLinkLocalAddress || it.isUniqueLocal }
		} catch (_: UnknownHostException) {
			// Only a router knows a name without a dot.
			'.' !in host && ':' !in host
		}
	}

/** What IPv6 has in place of 192.168. */
private val InetAddress.isUniqueLocal
	get() = this is Inet6Address && address[0].toInt() and 0xfe == 0xfc
