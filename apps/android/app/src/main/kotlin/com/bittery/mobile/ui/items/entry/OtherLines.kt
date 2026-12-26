package com.bittery.mobile.ui.items.entry

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.AppWords
import com.bittery.mobile.ui.components.Choice
import com.bittery.mobile.ui.components.ChoiceSheet
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.NameAbove
import com.bittery.mobile.ui.components.Placeholder
import com.bittery.mobile.ui.components.SecretField
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.items.phoneLabel
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface

private val asDigits = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.NumberPassword)

@Composable
fun CardLines(form: EntryForm) {
	TextLine(form, Line.CardNumber, keyboard = asDigits, transformation = OnlyDigits(19), reading = asCardNumber)
	// With large text three of them have no room beside each other.
	val inOneLine = if (LocalDensity.current.fontScale > 1.3f) 1 else 3
	FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(10.dp), maxItemsInEachRow = inOneLine) {
		TextLine(
			form,
			Line.CardExpiry,
			Modifier.weight(1f),
			placeholder = stringResource(R.string.form_expiry_ask),
			keyboard = asDigits,
			transformation = OnlyDigits(4),
			reading = asExpiry,
		)
		CodeOnCard(form, Line.Cvv, longest = 4, Modifier.weight(1f))
		CodeOnCard(form, Line.Pin, longest = 6, Modifier.weight(1f))
	}
	TextLine(form, Line.CardHolder)
	OptionalParagraph(form, Line.BillingAddress)
}

@Composable
private fun CodeOnCard(form: EntryForm, line: Line, longest: Int, modifier: Modifier) {
	val label = stringResource(line.label)
	if (line !in form.stored) TextLine(form, line, modifier, keyboard = asDigits, transformation = OnlyDigits(longest))
	else SecretField(form.text(line), label, modifier, keyboard = KeyboardType.NumberPassword, transformation = OnlyDigits(longest))
}

/** Who somebody is, in the order in which a form asks for it. */
@Composable
fun IdentityLines(form: EntryForm, dates: DateWriting) {
	Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
		TextLine(form, Line.FirstName, Modifier.weight(1f))
		TextLine(form, Line.LastName, Modifier.weight(1f))
	}
	Optional(form, Line.MiddleName) { TextLine(form, Line.MiddleName) }
	form.addresses.forEachIndexed { index, address ->
		val name = stringResource(if (index == 0) R.string.item_step_postal_address else R.string.item_value_another_address)
		val lines = @Composable { NameAbove(name) { AddressLines(form, address) } }
		if (index == 0) lines() else Removable(form, address, name, top = 34.dp, content = lines)
	}
	Optional(form, Line.Birthday) {
		TextLine(
			form,
			Line.Birthday,
			placeholder = stringResource(R.string.form_birthday_ask),
			keyboard = asDigits,
			transformation = OnlyDigits(8),
			reading = dates.asDate,
		)
	}
	for (phone in form.phones) PhoneLine(form, phone)
	Optional(form, Line.Email) { TextLine(form, Line.Email, keyboard = exactly) }
	for (line in listOf(Line.IdCard, Line.Passport, Line.License, Line.SocialSecurity))
		Optional(form, line) {
			SecretField(form.text(line), stringResource(line.label), Modifier.freshIn(form, line), startsShown = line !in form.stored)
		}
}

/** An address looks like one field and keeps its parts, because a website asks for them one by one. */
@Composable
private fun AddressLines(form: EntryForm, address: PostalAddress) {
	Column(Modifier.surface(Shapes.inner, look.well, look.shadowWell)) {
		AddressPart(address.street, stringResource(R.string.form_street), Modifier.fillMaxWidth().freshIn(form, address))
		Between()
		Row {
			AddressPart(address.zip, stringResource(R.string.form_zip), Modifier.weight(0.42f))
			AddressPart(address.city, stringResource(R.string.form_city), Modifier.weight(1f))
		}
		if (address.hasState) {
			Between()
			AddressPart(address.state, stringResource(R.string.form_state), Modifier.fillMaxWidth())
		}
		Between()
		AddressPart(address.country, stringResource(R.string.form_country), Modifier.fillMaxWidth())
	}
}

@Composable
private fun Between() = Box(Modifier.padding(horizontal = 16.dp).fillMaxWidth().height(1.dp).background(look.line))

@Composable
private fun AddressPart(state: TextFieldState, label: String, modifier: Modifier) {
	BasicTextField(
		state,
		modifier.semantics { contentDescription = label },
		textStyle = Type.row.copy(color = look.ink),
		keyboardOptions = KeyboardOptions(KeyboardCapitalization.Words),
		lineLimits = TextFieldLineLimits.SingleLine,
		cursorBrush = SolidColor(look.brand),
		decorator = { inner ->
			Box(Modifier.heightIn(min = 44.dp).padding(horizontal = 16.dp), Alignment.CenterStart) {
				if (state.text.isEmpty()) Placeholder(label, Type.row)
				inner()
			}
		},
	)
}

private val PHONE_KINDS = listOf("Mobile", "Home", "Work", "Other")

@Composable
private fun PhoneLine(form: EntryForm, phone: Phone) {
	val label = stringResource(R.string.item_value_phone)
	val words = LocalResources.current
	val kind = phoneLabel(phone.kind, AppWords(words))
	var isChoosing by remember { mutableStateOf(false) }
	val name = stringResource(R.string.form_phone_kind, kind)
	Removable(form, phone, label) {
		Field(
			phone.number,
			label,
			Modifier.freshIn(form, phone),
			keyboard = KeyboardOptions(keyboardType = KeyboardType.Phone),
			trailing = {
				Row(
					Modifier.clip(Shapes.inner)
						.clickable(role = Role.Button) { isChoosing = true }
						.clearAndSetSemantics { contentDescription = name }
						.heightIn(min = 48.dp)
						.padding(horizontal = 14.dp),
					Arrangement.spacedBy(6.dp),
					Alignment.CenterVertically,
				) {
					Text(kind, color = look.inkSoft, style = Type.small)
					Sign(R.drawable.lucide_chevron_down, size = 14.dp, tint = look.inkQuiet)
				}
			},
		)
	}
	if (isChoosing)
		ChoiceSheet(
			label,
			(listOf(phone.kind) + PHONE_KINDS).distinct().sortedBy(PHONE_KINDS::indexOf).map { Choice(it, phoneLabel(it, AppWords(words))) },
			phone.kind,
			{ phone.kind = it },
			onLeave = { isChoosing = false },
		)
}
