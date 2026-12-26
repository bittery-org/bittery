package com.bittery.mobile.ui.items.entry

import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenMultipleDocuments
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.platform.LocalPictures
import com.bittery.mobile.platform.Picture
import com.bittery.mobile.platform.chosen
import com.bittery.mobile.platform.save
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.FormFrame
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.components.Tile
import com.bittery.mobile.ui.items.ItemTile
import com.bittery.mobile.ui.items.LocalServerUrl
import com.bittery.mobile.ui.items.hostIn
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.quiet
import com.bittery.mobile.ui.vaults.isWritable
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/** As long as somebody writes an address, each letter would ask for another picture. */
private const val SETTLED_MS = 350L

/** One form for a new Item and for one that is there. */
@Composable
fun EntryScreen(
	model: EntryViewModel,
	places: ItemPlacesProjection?,
	/** Makes a Vault with this name, and answers with it if that worked. */
	onNewVault: suspend (name: String) -> String?,
	onBack: () -> Unit,
	onSaved: (Saved) -> Unit,
) {
	val form = model.form
	val scope = rememberCoroutineScope()
	val focus = LocalFocusManager.current
	val files = LocalContext.current.contentResolver
	var isUnreadable by remember { mutableStateOf(false) }
	val chooseFile = rememberLauncherForActivityResult(OpenMultipleDocuments()) { chosen ->
		scope.launch {
			val new = chosen.map { files.chosen(it) }
			isUnreadable = null in new
			for (file in new.filterNotNull()) form.files += AttachedFile(name = file.name, size = file.size, new = file)
		}
	}
	var isLeaving by remember { mutableStateOf(false) }
	fun leave() {
		if (model.isChanged) isLeaving = true else onBack()
	}
	BackHandler(model.isChanged) { isLeaving = true }
	fun save() {
		focus.clearFocus()
		scope.launch { model.save(places?.vaults.orEmpty().filter { it.isWritable }.map { it.vaultId })?.let(onSaved) }
	}
	val left = model.left
	if (left != null) return FilesLeftPage(left, onSend = { scope.launch { model.sendAgain()?.let(onSaved) } }, onGoWithout = { onSaved(left.item) })
	FormFrame(
		// What somebody writes now would be gone with the form.
		isStill = model.isSaving,
		button = {
			if (model.isOpen)
				Button(
					stringResource(R.string.save),
					::save,
					kind = ButtonKind.Main,
					size = ButtonSize.Wide,
					isEnabled = !model.isNothingYet,
					busy = if (model.isSaving) stringResource(R.string.form_saving) else null,
				)
		},
	) {
		Head(model, ::leave)
		if (!model.isOpen || places == null) return@FormFrame
		if (model.isNew) NewName(model) else Name(model)
		if (model.areFilesGone) Text(stringResource(R.string.form_kept_files), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, look.inkSoft, style = Type.small)
		if (model.hasLeftover) Text(stringResource(R.string.form_kind_hides), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, look.inkSoft, style = Type.small)
		when (form.category) {
			ItemCategory.Login -> LoginLines(form, model)
			ItemCategory.CreditCard -> CardLines(form)
			ItemCategory.SecureNote -> Paragraph(form, Line.Text, height = 196.dp)
			ItemCategory.Identity -> IdentityLines(form, model.dates)
			ItemCategory.Authenticator -> CodeLines(form, model)
		}
		if (form.category != ItemCategory.SecureNote) OptionalParagraph(form, Line.Note)
		OwnFields(form)
		FileLines(form)
		TagsLine(form, places)
		VaultLine(form.vaultId, places, { form.vaultId = it }, form.isVaultMissing) { name -> scope.launch { onNewVault(name)?.let { form.vaultId = it } } }
		MoreLines(form) { chooseFile.launch(arrayOf("*/*")) }
		if (isUnreadable) Problem(stringResource(R.string.error_file_unreadable))
	}
	if (isLeaving)
		Question(
			stringResource(if (model.isNew) R.string.form_new_leave_title else R.string.form_leave_title),
			stringResource(R.string.form_leave),
			onConfirm = {
				isLeaving = false
				onBack()
			},
			onLeave = { isLeaving = false },
			cancel = stringResource(R.string.form_stay),
			text = if (model.isNew) stringResource(R.string.form_new_leave_text) else stringResource(R.string.form_leave_text, model.listed?.title.orEmpty()),
			isDangerous = true,
		)
}

@Composable
private fun Head(model: EntryViewModel, onBack: () -> Unit) {
	val listed = model.listed
	if (model.isNew)
		Row(Modifier.fillMaxWidth().heightIn(min = 60.dp), verticalAlignment = Alignment.CenterVertically) {
			SignButton(R.drawable.lucide_chevron_left, stringResource(R.string.ui_back), onBack, Modifier.offset(x = (-15).dp), look.ink)
			KindChoice(model.form.category, model::choose, Modifier.offset(x = (-15).dp))
		}
	else
		Column {
			Row(
				Modifier.clip(Shapes.round).clickable(role = Role.Button, onClick = onBack).heightIn(min = 56.dp).padding(end = 10.dp),
				Arrangement.spacedBy(10.dp),
				Alignment.CenterVertically,
			) {
				Sign(R.drawable.lucide_chevron_left, tint = look.ink)
				Text(stringResource(R.string.cancel), color = look.inkSoft, style = Type.row.quiet)
			}
			if (listed != null)
				Row(Modifier.padding(top = 4.dp, bottom = 10.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
					ItemTile(listed, size = 48.dp)
					Column {
						Text(listed.title.ifEmpty { stringResource(R.string.untitled) }, Modifier.semantics { heading() }, style = Type.title)
						Text(stringResource(R.string.item_edit), color = look.inkQuiet, style = Type.small)
					}
				}
		}
}

/** An identity has a name of its own, and that is the one of a person. */
@Composable
private fun nameLabel(form: EntryForm) =
	stringResource(if (form.category == ItemCategory.Identity) R.string.item_value_entry_name else R.string.item_value_name)

private val asName = KeyboardOptions(KeyboardCapitalization.Sentences, imeAction = ImeAction.Next)

@Composable
private fun Name(model: EntryViewModel) = TextLine(model.form, Line.Title, label = nameLabel(model.form), keyboard = asName)

/** The first line of a new Item. Its picture appears while somebody writes. */
@Composable
private fun NewName(model: EntryViewModel) {
	val form = model.form
	var hadFocus by remember { mutableStateOf(false) }
	LaunchedEffect(Unit) { form.fresh = Line.Title }
	Row(Modifier.padding(bottom = 6.dp), Arrangement.spacedBy(12.dp)) {
		EntryPicture(form, Modifier.padding(top = 2.dp))
		Field(
			form.text(Line.Title),
			nameLabel(form),
			Modifier.weight(1f).freshIn(form, Line.Title).onFocusChanged {
				if (hadFocus && !it.hasFocus) model.leaveTitle()
				hadFocus = it.hasFocus
			},
			placeholder =
				stringResource(
					when (form.category) {
						ItemCategory.Login -> R.string.form_name_ask_login
						ItemCategory.CreditCard -> R.string.form_name_ask_card
						ItemCategory.SecureNote -> R.string.form_name_ask_note
						ItemCategory.Identity -> R.string.form_name_ask_identity
						ItemCategory.Authenticator -> R.string.form_name_ask_authenticator
					},
				),
			hint = twinHint(form, model.twins),
			error = form.problemOf(Line.Title),
			keyboard = asName,
			writing = Type.lead,
		)
	}
}

/** Two Items with the same name in one Vault are hard to tell apart later. */
@Composable
private fun twinHint(form: EntryForm, twins: Int): String? {
	if (twins == 0) return null
	val better =
		stringResource(
			when (form.category) {
				ItemCategory.Login, ItemCategory.Authenticator -> R.string.form_twin_login
				ItemCategory.CreditCard -> R.string.form_twin_card
				ItemCategory.SecureNote -> R.string.form_twin_note
				ItemCategory.Identity -> R.string.form_twin_identity
			},
			form.text(Line.Title).text.trim(),
		)
	return if (twins == 1) stringResource(R.string.form_twin, better) else stringResource(R.string.form_twins, twins, better)
}

/** The picture that the Item will have in the list, as far as it is known by now. */
@Composable
private fun EntryPicture(form: EntryForm, modifier: Modifier) {
	val title = form.text(Line.Title).text.trim().toString()
	val website = if (form.category == ItemCategory.Login) hostIn(form.text(Line.Website).text.toString()) else null
	val pictures = LocalPictures.current
	val serverUrl = LocalServerUrl.current
	val picture by
		produceState<Picture?>(null, website, serverUrl) {
			delay(SETTLED_MS)
			value = website?.let { pictures.ofWebsite(serverUrl, it).await() }
		}
	Tile(
		title,
		modifier.alpha(if (title.isEmpty()) 0.7f else 1f),
		52.dp,
		picture,
		sign = if (title.isEmpty() || form.category != ItemCategory.Login) signOf(form.category) else null,
		signSize = 20.dp,
	)
}
