package com.bittery.mobile.autofill

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.graphics.drawable.Icon
import android.service.autofill.Dataset
import android.service.autofill.FillResponse
import android.service.autofill.InlinePresentation
import android.service.autofill.SaveInfo
import android.view.View
import android.view.autofill.AutofillId
import android.view.autofill.AutofillValue
import android.view.inputmethod.InlineSuggestionsRequest
import android.widget.RemoteViews
import androidx.annotation.DrawableRes
import androidx.autofill.inline.UiVersions
import androidx.autofill.inline.v1.InlineSuggestionUi
import com.bittery.mobile.MainActivity
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.LoginForPage

/** More of them are found faster in Bittery. */
private const val MOST_LINES = 5

/** What Android shows below a field and in the keyboard. No line has a value: each one asks Core when it is touched. */
@Suppress("DEPRECATION") // The way before Android 13 works on every version, so it is the only one here.
class Suggestions(private val context: Context, private val screen: Screen, private val fields: List<Pair<AutofillId, FieldUse>>, private val keyboard: InlineSuggestionsRequest?) {
	private val forLogin = fields.filter { it.second != FieldUse.NewPassword && it.second != FieldUse.NewUserName }
	private val forNew = fields.filter { it.second == FieldUse.NewPassword }
	private var shown = 0

	/**
	 * It says nothing about whether there is a login. The page behind it hands over the one that somebody chooses. A
	 * list for Android would go through the hands of the other app.
	 */
	fun locked(save: SaveInfo?): FillResponse =
		FillResponse.Builder()
			.addDataset(dataset(FillTask.Choose, fields.filter { it.second != FieldUse.NewUserName }, context.getString(R.string.mobile_fill_unlock), null, R.drawable.lucide_lock))
			.apply { save?.let(::setSaveInfo) }
			.build()

	/** [accountId] keeps a new password. */
	fun open(logins: List<LoginForPage>, accountId: String?, save: SaveInfo?): FillResponse? {
		if (forLogin.isEmpty() && (forNew.isEmpty() || accountId == null)) return null
		val response = FillResponse.Builder()
		if (forLogin.isNotEmpty()) {
			// Without encryption somebody has to see that first.
			for (login in logins.filter { !it.losesEncryption }.take(MOST_LINES))
				response.addDataset(
					dataset(FillTask.Fill(login.chosen), forLogin, login.title.ifEmpty { context.getString(R.string.untitled) }, login.userName.ifEmpty { login.vaultName }, R.drawable.lucide_key_round),
				)
			response.addDataset(dataset(FillTask.Choose, forLogin, context.getString(R.string.mobile_fill_choose), null, R.drawable.lucide_search))
		}
		if (forNew.isNotEmpty() && accountId != null)
			response.addDataset(dataset(FillTask.NewPassword(accountId), forNew, context.getString(R.string.list_strong), null, R.drawable.lucide_key_round))
		save?.let(response::setSaveInfo)
		return response.build()
	}

	private fun dataset(task: FillTask, fields: List<Pair<AutofillId, FieldUse>>, title: String, note: String?, @DrawableRes sign: Int): Dataset {
		val dataset = Dataset.Builder(line(title, note, sign))
		inline(title, note, sign)?.let(dataset::setInlinePresentation)
		dataset.setAuthentication(context.pendingFill(FillOrder(screen, fields, task)).intentSender)
		for ((id) in fields) dataset.setValue(id, null)
		return dataset.build()
	}

	private fun line(title: String, note: String?, @DrawableRes sign: Int) = context.fillLine(title, note, sign)

	/** The keyboard gives it a place, and Android draws it there. */
	@SuppressLint("RestrictedApi")
	private fun inline(title: String, note: String?, @DrawableRes sign: Int): InlinePresentation? {
		val request = keyboard ?: return null
		if (shown >= request.maxSuggestionCount) return null
		val spec = request.inlinePresentationSpecs.let { it.getOrNull(shown) ?: it.last() }
		if (UiVersions.INLINE_UI_VERSION_1 !in UiVersions.getVersions(spec.style)) return null
		shown++
		// A long press says whose it is.
		val about = PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
		val content = InlineSuggestionUi.newContentBuilder(about).setTitle(title).setStartIcon(Icon.createWithResource(context, sign))
		note?.let(content::setSubtitle)
		return InlinePresentation(content.build().slice, spec, false)
	}
}

private fun Context.fillLine(title: String, note: String?, @DrawableRes sign: Int) =
	RemoteViews(packageName, R.layout.fill_line).apply {
		setImageViewResource(R.id.sign, sign)
		setTextViewText(R.id.title, title)
		setTextViewText(R.id.note, note)
		setViewVisibility(R.id.note, if (note == null) View.GONE else View.VISIBLE)
	}

/** What goes into the fields now. Android gets it only after the choice. */
@Suppress("DEPRECATION")
fun Context.filled(fields: List<Pair<AutofillId, FieldUse>>, values: Map<FieldUse, String>): Dataset? {
	val known = fields.filter { it.second in values }
	if (known.isEmpty()) return null
	val dataset = Dataset.Builder(fillLine(getString(R.string.mobile_app_name), null, R.drawable.lucide_key_round))
	for ((id, use) in known) dataset.setValue(id, AutofillValue.forText(values[use]))
	return dataset.build()
}

/** Android asks after the page is gone whether to save what somebody typed. */
fun saveInfo(fields: List<Pair<AutofillId, FieldUse>>): SaveInfo? {
	val passwords = fields.filter { it.second == FieldUse.Password || it.second == FieldUse.NewPassword }.map { it.first }
	val userNames = fields.filter { it.second == FieldUse.UserName || it.second == FieldUse.NewUserName }.map { it.first }
	return when {
		passwords.isNotEmpty() ->
			SaveInfo.Builder(SaveInfo.SAVE_DATA_TYPE_PASSWORD or if (userNames.isEmpty()) 0 else SaveInfo.SAVE_DATA_TYPE_USERNAME, passwords.toTypedArray())
				.apply { if (userNames.isNotEmpty()) setOptionalIds(userNames.toTypedArray()) }
				.build()
		// The password comes on the next page.
		userNames.isNotEmpty() -> SaveInfo.Builder(SaveInfo.SAVE_DATA_TYPE_USERNAME, userNames.toTypedArray()).setFlags(SaveInfo.FLAG_DELAY_SAVE).build()
		else -> null
	}
}
