package com.bittery.mobile.ui.items.entry

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.MadePassword
import com.bittery.mobile.core.protocol.NewPasswordStrength
import com.bittery.mobile.core.protocol.PasswordRecipe
import com.bittery.mobile.ui.Words
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Link
import com.bittery.mobile.ui.components.NumberSlider
import com.bittery.mobile.ui.components.Secret
import com.bittery.mobile.ui.components.SecretField
import com.bittery.mobile.ui.components.Segmented
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.components.Switch
import com.bittery.mobile.ui.team.agoOf
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.quiet
import com.bittery.mobile.ui.theme.surface
import com.bittery.mobile.ui.theme.tabular

private const val MOST_EARLIER = 5

/** A password: written, pasted or made. What is new is judged, and the generator opens below its field. */
@Composable
fun PasswordLine(form: EntryForm, maker: PasswordMaker, isNew: Boolean) {
	val password = form.text(Line.Password)
	val before = remember { password.text.toString() }
	val label = stringResource(Line.Password.label)
	val recipe = maker.recipe
	var isAdjusting by remember { mutableStateOf(false) }
	val focus = remember { FocusRequester() }
	val isChanged = password.text.isNotEmpty() && !password.text.contentEquals(before)
	Column {
		Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
			// One that was made just now can be seen at once.
			key(recipe != null) {
				SecretField(
					password,
					label,
					Modifier.weight(1f).focusRequester(focus),
					startsShown = isNew || recipe != null,
					placeholder = if (isNew) stringResource(R.string.form_password_ask) else "",
					trailing =
						if (!isNew || recipe == null) null
						else ({ SignButton(R.drawable.lucide_refresh_cw, stringResource(R.string.form_password_another), { maker.make() }) }),
				)
			}
			if (!isNew)
				Button(
					stringResource(if (recipe == null) R.string.form_password_generate else R.string.form_password_new),
					{ maker.make() },
					size = ButtonSize.Big,
					sign = if (recipe == null) null else R.drawable.lucide_refresh_cw,
				)
		}
		if (isNew || isChanged)
			Links {
				maker.strength?.let { Quality(it, recipe) }
				if (recipe != null && !isAdjusting) Link(stringResource(R.string.form_password_adjust), { isAdjusting = true })
				if (isNew && recipe != null)
					Link(stringResource(R.string.form_password_own), {
						isAdjusting = false
						maker.forget()
						focus.requestFocus()
					})
				if (isNew && recipe == null)
					Link(
						stringResource(if (password.text.isEmpty()) R.string.form_password_make else R.string.form_password_rather_make),
						{ maker.make() },
					)
			}
		if (recipe != null && isAdjusting) Recipe(recipe, maker)
	}
}

@Composable
private fun Quality(strength: NewPasswordStrength, recipe: PasswordRecipe?) {
	val ink =
		when (strength) {
			NewPasswordStrength.Weak -> look.dangerInk
			NewPasswordStrength.Fair -> look.inkQuiet
			NewPasswordStrength.Strong -> look.good
		}
	Row(
		Modifier.heightIn(min = 48.dp).semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
		Arrangement.spacedBy(6.dp),
		Alignment.CenterVertically,
	) {
		if (strength == NewPasswordStrength.Strong) Sign(R.drawable.lucide_check, size = 14.dp, tint = ink)
		Text(
			stringResource(
				when (strength) {
					NewPasswordStrength.Weak -> R.string.form_password_weak
					NewPasswordStrength.Fair -> if (recipe is PasswordRecipe.Words) R.string.form_password_fair_words else R.string.form_password_fair
					NewPasswordStrength.Strong -> R.string.form_password_strong
				},
			),
			color = ink,
			style = Type.small,
		)
	}
}

/** How the next password is made. Every change makes one at once. */
@Composable
private fun Recipe(recipe: PasswordRecipe, maker: PasswordMaker) {
	Column(
		Modifier.padding(top = 6.dp).surface(Shapes.inner, look.quiet).padding(14.dp),
		Arrangement.spacedBy(8.dp),
	) {
		val name = stringResource(R.string.form_password_length)
		val (value, range, word) =
			when (recipe) {
				is PasswordRecipe.Characters -> Triple(recipe.length, 8..40, stringResource(R.string.form_password_length_of, recipe.length))
				is PasswordRecipe.Words -> Triple(recipe.count, 3..8, stringResource(R.string.form_password_words_of, recipe.count))
			}
		Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
			Text(name, color = look.inkSoft, style = Type.small)
			NumberSlider(
				value,
				range,
				{ next ->
					maker.make(
						when (recipe) {
							is PasswordRecipe.Characters -> recipe.copy(length = next)
							is PasswordRecipe.Words -> recipe.copy(count = next)
						},
					)
				},
				name,
				word,
				Modifier.weight(1f),
			)
			Text(word, style = Type.small.tabular)
		}
		Segmented(
			listOf(
				true to stringResource(R.string.form_password_characters),
				false to stringResource(R.string.form_password_words),
			),
			recipe is PasswordRecipe.Characters,
			{ isCharacters -> maker.make(if (isCharacters) maker.characters else maker.words) },
		)
		when (recipe) {
			is PasswordRecipe.Words -> Text(stringResource(R.string.form_password_words_why), color = look.inkQuiet, style = Type.small)
			is PasswordRecipe.Characters ->
				FlowRow(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
					RecipeSwitch(stringResource(R.string.form_password_numbers), recipe.digits) { maker.make(recipe.copy(digits = it)) }
					RecipeSwitch(stringResource(R.string.form_password_symbols), recipe.symbols) { maker.make(recipe.copy(symbols = it)) }
				}
		}
		LaunchedEffect(Unit) { maker.lookBack() }
		if (maker.earlier.isNotEmpty()) Earlier(maker.earlier.take(MOST_EARLIER), maker::take)
	}
}

/** Somebody who made one for a website and lost the page finds it here. */
@Composable
private fun Earlier(passwords: List<MadePassword>, onTake: (MadePassword) -> Unit) =
	Column {
		Text(stringResource(R.string.form_password_earlier), Modifier.padding(top = 8.dp, bottom = 2.dp).semantics { heading() }, look.inkQuiet, style = Type.small)
		for (made in passwords)
			Column(
				Modifier.fillMaxWidth().clip(Shapes.inner).clickable(role = Role.Button) { onTake(made) }.heightIn(min = 48.dp).padding(vertical = 6.dp),
				Arrangement.Center,
			) {
				Secret(made.password, style = Type.row)
				Text(listOfNotNull(made.website, agoOf(made.usedAt)).joinToString(" · "), color = look.inkQuiet, style = Type.tiny)
			}
	}

@Composable
private fun RecipeSwitch(label: String, isOn: Boolean, onChange: (Boolean) -> Unit) {
	Row(
		Modifier.toggleable(isOn, role = Role.Switch, onValueChange = onChange).heightIn(min = 48.dp),
		Arrangement.spacedBy(8.dp),
		Alignment.CenterVertically,
	) {
		Text(label, color = look.inkSoft, style = Type.small)
		Switch(isOn)
	}
}
