package com.bittery.mobile.ui.vaults

import android.content.res.Resources
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.TeamPageMember
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.platform.ownPicture
import com.bittery.mobile.ui.components.Avatar
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Choice
import com.bittery.mobile.ui.components.Chosen
import com.bittery.mobile.ui.components.ColorChoice
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.FormFrame
import com.bittery.mobile.ui.components.LocalMessages
import com.bittery.mobile.ui.components.ManyChoiceSheet
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.NameAbove
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.components.SignChoice
import com.bittery.mobile.ui.components.VaultTile
import com.bittery.mobile.ui.components.vaultPicture
import com.bittery.mobile.ui.components.vaultSigns
import com.bittery.mobile.ui.peopleWord
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface
import kotlinx.coroutines.launch

/** Makes a Vault, or changes what one is called and how it looks. */
@Composable
fun VaultFormScreen(model: VaultFormViewModel, others: List<VaultProjection>, onBack: () -> Unit, onSaved: (vaultId: String) -> Unit) {
	val scope = rememberCoroutineScope()
	val focus = LocalFocusManager.current
	val isNew = model.vault == null
	var isLookOpen by remember { mutableStateOf(!isNew) }
	FormFrame(
		button = {
			Button(
				stringResource(if (isNew) R.string.vault_make else R.string.save),
				{
					focus.clearFocus()
					scope.launch { model.save()?.let(onSaved) }
				},
				kind = ButtonKind.Main,
				size = ButtonSize.Wide,
				isEnabled = !model.isNameless,
				busy = if (model.isSaving) stringResource(R.string.form_saving) else null,
			)
		},
	) {
		Row(Modifier.fillMaxWidth().heightIn(min = 60.dp), verticalAlignment = Alignment.CenterVertically) {
			SignButton(R.drawable.lucide_chevron_left, stringResource(R.string.ui_back), onBack, Modifier.offset(x = (-15).dp), look.ink)
			Text(stringResource(if (isNew) R.string.vault_new else R.string.vault_edit), Modifier.offset(x = (-5).dp).semantics { heading() }, style = Type.lead)
		}
		Name(model) { isLookOpen = !isLookOpen }
		if (isLookOpen) VaultLookChoice(model)
		ShortFormLine(model, others)
		if (model.team?.all?.isNotEmpty() == true) Access(model.team.all, model.chosen) { model.chosen = it }
	}
}

@Composable
private fun Name(model: VaultFormViewModel, onLook: () -> Unit) {
	val first = remember { FocusRequester() }
	LaunchedEffect(Unit) { if (model.vault == null) first.requestFocus() }
	Row(Modifier.padding(bottom = 6.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
		val label = stringResource(R.string.vault_look_change)
		Box(Modifier.clip(Shapes.inner).clickable(role = Role.Button, onClick = onLook).semantics { contentDescription = label }.padding(end = 6.dp, bottom = 6.dp)) {
			VaultTile(model.icon, model.color, model.newPicture?.bitmap?.asImageBitmap() ?: vaultPicture(model.pictureUrl), size = 60.dp)
			Box(Modifier.align(Alignment.BottomEnd).offset(x = 6.dp, y = 6.dp).size(24.dp).surface(Shapes.round, look.key, look.shadowKey), Alignment.Center) {
				Sign(R.drawable.lucide_pencil, size = 12.dp, tint = look.inkSoft)
			}
		}
		Field(
			model.name,
			stringResource(R.string.item_value_name),
			Modifier.weight(1f).focusRequester(first),
			placeholder = stringResource(R.string.vault_name_ask),
			keyboard = KeyboardOptions(KeyboardCapitalization.Sentences, imeAction = ImeAction.Next),
			writing = Type.lead,
		)
	}
}

@Composable
private fun VaultLookChoice(model: VaultFormViewModel) {
	val scope = rememberCoroutineScope()
	val files = LocalContext.current.contentResolver
	val messages = LocalMessages.current
	val words = LocalResources.current
	val choose = rememberLauncherForActivityResult(PickVisualMedia()) { chosen ->
		if (chosen != null)
			scope.launch {
				val picture = files.ownPicture(chosen)
				if (picture == null) messages.say(Message(words.getString(R.string.picture_wrong_kind), isProblem = true)) else model.choosePicture(picture)
			}
	}
	NameAbove(stringResource(R.string.vault_look)) {
		ColorChoice(model.color) { model.color = it }
		SignChoice(vaultSigns, model.icon.takeUnless { model.hasPicture }, model::chooseIcon)
		Button(
			stringResource(if (model.hasPicture) R.string.picture_remove else R.string.picture_own),
			{ if (model.hasPicture) model.removePicture() else choose.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly)) },
			Modifier.offset(x = (-4).dp),
			ButtonKind.Quiet,
			sign = R.drawable.lucide_image,
		)
	}
}

/** What somebody writes, as a short form can stand at a Vault. */
private val asShortForm = InputTransformation {
	val written = asCharSequence().toString()
	val fitting = written.uppercase().filter(Char::isLetterOrDigit).take(LONGEST_SHORT_FORM)
	if (fitting != written) replace(0, length, fitting)
}

/** A few letters that lead to a Vault from the search, like the initials of a customer. */
@Composable
private fun ShortFormLine(model: VaultFormViewModel, others: List<VaultProjection>) {
	val written = model.shortForm.text.toString()
	val twin = others.find { it.vaultId != model.vault?.vaultId && it.shortForm != null && it.shortForm.equals(written, ignoreCase = true) }
	Field(
		model.shortForm,
		stringResource(R.string.short_form),
		hint =
			when {
				twin != null -> stringResource(R.string.short_form_twin, twin.name)
				written.isNotEmpty() -> stringResource(R.string.short_form_leads, written.lowercase())
				else -> stringResource(R.string.short_form_why)
			},
		error = if (model.isShortFormWrong) stringResource(R.string.short_form_wrong) else null,
		keyboard = KeyboardOptions(KeyboardCapitalization.Characters, autoCorrectEnabled = false, imeAction = ImeAction.Done),
		writing = Type.row.copy(letterSpacing = Sizes.trackingCaps),
		transformation = asShortForm,
	)
}

/** Who sees the Vault besides the person who makes it. */
@Composable
private fun Access(people: List<TeamPageMember>, chosen: List<String>, onChange: (List<String>) -> Unit) {
	var isChoosing by remember { mutableStateOf(false) }
	val inside = people.filter { it.userId in chosen }
	NameAbove(stringResource(R.string.vault_access)) {
		FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
			for (person in inside)
				Chosen(person.name, stringResource(R.string.form_remove, person.name), { onChange(chosen - person.userId) }) { SmallAvatar(person.name) }
			Button(
				stringResource(if (inside.isEmpty()) R.string.members_add_person else R.string.members_person),
				{ isChoosing = true },
				Modifier.offset(x = (-4).dp),
				ButtonKind.Quiet,
				sign = R.drawable.lucide_plus,
			)
		}
		Text(LocalResources.current.whoWillSee(inside.map { firstNameOf(it.name) }), Modifier.padding(top = 4.dp), look.inkQuiet, style = Type.tiny)
	}
	if (isChoosing) PeopleSheet(stringResource(R.string.members_choose), people, chosen, onChange) { isChoosing = false }
}

private fun Resources.whoWillSee(names: List<String>) =
	when (names.size) {
		0 -> getString(R.string.vault_access_only_you)
		1 -> getString(R.string.vault_access_one, names.first())
		else -> getString(R.string.vault_access_many, peopleWord(names))
	}

@Composable
fun PeopleSheet(title: String, people: List<TeamPageMember>, chosen: List<String>, onApply: (List<String>) -> Unit, onLeave: () -> Unit) =
	ManyChoiceSheet(
		title,
		people.map { person -> Choice(person.userId, person.name) { SmallAvatar(person.name) } },
		chosen,
		onApply,
		onLeave,
		ask = stringResource(R.string.members_find),
	)

@Composable
private fun SmallAvatar(name: String) = Avatar(name, size = 24.dp, style = Type.mark.copy(fontSize = Type.mark.fontSize * 0.82f))
