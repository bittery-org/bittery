package com.bittery.mobile.autofill

import android.content.Context
import android.content.pm.PackageManager
import android.content.pm.PackageManager.NameNotFoundException
import android.content.pm.SigningInfo
import android.text.TextUtils
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.PhoneApp
import java.net.URI
import java.security.MessageDigest
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** Who wants a login. Android says it, never the page or the app itself. */
@Serializable
sealed interface Asking {
	/** A page in a browser that is on the list. [address] is its scheme and host. */
	@Serializable
	data class Website(val address: String) : Asking

	/** Every other app, also a browser that nobody knows. Without certificates nobody can tell it from another one. */
	@Serializable
	data class App(val app: PhoneApp, val label: String) : Asking

	/**
	 * A page whose [address] nobody vouches for: in an app that is no browser of the list, or in a browser that does
	 * not say whose field it is. Nothing belongs to it, not even what belongs to the app that shows it.
	 */
	@Serializable
	data class Page(val address: String?, val packageName: String, val label: String) : Asking
}

/** What Android has said about a screen: which app it is, and the address if that shows a page. */
@Serializable
data class Screen(
	val packageName: String,
	val address: String?,
	/** The field has said the address itself. That of the page around it can be another one, as with a frame. */
	val isOwnAddress: Boolean = false,
)

/**
 * Browsers write other letters as `xn--…`, so nobody can take one for another. Empty for every other name, and for what
 * is no address of a website at all: then it is a page all the same, and one without an address. Bittery does not write
 * it that way itself, because the rules for it have changed, and `faß.example` would become somebody else's website.
 */
fun addressOf(scheme: String?, domain: String): String {
	val address = "${scheme ?: "http"}://${domain.lowercase()}"
	return if (HOST.matches(domain) && scheme in WEB && readOr(null) { URI(address) } != null) address else ""
}

private val WEB = listOf(null, "http", "https")

private val HOST = Regex("""[A-Za-z0-9_-]+(\.[A-Za-z0-9_-]+)*\.?|\[[0-9A-Fa-f:.]+]""")

/** The browsers whose word about the open page counts: the name of the package, and the certificates of each. */
fun browsersIn(list: String): Map<String, Set<String>> =
	Json.parseToJsonElement(list).jsonObject.getValue("apps").jsonArray.associate { app ->
		val info = app.jsonObject.getValue("info").jsonObject
		val certificates = info.getValue("signatures").jsonArray.map { it.jsonObject.getValue("cert_fingerprint_sha256").jsonPrimitive.content }
		info.getValue("package_name").jsonPrimitive.content to certificates.map { it.replace(":", "").lowercase() }.toSet()
	}

fun askingOf(app: PhoneApp, label: String, screen: Screen, browsers: Map<String, Set<String>>): Asking {
	val known = browsers[app.packageName].orEmpty()
	val isBrowser = app.certificates.any(known::contains)
	val address = screen.address
	return when {
		isBrowser && !address.isNullOrEmpty() && screen.isOwnAddress -> Asking.Website(address)
		// A browser is never an app that a login belongs to. What it shows is somebody else's.
		isBrowser || address != null -> Asking.Page(address?.ifEmpty { null }, app.packageName, label)
		else -> Asking.App(app, label)
	}
}

private const val LONGEST_LABEL = 200
private const val WIDEST_LABEL = 400f

/** Looks at the apps of this phone. */
class Callers(private val context: Context) {
	private val packages = context.packageManager

	/** For the passkeys, AndroidX reads the same list. */
	val browserList by lazy { context.resources.openRawResource(R.raw.browsers).bufferedReader().use { it.readText() } }
	private val browsers by lazy { browsersIn(browserList) }

	/**
	 * Android shows Bittery the browsers, and another app only after it has opened a page of Bittery. Until then
	 * there is no certificate, and so nothing belongs to it.
	 */
	fun asking(screen: Screen): Asking = askingOf(appOf(screen.packageName), labelOf(screen.packageName), screen, browsers)

	private fun appOf(packageName: String) = PhoneApp(certificates = certificatesOf(packageName), packageName = packageName)

	private fun certificatesOf(packageName: String): List<String> {
		// This one may not see every app.
		val signing =
			try {
				packages.getPackageInfo(packageName, PackageManager.GET_SIGNING_CERTIFICATES).signingInfo
			} catch (_: NameNotFoundException) {
				null
			}
		return signing?.let(::certificatesOf).orEmpty()
	}

	/** The one of today first. Nothing when several have signed it together. */
	fun certificatesOf(signing: SigningInfo): List<String> {
		if (signing.hasMultipleSigners()) return emptyList()
		return listOf(signing.apkContentsSigners, signing.signingCertificateHistory).flatMap { it.orEmpty().toList() }.map { sha256(it.toByteArray()) }.distinct()
	}

	private fun labelOf(packageName: String) =
		try {
			// An app writes its own name, and it could be a whole page of text.
			TextUtils.makeSafeForPresentation(packages.getApplicationInfo(packageName, 0).loadLabel(packages).toString(), LONGEST_LABEL, WIDEST_LABEL, TextUtils.SAFE_STRING_FLAG_TRIM or TextUtils.SAFE_STRING_FLAG_FIRST_LINE).toString().ifEmpty { packageName }
		} catch (_: NameNotFoundException) {
			packageName
		}
}

@OptIn(ExperimentalStdlibApi::class)
fun sha256(bytes: ByteArray) = MessageDigest.getInstance("SHA-256").digest(bytes).toHexString()
