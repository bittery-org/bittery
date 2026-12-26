package com.bittery.mobile.ui.components

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicSecureTextField
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.OutputTransformation
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsPropertyReceiver
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.editableText
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.theme.Layer
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface

/**
 * One line to write in, with its name inside. A secret one belongs to a ViewModel: `rememberTextFieldState`
 * would write what stands in it into the saved state of the app.
 */
@Composable
fun Field(
	state: TextFieldState,
	label: String,
	modifier: Modifier = Modifier,
	placeholder: String = "",
	hint: String? = null,
	/** Stands in place of the hint. Whoever checks takes it away as soon as somebody writes. */
	error: String? = null,
	isSecret: Boolean = false,
	isEnabled: Boolean = true,
	keyboard: KeyboardOptions = KeyboardOptions.Default,
	writing: TextStyle = Type.row,
	/** Puts what somebody writes into its form. */
	transformation: InputTransformation? = null,
	/** How it is read, when that is not how it is stored. */
	reading: OutputTransformation? = null,
	/** The least height of several lines. One line without it. */
	paragraph: Dp? = null,
	/** For a name that stands above the field. TalkBack still hears it. */
	hasNameInside: Boolean = true,
	/** At the end of the line, like the eye of a secret. */
	trailing: (@Composable () -> Unit)? = null,
	onDone: KeyboardActionHandler? = null,
) {
	val interactions = remember { MutableInteractionSource() }
	val isFocused by interactions.collectIsFocusedAsState()
	val look = look
	val edge = if (error != null) look.dangerInk else look.brand
	val layers =
		if (error != null || isFocused) listOf(Layer(true, 0.dp, 0.dp, 0.dp, 1.5.dp, edge)) else look.shadowWell
	val inked = writing.copy(color = look.ink)
	val decorated: @Composable (@Composable () -> Unit) -> Unit = { inner ->
		Row(verticalAlignment = if (paragraph == null) Alignment.CenterVertically else Alignment.Top) {
			Column(
				Modifier.weight(1f).padding(start = 16.dp, top = 7.dp, end = if (trailing == null) 16.dp else 0.dp, bottom = 7.dp),
				Arrangement.Center,
			) {
				if (hasNameInside) Text(label, color = look.inkQuiet, style = Type.tiny.copy(lineHeight = Type.tiny.fontSize * 1.25))
				Box(if (paragraph == null) Modifier else Modifier.padding(vertical = 4.dp)) {
					if (state.text.isEmpty()) Placeholder(placeholder, Type.row.copy(fontSize = writing.fontSize))
					inner()
				}
			}
			trailing?.invoke()
		}
	}
	val field =
		Modifier.fillMaxWidth().heightIn(min = paragraph ?: if (hasNameInside) 56.dp else 44.dp).surface(Shapes.inner, look.well, layers).semantics {
			contentDescription = label
			if (isSecret) saysOnlyDots(state)
			if (error != null) error(error)
		}
	Column(modifier) {
		if (isSecret)
			BasicSecureTextField(
				state,
				field,
				enabled = isEnabled,
				textStyle = inked,
				inputTransformation = transformation,
				// A number keeps its keys. Neither kind is learned.
				keyboardOptions = if (keyboard.keyboardType == KeyboardType.NumberPassword) keyboard else keyboard.copy(keyboardType = KeyboardType.Password),
				onKeyboardAction = onDone,
				interactionSource = interactions,
				cursorBrush = SolidColor(look.brand),
				decorator = { decorated(it) },
				textObfuscationMode = TextObfuscationMode.Hidden,
			)
		else
			BasicTextField(
				state,
				field,
				enabled = isEnabled,
				textStyle = inked,
				inputTransformation = transformation,
				keyboardOptions = keyboard,
				onKeyboardAction = onDone,
				lineLimits = if (paragraph == null) TextFieldLineLimits.SingleLine else TextFieldLineLimits.Default,
				outputTransformation = reading,
				interactionSource = interactions,
				cursorBrush = SolidColor(look.brand),
				decorator = { decorated(it) },
			)
		if (error != null) Problem(error, Modifier.padding(start = 16.dp, top = 6.dp, end = 16.dp))
		else if (hint != null)
			Text(
				hint,
				Modifier.padding(start = 16.dp, top = 6.dp, end = 16.dp),
				color = look.inkQuiet,
				style = Type.tiny,
			)
	}
}

/** What the eye cannot read is not in the text for a screen reader or another service either. */
fun SemanticsPropertyReceiver.saysOnlyDots(state: TextFieldState) {
	editableText = AnnotatedString("•".repeat(state.text.length))
}

/** A secret with an eye. What was there already starts hidden, and what somebody writes now can be seen. */
@Composable
fun SecretField(
	state: TextFieldState,
	label: String,
	modifier: Modifier = Modifier,
	startsShown: Boolean = false,
	placeholder: String = "",
	error: String? = null,
	keyboard: KeyboardType = KeyboardType.Password,
	transformation: InputTransformation? = null,
	reading: OutputTransformation? = colored(),
	hasNameInside: Boolean = true,
	/** In place of the eye. */
	trailing: (@Composable () -> Unit)? = null,
) {
	var isShown by remember { mutableStateOf(startsShown) }
	Field(
		state,
		label,
		modifier,
		placeholder,
		error = error,
		isSecret = !isShown,
		// The kind for passwords also keeps the keyboard from learning it.
		keyboard = KeyboardOptions(autoCorrectEnabled = false, keyboardType = keyboard),
		writing = if (isShown) Type.secret else Type.row,
		transformation = transformation,
		reading = reading,
		hasNameInside = hasNameInside,
		trailing =
			trailing ?: if (state.text.isEmpty()) null else ({
				SignButton(
					if (isShown) R.drawable.lucide_eye_off else R.drawable.lucide_eye,
					stringResource(if (isShown) R.string.vaults_detail_items_detail_action_hide_field else R.string.vaults_detail_items_detail_action_show_field, label),
					{ isShown = !isShown },
				)
			}),
	)
}

/** What a field shows before anybody writes. TalkBack has the name of the field instead. */
@Composable
fun Placeholder(text: String, style: TextStyle = LocalTextStyle.current) {
	Text(
		text,
		Modifier.clearAndSetSemantics {},
		color = look.inkQuiet,
		overflow = TextOverflow.Ellipsis,
		maxLines = 1,
		style = style,
	)
}

/** What went wrong, where it went wrong. TalkBack reads it as soon as it is there. */
@Composable
fun Problem(text: String, modifier: Modifier = Modifier) {
	Row(
		modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Assertive },
		Arrangement.spacedBy(6.dp),
		Alignment.Top,
	) {
		Sign(R.drawable.lucide_circle_alert, Modifier.padding(top = 2.dp), 14.dp, look.dangerInk)
		Text(text, color = look.dangerInk, style = Type.tiny)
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
