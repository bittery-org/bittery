package com.bittery.mobile.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.bittery.mobile.ui.theme.Ground
import com.bittery.mobile.ui.theme.Layer
import com.bittery.mobile.ui.theme.Look
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.quiet
import com.bittery.mobile.ui.theme.strong
import com.bittery.mobile.ui.theme.surface

/**
 * `Main` stands at most once in a view: what most people want to do here. `Danger` is only the button that
 * confirms in a question, and `QuietDanger` leads there.
 */
enum class ButtonKind { Main, Normal, Quiet, Danger, QuietDanger }

enum class ButtonSize(val height: Dp, val inset: Dp) {
	Normal(Sizes.spacingTap, 12.dp),
	Big(44.dp, 14.dp),
	Wide(48.dp, 14.dp),
}

private class ButtonLook(val ground: Ground?, val ink: Color, val layers: List<Layer>, val writing: TextStyle.() -> TextStyle)

private fun Color.asGround() = Ground(this, this, null)

private fun Look.button(kind: ButtonKind, isEnabled: Boolean) =
	when (kind) {
		ButtonKind.Main ->
			if (isEnabled) ButtonLook(Ground(mainHover, main, null).takeIf { this.isDark } ?: main.asGround(), onMain, shadowMain) { strong }
			// Grey instead of a pale violet: it is not there yet.
			else ButtonLook(key.asGround(), inkQuiet, shadowKey) { strong }
		ButtonKind.Normal -> ButtonLook(key.asGround(), ink, shadowKey) { medium }
		ButtonKind.Quiet -> ButtonLook(null, inkSoft, emptyList()) { quiet }
		ButtonKind.Danger -> ButtonLook(danger.asGround(), onMain, emptyList()) { medium }
		ButtonKind.QuietDanger -> ButtonLook(null, dangerInk, emptyList()) { medium }
	}

@Composable
fun Button(
	text: String,
	onClick: () -> Unit,
	modifier: Modifier = Modifier,
	kind: ButtonKind = ButtonKind.Normal,
	size: ButtonSize = ButtonSize.Normal,
	@DrawableRes sign: Int? = null,
	isEnabled: Boolean = true,
	/** What is going on, for TalkBack. A ring takes the place of the words meanwhile. */
	busy: String? = null,
) {
	val here = look.button(kind, isEnabled || busy != null)
	val presses = remember { MutableInteractionSource() }
	val isPressed by presses.collectIsPressedAsState()
	val scale by animateFloatAsState(if (isPressed) 0.975f else 1f, tween(Sizes.durationFast), label = "press")
	val isWide = size == ButtonSize.Wide
	Box(
		modifier
			.then(if (isWide) Modifier.fillMaxWidth() else Modifier)
			.minimumInteractiveComponentSize()
			.graphicsLayer {
				scaleX = scale
				scaleY = scale
			}
			.alpha(if (isEnabled || kind == ButtonKind.Main) 1f else 0.45f)
			.then(if (here.ground == null) Modifier else Modifier.surface(Shapes.round, here.ground, here.layers))
			.clip(Shapes.round)
			.clickable(presses, pressed(), enabled = isEnabled && busy == null, role = Role.Button, onClick = onClick)
			.defaultMinSize(minHeight = size.height)
			.then(if (isWide) Modifier.fillMaxWidth() else Modifier)
			.then(if (busy == null) Modifier else Modifier.clearAndSetSemantics { contentDescription = busy })
			.padding(horizontal = size.inset, vertical = 4.dp),
		contentAlignment = Alignment.Center,
	) {
		CompositionLocalProvider(LocalContentColor provides here.ink) {
			if (busy != null) Spinner()
			Row(
				Modifier.alpha(if (busy == null) 1f else 0f),
				horizontalArrangement = Arrangement.spacedBy(6.dp),
				verticalAlignment = Alignment.CenterVertically,
			) {
				if (sign != null) Sign(sign, size = 16.dp)
				Text(text, textAlign = TextAlign.Center, style = here.writing(if (isWide) Type.row else Type.small))
			}
		}
	}
}

/** Something else that can be done here, in quiet words. It is higher to the finger than it looks. */
@Composable
fun QuietLink(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, isEnabled: Boolean = true) {
	Text(
		text,
		modifier
			.clip(Shapes.inner)
			.clickable(enabled = isEnabled, role = Role.Button, onClick = onClick)
			.sizeIn(minHeight = 48.dp)
			.padding(horizontal = 8.dp, vertical = 14.dp),
		color = look.inkQuiet,
		style = Type.small.quiet,
	)
}

/** A small thing beside a field. The line below it says that it can be pressed. */
@Composable
fun Link(text: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
	Text(
		text,
		modifier.clip(Shapes.inner).clickable(role = Role.Button, onClick = onClick).sizeIn(minHeight = 48.dp).padding(vertical = 14.dp),
		color = look.inkSoft,
		style = Type.small.copy(textDecoration = TextDecoration.Underline),
	)
}

/** A sign that does something. TalkBack reads [label]. */
@Composable
fun SignButton(
	@DrawableRes sign: Int,
	label: String,
	onClick: () -> Unit,
	modifier: Modifier = Modifier,
	tint: Color = look.inkSoft,
	size: Dp = 18.dp,
) {
	Box(
		modifier
			.size(48.dp)
			.padding(2.dp)
			.clip(Shapes.round)
			.clickable(role = Role.Button, onClick = onClick)
			.semantics { contentDescription = label },
		contentAlignment = Alignment.Center,
	) {
		Sign(sign, size = size, tint = tint)
	}
}
