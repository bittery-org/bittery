package com.bittery.mobile.ui.items

import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.FlowRowScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.components.Avatar
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.Placeholder
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.theme.Layer
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface

/** The search and the person stand above every place. */
@Composable
fun PlaceFrame(query: TextFieldState, ask: String, name: String, onPerson: () -> Unit, notice: @Composable () -> Unit, content: @Composable () -> Unit) {
	Column(
		Modifier.fillMaxSize()
			.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)),
	) {
		Row(
			Modifier.fillMaxWidth().heightIn(min = 60.dp).padding(horizontal = 16.dp),
			Arrangement.spacedBy(12.dp),
			Alignment.CenterVertically,
		) {
			SearchField(query, ask, Modifier.weight(1f))
			val label = stringResource(R.string.nav_account, name)
			Box {
				Avatar(
					name,
					size = 44.dp,
					style = Type.small.copy(fontWeight = Type.mark.fontWeight),
					ground = look.lift,
					layers = look.shadowFloat,
				)
				// Above the picture, because what cuts the finger's surface would cut its shadow too.
				Box(
					Modifier.matchParentSize()
						.clip(Shapes.round)
						.clickable(role = Role.Button, onClick = onPerson)
						.semantics { contentDescription = label },
				)
			}
		}
		notice()
		content()
	}
}

/** Nothing is sent before somebody has done this. Everything here stays and waits. */
@Composable
fun WaitingNotice(text: String, action: String, onAction: () -> Unit) = WaitingNotice({ Text(text, style = Type.small) }) { Button(action, onAction) }

@Composable
fun WaitingNotice(text: @Composable ColumnScope.() -> Unit, buttons: @Composable FlowRowScope.() -> Unit) {
	Column(Modifier.padding(horizontal = 16.dp, vertical = 6.dp).fillMaxWidth().surface(Shapes.inner, look.quiet).padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 6.dp)) {
		Column(Modifier.semantics { liveRegion = LiveRegionMode.Polite }, content = text)
		FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), content = buttons)
	}
}

@Composable
private fun SearchField(query: TextFieldState, ask: String, modifier: Modifier = Modifier) {
	val interactions = remember { MutableInteractionSource() }
	val isFocused by interactions.collectIsFocusedAsState()
	val focus = LocalFocusManager.current
	val ring = Layer(false, 0.dp, 0.dp, 0.dp, 1.5.dp, look.brand)
	BasicTextField(
		query,
		modifier.surface(Shapes.round, look.lift, if (isFocused) listOf(ring) else look.shadowFloat).semantics { contentDescription = ask },
		textStyle = Type.row.copy(color = look.ink),
		// What somebody looks for is nothing that a keyboard should remember.
		keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Search),
		onKeyboardAction = { focus.clearFocus() },
		lineLimits = TextFieldLineLimits.SingleLine,
		interactionSource = interactions,
		cursorBrush = SolidColor(look.brand),
		decorator = { inner ->
			Row(
				Modifier.heightIn(min = 44.dp).padding(start = 12.dp),
				Arrangement.spacedBy(10.dp),
				Alignment.CenterVertically,
			) {
				Sign(R.drawable.lucide_search, tint = look.inkQuiet)
				Box(Modifier.weight(1f)) {
					if (query.text.isEmpty()) Placeholder(ask)
					inner()
				}
				if (query.text.isNotEmpty())
					SignButton(R.drawable.lucide_x, stringResource(R.string.ui_search_clear), {
						query.clearText()
						focus.clearFocus()
					})
			}
		},
	)
}
