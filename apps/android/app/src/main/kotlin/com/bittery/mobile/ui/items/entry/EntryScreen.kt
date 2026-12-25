package com.bittery.mobile.ui.items.entry

import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenMultipleDocuments
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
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
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.components.Tile
import com.bittery.mobile.ui.items.ItemTile
import com.bittery.mobile.ui.items.LocalServerUrl
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.quiet
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** As long as somebody writes an address, each letter would ask for another picture. */
private const val SETTLED_MS = 350L

/** On a tablet a line does not become longer than somebody reads at once. */
private val WIDEST = 640.dp

/** One form for a new Item and for one that is there. */
@Composable
fun EntryScreen(model: EntryViewModel, places: ItemPlacesProjection?, onBack: () -> Unit, onSaved: (Saved) -> Unit) {
	val form = model.form
	val scope = rememberCoroutineScope()
	val focus = LocalFocusManager.current
	val files = LocalContext.current.contentResolver
	val chooseFile = rememberLauncherForActivityResult(OpenMultipleDocuments()) { chosen ->
		scope.launch { for (file in chosen) files.chosen(file)?.let { form.files += AttachedFile(name = it.name, size = it.size, new = it) } }
	}
	var isLeaving by remember { mutableStateOf(false) }
	fun leave() {
		if (model.isChanged) isLeaving = true else onBack()
	}
	BackHandler(model.isChanged) { isLeaving = true }
	fun save() {
		focus.clearFocus()
		scope.launch { model.save()?.let(onSaved) }
	}
	val left = model.left
	if (left != null) return FilesLeftPage(left, onSend = { scope.launch { model.sendAgain()?.let(onSaved) } }, onGoWithout = { onSaved(left.item) })
	Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(look.sheet, look.sheetEnd))).safeDrawingPadding().imePadding()) {
		if (!model.isOpen || places == null) return@Box Head(model, ::leave)
		Column(
			Modifier.align(Alignment.TopCenter).widthIn(max = WIDEST).fillMaxSize().verticalScroll(rememberScrollState()).padding(start = 20.dp, end = 20.dp, bottom = 96.dp),
			Arrangement.spacedBy(10.dp),
		) {
			Head(model, ::leave)
			if (model.isNew) NewName(model) else Name(model)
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
			VaultLine(form, places)
			MoreLines(form) { chooseFile.launch(arrayOf("*/*")) }
		}
		Box(
			Modifier.align(Alignment.BottomCenter)
				.widthIn(max = WIDEST)
				.fillMaxWidth()
				// The form runs out into the ground.
				.background(Brush.verticalGradient(0f to look.sheetEnd.copy(alpha = 0f), 0.35f to look.sheetEnd))
				.padding(start = 20.dp, top = 24.dp, end = 20.dp, bottom = 16.dp),
		) {
			Button(
				stringResource(R.string.save),
				::save,
				kind = ButtonKind.Main,
				size = ButtonSize.Wide,
				isEnabled = !model.isNothingYet,
				busy = if (model.isSaving) stringResource(R.string.form_saving) else null,
			)
		}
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
	val website = if (form.category == ItemCategory.Login) form.text(Line.Website).text.toString() else ""
	val pictures = LocalPictures.current
	val serverUrl = LocalServerUrl.current
	val picture by
		produceState<Picture?>(null, website, serverUrl) {
			delay(SETTLED_MS)
			value = if ('.' in website) pictures.ofWebsite(serverUrl, website).await() else null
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
