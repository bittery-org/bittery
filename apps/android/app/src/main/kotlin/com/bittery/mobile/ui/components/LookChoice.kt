package com.bittery.mobile.ui.components

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.VaultColor
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface

private const val IN_A_ROW = 8

@get:StringRes
private val VaultColor.label
	get() =
		when (this) {
			VaultColor.Teal -> R.string.color_teal
			VaultColor.Blue -> R.string.color_blue
			VaultColor.Green -> R.string.color_green
			VaultColor.Ochre -> R.string.color_ochre
			VaultColor.Orange -> R.string.color_orange
			VaultColor.Red -> R.string.color_red
			VaultColor.Pink -> R.string.color_pink
			VaultColor.Gray -> R.string.color_gray
		}

/** One of the eight colours of a Vault. TalkBack says what each is called. */
@Composable
fun ColorChoice(chosen: VaultColor, onChoose: (VaultColor) -> Unit) =
	Squares(VaultColor.entries, { it == chosen }, { stringResource(it.label) }, onChoose) { color, isChosen ->
		Box(Modifier.size(if (isChosen) 24.dp else 20.dp).background(look.of(color), Shapes.round), Alignment.Center) {
			if (isChosen) Sign(R.drawable.lucide_check, size = 13.dp, tint = look.page)
		}
	}

class LookSign(val value: String, @StringRes val label: Int, @DrawableRes val sign: Int)

/** One of many signs. All of them are in sight. */
@Composable
fun SignChoice(signs: List<LookSign>, chosen: String?, onChoose: (String) -> Unit) =
	Squares(signs, { it.value == chosen }, { stringResource(it.label) }, { onChoose(it.value) }) { sign, isChosen ->
		Box(Modifier.size(44.dp).then(if (isChosen) Modifier.surface(Shapes.inner, look.key, look.shadowKey) else Modifier), Alignment.Center) {
			Sign(sign.sign, tint = if (isChosen) look.ink else look.inkSoft)
		}
	}

@Composable
private fun <T> Squares(
	all: List<T>,
	isChosen: (T) -> Boolean,
	name: @Composable (T) -> String,
	onChoose: (T) -> Unit,
	content: @Composable (T, isChosen: Boolean) -> Unit,
) {
	Column(Modifier.selectableGroup()) {
		for (row in all.chunked(IN_A_ROW))
			Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
				for (one in row) {
					val label = name(one)
					Box(
						Modifier.weight(1f)
							.height(48.dp)
							.clip(Shapes.inner)
							.selectable(isChosen(one), role = Role.RadioButton) { onChoose(one) }
							.semantics { contentDescription = label },
						Alignment.Center,
					) {
						content(one, isChosen(one))
					}
				}
			}
	}
}
