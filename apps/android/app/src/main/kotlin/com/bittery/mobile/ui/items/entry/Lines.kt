package com.bittery.mobile.ui.items.entry

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.OutputTransformation
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.Placeholder
import com.bittery.mobile.ui.components.SecretField
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look

/** For addresses and names of accounts, where a correction is always wrong. */
val exactly = KeyboardOptions(KeyboardCapitalization.None, autoCorrectEnabled = false, keyboardType = KeyboardType.Email)

/** Takes the focus as soon as [part] was added. */
@Composable
fun Modifier.freshIn(form: EntryForm, part: Part): Modifier {
	val focus = remember { FocusRequester() }
	LaunchedEffect(form.fresh == part) {
		if (form.fresh != part) return@LaunchedEffect
		focus.requestFocus()
		form.fresh = null
	}
	return focusRequester(focus)
}

@get:StringRes
private val Line.problem
	get() =
		when (this) {
			Line.CardNumber -> R.string.form_problem_card_number
			Line.CardExpiry -> R.string.form_problem_expiry
			Line.Birthday -> R.string.form_problem_birthday
			Line.CodeKey -> R.string.form_problem_key
			else -> R.string.form_problem_title
		}

@Composable
fun EntryForm.problemOf(line: Line): String? = if (problem == line) stringResource(line.problem) else null

/** One line with a text. */
@Composable
fun TextLine(
	form: EntryForm,
	line: Line,
	modifier: Modifier = Modifier,
	label: String = stringResource(line.label),
	placeholder: String = "",
	hint: String? = null,
	keyboard: KeyboardOptions = KeyboardOptions(KeyboardCapitalization.Words),
	transformation: InputTransformation? = null,
	reading: OutputTransformation? = null,
) {
	Field(
		form.text(line),
		label,
		modifier.freshIn(form, line),
		placeholder,
		hint,
		form.problemOf(line),
		keyboard = keyboard,
		transformation = transformation,
		reading = reading,
	)
}

/** A line that somebody has added and can take away again. */
@Composable
fun Optional(form: EntryForm, line: Line, content: @Composable () -> Unit) {
	if (form.has(line)) Removable(form, line, stringResource(line.label), content = content)
}

/** What goes only goes when the form is saved. Until then somebody can bring it back. */
@Composable
fun Removable(
	form: EntryForm,
	part: Part,
	name: String,
	/** How far the field begins below, when its name stands above it. */
	top: Dp = 4.dp,
	content: @Composable () -> Unit,
) {
	if (part in form.removed) return Gone(name) { form.bringBack(part) }
	Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
		Box(Modifier.weight(1f)) { content() }
		SignButton(R.drawable.lucide_circle_minus, stringResource(R.string.form_remove, name), { form.remove(part) }, Modifier.padding(top = top), look.inkQuiet)
	}
}

/** Stands where something was that goes when the form is saved. */
@Composable
private fun Gone(name: String, onBringBack: () -> Unit) {
	Column {
		Text(name, color = look.inkQuiet, style = Type.small.copy(textDecoration = TextDecoration.LineThrough))
		Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
			Text(stringResource(R.string.form_goes_when_saved), Modifier.weight(1f), look.inkQuiet, style = Type.small)
			Button(stringResource(R.string.form_bring_back), onBringBack)
		}
	}
}

/** For what has no room for its name inside, like tags or several lines. */
@Composable
fun NameAbove(name: String, content: @Composable () -> Unit) {
	Column {
		Text(name, Modifier.padding(top = 4.dp, bottom = 6.dp), look.inkQuiet, style = Type.small)
		content()
	}
}

/** Several lines, like a note. */
@Composable
fun Paragraph(form: EntryForm, line: Line, height: Dp = 86.dp) {
	val label = stringResource(line.label)
	NameAbove(label) {
		Field(
			form.text(line),
			label,
			Modifier.freshIn(form, line),
			keyboard = KeyboardOptions(KeyboardCapitalization.Sentences),
			paragraph = height,
			hasNameInside = false,
		)
	}
}

@Composable
fun OptionalParagraph(form: EntryForm, line: Line) {
	if (form.has(line)) Removable(form, line, stringResource(line.label), top = 34.dp) { Paragraph(form, line) }
}

/** Fields that somebody names themselves. */
@Composable
fun OwnFields(form: EntryForm) {
	val nameOfField = stringResource(R.string.form_field_name)
	for (field in form.fields) {
		val name = field.label.text.toString()
		Removable(form, field, name.ifEmpty { stringResource(R.string.item_value_field) }, top = 32.dp) {
			Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
				BasicTextField(
					field.label,
					Modifier.fillMaxWidth().freshIn(form, field).semantics { contentDescription = nameOfField },
					textStyle = Type.small.copy(color = look.inkQuiet),
					keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences),
					lineLimits = TextFieldLineLimits.SingleLine,
					cursorBrush = SolidColor(look.brand),
					decorator = { inner ->
						Box(Modifier.heightIn(min = 28.dp), Alignment.CenterStart) {
							if (name.isEmpty()) Placeholder(nameOfField, Type.small)
							inner()
						}
					},
				)
				val label = name.ifEmpty { stringResource(R.string.form_field_value) }
				if (field.isSecret) SecretField(field.value, label, startsShown = field !in form.stored, hasNameInside = false)
				else Field(field.value, label, hasNameInside = false)
			}
		}
	}
}
