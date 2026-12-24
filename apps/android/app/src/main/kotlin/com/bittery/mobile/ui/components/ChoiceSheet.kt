package com.bittery.mobile.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium

/** More than this, and typing is faster than looking. */
private const val WORTH_SEARCHING = 8

class Choice<T>(
	val value: T,
	val label: String,
	/** Quiet, at the right end. */
	val note: String? = null,
	/** Leads here too, typed as a whole, like the short form of a Vault. */
	val alias: String? = null,
	val sign: (@Composable () -> Unit)? = null,
)

/** One of several, from a sheet. Many of them get a field to search in, and the usual ones stand on top. */
@Composable
fun <T> ChoiceSheet(
	title: String,
	choices: List<Choice<T>>,
	chosen: T?,
	onChoose: (T) -> Unit,
	onLeave: () -> Unit,
	/** What the search field asks. */
	ask: String = "",
	usual: List<Choice<T>> = emptyList(),
	usualTitle: String = "",
) {
	val query = rememberTextFieldState()
	val typed = query.text.trim().toString()
	val isLong = choices.size > WORTH_SEARCHING
	val fitting = choices.filter { it.alias.equals(typed, ignoreCase = true) || foundIn(it.label, typed).isNotEmpty() }
	BottomSheet(onLeave) {
		Text(title, Modifier.padding(bottom = 10.dp).semantics { heading() }, style = Type.lead)
		if (isLong) Field(query, ask, Modifier.padding(bottom = 10.dp))
		val rows: @Composable (List<Choice<T>>) -> Unit = { all ->
			for (choice in all)
				ChoiceRow(choice, typed, isChosen = choice.value == chosen) {
					onChoose(choice.value)
					onLeave()
				}
		}
		when {
			typed.isNotEmpty() && fitting.isEmpty() ->
				Text(stringResource(R.string.ui_choice_nothing, typed), Modifier.padding(vertical = 12.dp), color = look.inkSoft)
			typed.isNotEmpty() -> rows(fitting)
			isLong && usual.isNotEmpty() -> {
				ChoiceWord(usualTitle)
				rows(usual)
				ChoiceWord(stringResource(R.string.ui_choice_all))
				rows(choices)
			}
			else -> rows(choices)
		}
	}
}

@Composable
private fun ChoiceWord(text: String) {
	Text(
		text,
		Modifier.padding(horizontal = 10.dp, vertical = 6.dp).semantics { heading() },
		color = look.inkQuiet,
		style = Type.tiny.medium,
	)
}

@Composable
private fun <T> ChoiceRow(choice: Choice<T>, typed: String, isChosen: Boolean, onClick: () -> Unit) {
	Row(
		Modifier.fillMaxWidth()
			.clip(Shapes.inner)
			.selectable(isChosen, role = Role.RadioButton, onClick = onClick)
			.heightIn(min = 48.dp)
			.padding(horizontal = 10.dp, vertical = 8.dp),
		Arrangement.spacedBy(12.dp),
		Alignment.CenterVertically,
	) {
		choice.sign?.invoke()
		Text(foundText(choice.label, typed), Modifier.weight(1f), overflow = TextOverflow.Ellipsis, maxLines = 2)
		if (choice.note != null) Text(choice.note, color = look.inkQuiet, style = Type.small)
		Box(Modifier.width(18.dp)) { if (isChosen) Sign(R.drawable.lucide_check, tint = look.brand) }
	}
}
