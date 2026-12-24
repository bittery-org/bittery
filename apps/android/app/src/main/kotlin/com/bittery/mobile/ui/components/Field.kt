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
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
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
		Column(Modifier.padding(horizontal = 16.dp, vertical = 7.dp), Arrangement.Center) {
			Text(label, color = look.inkQuiet, style = Type.tiny.copy(lineHeight = Type.tiny.fontSize * 1.25))
			Box {
				if (state.text.isEmpty()) Placeholder(placeholder, writing)
				inner()
			}
		}
	}
	val field =
		Modifier.fillMaxWidth().heightIn(min = 56.dp).surface(Shapes.inner, look.well, layers).semantics {
			contentDescription = label
			if (error != null) error(error)
		}
	Column(modifier) {
		if (isSecret)
			BasicSecureTextField(
				state,
				field,
				enabled = isEnabled,
				textStyle = inked,
				keyboardOptions = keyboard.copy(keyboardType = KeyboardType.Password),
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
				lineLimits = TextFieldLineLimits.SingleLine,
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
