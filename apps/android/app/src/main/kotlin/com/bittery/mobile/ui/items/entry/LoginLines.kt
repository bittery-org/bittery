package com.bittery.mobile.ui.items.entry

import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.TotpAlgorithm
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.Link
import com.bittery.mobile.ui.components.NameAbove
import com.bittery.mobile.ui.components.NumberSlider
import com.bittery.mobile.ui.components.SecretField
import com.bittery.mobile.ui.components.Segmented
import com.bittery.mobile.ui.items.address
import com.bittery.mobile.ui.kit.CodeScanner
import com.bittery.mobile.ui.kit.Scanned
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import kotlinx.coroutines.flow.map

private val asAddress = KeyboardOptions(KeyboardCapitalization.None, autoCorrectEnabled = false, keyboardType = KeyboardType.Uri)

/** What a website asks for, in its order. */
@Composable
fun LoginLines(form: EntryForm, model: EntryViewModel) {
	TextLine(form, Line.Website, placeholder = "netflix.com", keyboard = asAddress)
	for (website in form.websites) {
		val label = stringResource(R.string.form_another_website)
		Removable(form, website, label) { Field(website.address, label, Modifier.freshIn(form, website), keyboard = asAddress) }
	}
	Username(form, model)
	PasswordLine(form, model.maker, model.isNew)
	if (form.has(Line.CodeKey))
		Removable(form, Line.CodeKey, stringResource(Line.CodeKey.label)) { CodeKey(form, model, stringResource(Line.CodeKey.label)) }
	if (form.hasCode) CodeKind(form)
	val passkey = stringResource(R.string.item_value_passkey)
	for (known in form.passkeys)
		Removable(form, known, "$passkey ${known.website}", top = 24.dp) {
			NameAbove(passkey) {
				FlowRow(Modifier.padding(start = 16.dp).heightIn(min = 40.dp), Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
					Text(known.website)
					Text(known.userName, color = look.inkQuiet, style = Type.small)
				}
			}
		}
}

/** Below a new one stand the addresses that somebody uses most, one tap away. */
@Composable
private fun Username(form: EntryForm, model: EntryViewModel) {
	Column {
		TextLine(form, Line.Username, placeholder = if (model.isNew) stringResource(R.string.form_or_email) else "", keyboard = exactly)
		if (model.usernames.isNotEmpty())
			Links {
				for (username in model.usernames) Link(username, { form.text(Line.Username).setTextAndPlaceCursorAtEnd(username) })
			}
	}
}

/** Small things that somebody can do, below a field. */
@Composable
fun Links(content: @Composable () -> Unit) {
	FlowRow(Modifier.padding(start = 16.dp, end = 16.dp), Arrangement.spacedBy(14.dp), itemVerticalAlignment = Alignment.CenterVertically) { content() }
}

/** One-time codes without a login. */
@Composable
fun CodeLines(form: EntryForm, model: EntryViewModel) {
	CodeKey(form, model, stringResource(R.string.form_key))
	TextLine(form, Line.CodeAccount, placeholder = stringResource(R.string.form_or_email), keyboard = exactly)
	Optional(form, Line.CodeIssuer) { TextLine(form, Line.CodeIssuer) }
	CodeKind(form)
}

/**
 * The key for one-time codes. A link for an authenticator can be pasted here too, and a camera reads the
 * code that a website shows. Both fill in everything they know.
 */
@Composable
private fun CodeKey(form: EntryForm, model: EntryViewModel, label: String) {
	val modifier = Modifier.freshIn(form, Line.CodeKey)
	if (Line.CodeKey in form.stored)
		return SecretField(form.text(Line.CodeKey), label, modifier, error = form.problemOf(Line.CodeKey), reading = asKey)
	var isScanning by remember { mutableStateOf(false) }
	Column {
		Field(
			form.text(Line.CodeKey),
			label,
			modifier,
			error = form.problemOf(Line.CodeKey),
			keyboard = KeyboardOptions(KeyboardCapitalization.Characters, autoCorrectEnabled = false, keyboardType = KeyboardType.Password),
			writing = Type.secret,
			reading = asKey,
		)
		if (form.problem != Line.CodeKey)
			Text(stringResource(R.string.form_key_hint), Modifier.padding(start = 16.dp, top = 6.dp, end = 16.dp), look.inkQuiet, style = Type.tiny)
		if (form.text(Line.CodeKey).text.isEmpty()) Links { Link(stringResource(R.string.mobile_scan_key), { isScanning = true }) }
	}
	if (isScanning)
		CodeScanner(
			Scanned.CodeKey,
			onRead = { code -> model.readLink(code).also { if (it) isScanning = false } },
			onLeave = { isScanning = false },
		)
}

private val LENGTHS = listOf(6, 7, 8)
private val SECONDS = 15..120

/** For the few services whose codes are not like all the others. */
@Composable
private fun CodeKind(form: EntryForm) {
	val name = stringResource(R.string.form_code_kind)
	Optional(form, Line.CodeSettings) {
		NameAbove(name) {
			Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
				val code = form.code
				Segmented(LENGTHS.map { it to stringResource(R.string.form_code_digits, it) }, code.digits, { form.code = code.copy(digits = it) })
				Segmented(TotpAlgorithm.entries.map { it to it.name.uppercase() }, code.algorithm, { form.code = code.copy(algorithm = it) })
				val period = stringResource(R.string.form_code_period)
				Text("$period: ${code.period}", color = look.inkSoft, style = Type.small)
				NumberSlider(code.period.toInt(), SECONDS, { form.code = code.copy(period = it.toLong()) }, period, code.period.toString())
			}
		}
	}
}
