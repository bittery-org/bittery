package com.bittery.mobile.ui.items.entry

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.CustomFieldKind
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VaultProjectionRole
import com.bittery.mobile.ui.components.BottomSheet
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.Choice
import com.bittery.mobile.ui.components.ChoiceSheet
import com.bittery.mobile.ui.components.ManyChoiceSheet
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.components.SheetEntry
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.VaultSign
import com.bittery.mobile.ui.items.MOST_RECENT
import com.bittery.mobile.ui.items.TagDot
import com.bittery.mobile.ui.items.kindOf
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.quiet
import com.bittery.mobile.ui.theme.surface

val VaultProjection.isWritable get() = role != VaultProjectionRole.ReadOnly

/** Where the Item lies, and who sees it there. */
@Composable
fun VaultLine(form: EntryForm, places: ItemPlacesProjection) {
	var isChoosing by remember { mutableStateOf(false) }
	val label = stringResource(R.string.vault)
	val chosen = places.vaults.find { it.vaultId == form.vaultId }
	val who = chosen?.let { if (it.members.size > 1) stringResource(R.string.vault_people, it.members.size) else stringResource(R.string.vault_only_you) }
	Row(
		Modifier.fillMaxWidth()
			.heightIn(min = 56.dp)
			.surface(Shapes.inner, look.well, look.shadowWell)
			.clip(Shapes.inner)
			.clickable(role = Role.Button) { isChoosing = true }
			.semantics(mergeDescendants = true) {}
			.padding(start = 16.dp, top = 7.dp, end = 14.dp, bottom = 7.dp),
		Arrangement.spacedBy(8.dp),
		Alignment.CenterVertically,
	) {
		Column(Modifier.weight(1f)) {
			Text(label, color = look.inkQuiet, style = Type.tiny.copy(lineHeight = Type.tiny.fontSize * 1.25))
			Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
				if (chosen != null) VaultSign(chosen)
				Text(chosen?.name ?: stringResource(R.string.vault_choose), color = if (chosen == null) look.inkQuiet else look.ink, overflow = TextOverflow.Ellipsis, maxLines = 1)
			}
		}
		if (who != null) Text(who, color = look.inkQuiet, style = Type.small)
		Sign(R.drawable.lucide_chevron_down, size = 14.dp, tint = look.inkQuiet)
	}
	if (form.isVaultMissing && chosen == null) Problem(stringResource(R.string.form_problem_vault), Modifier.padding(horizontal = 16.dp))
	if (isChoosing) {
		val choices =
			places.vaults.filter(VaultProjection::isWritable).map { vault ->
				val note = if (vault.members.size > 1) stringResource(R.string.vault_people, vault.members.size) else stringResource(R.string.vault_you_alone)
				Choice(vault.vaultId, vault.name, note, vault.shortForm) { VaultSign(vault) }
			}
		ChoiceSheet(
			label,
			choices,
			form.vaultId,
			{ form.vaultId = it },
			onLeave = { isChoosing = false },
			ask = stringResource(R.string.vault_find),
			usual = places.recentVaultIds.take(MOST_RECENT).mapNotNull { id -> choices.find { it.value == id } },
			usualTitle = stringResource(R.string.ui_choice_recent),
		)
	}
}

/** The tags of an Item. New ones are made by typing them. */
@Composable
fun TagsLine(form: EntryForm, places: ItemPlacesProjection) {
	if (!form.has(Line.Tags)) return
	var isChoosing by remember { mutableStateOf(false) }
	val focus = LocalFocusManager.current
	fun choose() {
		focus.clearFocus()
		isChoosing = true
	}
	LaunchedEffect(form.fresh) {
		if (form.fresh != Line.Tags) return@LaunchedEffect
		form.fresh = null
		choose()
	}
	fun colorOf(tag: String) = places.tags.find { it.name == tag }?.color?.toInt()
	val sign: @Composable (String) -> Unit = { tag -> colorOf(tag)?.let { TagDot(it, 10.dp) } ?: Sign(R.drawable.lucide_tag, size = 14.dp, tint = look.inkQuiet) }
	NameAbove(stringResource(R.string.tags)) {
		FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
			for (tag in form.tags) {
				val remove = stringResource(R.string.tag_remove, tag)
				Row(
					Modifier.padding(vertical = 4.dp)
						.surface(Shapes.round, look.quiet)
						.clip(Shapes.round)
						.clickable(role = Role.Button) { form.setTags(form.tags - tag) }
						.clearAndSetSemantics { contentDescription = remove }
						.heightIn(min = 40.dp)
						.padding(horizontal = 14.dp),
					Arrangement.spacedBy(8.dp),
					Alignment.CenterVertically,
				) {
					sign(tag)
					Text(tag, style = Type.small)
					Sign(R.drawable.lucide_x, size = 14.dp, tint = look.inkQuiet)
				}
			}
			Button(stringResource(R.string.tag), ::choose, kind = ButtonKind.Quiet, sign = R.drawable.lucide_plus)
		}
	}
	if (isChoosing) {
		val known = places.tags.map { it.name }
		val choices = (known + form.tags).distinct().sortedBy(String::lowercase).map { tag -> Choice(tag, tag) { sign(tag) } }
		ManyChoiceSheet(
			stringResource(R.string.tags),
			choices,
			form.tags.toList(),
			onApply = form::setTags,
			onLeave = {
				isChoosing = false
				if (form.tags.isEmpty()) form.setTags(emptyList())
			},
			ask = stringResource(R.string.tag_find_or_make),
			create = { stringResource(R.string.tag_new, it) },
		)
	}
}

private class Addable(val part: () -> Part, @StringRes val label: Int, @DrawableRes val sign: Int)

private fun of(line: Line, @DrawableRes sign: Int, @StringRes label: Int = line.label) = Addable({ line }, label, sign)

/** Everything that is not in the form yet and could be. */
private fun addableTo(form: EntryForm): List<Addable> {
	val ofKind =
		when (form.category) {
			ItemCategory.Login ->
				listOf(
					of(Line.CodeKey, R.drawable.lucide_smartphone, R.string.item_step_code),
					Addable({ AnotherWebsite() }, R.string.form_another_website, R.drawable.lucide_globe),
				)
			ItemCategory.CreditCard -> listOf(of(Line.BillingAddress, R.drawable.lucide_house))
			ItemCategory.Identity ->
				listOf(
					of(Line.MiddleName, R.drawable.lucide_user_round),
					of(Line.Birthday, R.drawable.lucide_id_card),
					of(Line.Email, R.drawable.lucide_mail),
					Addable({ Phone() }, R.string.item_value_phone, R.drawable.lucide_phone),
					Addable({ PostalAddress() }, R.string.item_value_another_address, R.drawable.lucide_house),
					of(Line.IdCard, R.drawable.lucide_id_card),
					of(Line.Passport, R.drawable.lucide_id_card),
					of(Line.License, R.drawable.lucide_id_card),
					of(Line.SocialSecurity, R.drawable.lucide_id_card),
				)
			ItemCategory.Authenticator -> listOf(of(Line.CodeIssuer, R.drawable.lucide_globe))
			ItemCategory.SecureNote -> emptyList()
		}
	val ofAll =
		listOfNotNull(
			of(Line.Note, R.drawable.lucide_file_text).takeIf { form.category != ItemCategory.SecureNote },
			of(Line.Tags, R.drawable.lucide_tag),
			Addable({ OwnField(CustomFieldKind.Text) }, R.string.form_own_field, R.drawable.lucide_pencil),
			Addable({ OwnField(CustomFieldKind.Password) }, R.string.form_secret_field, R.drawable.lucide_lock),
			of(Line.CodeSettings, R.drawable.lucide_settings).takeIf { form.hasCode },
		)
	return (ofKind + ofAll).filter { addable -> (addable.part() as? Line)?.let { it !in form.lines } ?: true }
}

@Composable
fun MoreLines(form: EntryForm, onChooseFile: () -> Unit) {
	var isOpen by remember { mutableStateOf(false) }
	val name = stringResource(R.string.form_more)
	Button(name, { isOpen = true }, Modifier.offset(x = (-4).dp), ButtonKind.Quiet, sign = R.drawable.lucide_plus)
	if (isOpen)
		BottomSheet({ isOpen = false }) {
			Text(name, Modifier.padding(bottom = 10.dp).semantics { heading() }, style = Type.lead)
			for (addable in addableTo(form))
				SheetEntry(addable.sign, addable.label, {
					isOpen = false
					form.add(addable.part())
				})
			SheetEntry(R.drawable.lucide_paperclip, R.string.item_value_file, {
				isOpen = false
				onChooseFile()
			})
		}
}

private val KINDS =
	listOf(ItemCategory.Login, ItemCategory.SecureNote, ItemCategory.CreditCard, ItemCategory.Identity, ItemCategory.Authenticator)

@DrawableRes
fun signOf(kind: ItemCategory) =
	when (kind) {
		ItemCategory.Login -> R.drawable.lucide_globe
		ItemCategory.SecureNote -> R.drawable.lucide_file_text
		ItemCategory.CreditCard -> R.drawable.lucide_credit_card
		ItemCategory.Identity -> R.drawable.lucide_id_card
		ItemCategory.Authenticator -> R.drawable.lucide_smartphone
	}

/** The title says what is being made, and lets somebody make something else. */
@Composable
fun KindChoice(kind: ItemCategory, onChoose: (ItemCategory) -> Unit, modifier: Modifier = Modifier) {
	var isChoosing by remember { mutableStateOf(false) }
	val title =
		stringResource(
			when (kind) {
				ItemCategory.Login -> R.string.item_new_login
				ItemCategory.SecureNote -> R.string.item_new_note
				ItemCategory.CreditCard -> R.string.item_new_card
				ItemCategory.Identity -> R.string.item_new_identity
				ItemCategory.Authenticator -> R.string.item_new_authenticator
			},
		)
	val (first, second) = KINDS.filter { it != kind }
	val other = stringResource(R.string.item_new_other)
	Row(
		modifier.clip(Shapes.round)
			.clickable(onClickLabel = other, role = Role.Button) { isChoosing = true }
			.semantics(mergeDescendants = true) { heading() }
			.heightIn(min = 48.dp)
			.padding(horizontal = 10.dp),
		Arrangement.spacedBy(8.dp),
		Alignment.CenterVertically,
	) {
		Text(title, maxLines = 1, style = Type.lead)
		Text(
			stringResource(R.string.item_new_or, stringResource(kindOf(first)), stringResource(kindOf(second))),
			Modifier.weight(1f, fill = false),
			look.inkQuiet,
			overflow = TextOverflow.Ellipsis,
			maxLines = 1,
			style = Type.small.quiet,
		)
		Sign(R.drawable.lucide_chevron_down, size = 14.dp, tint = look.inkQuiet)
	}
	if (isChoosing)
		ChoiceSheet(
			other,
			KINDS.map { each -> Choice(each, stringResource(kindOf(each))) { Sign(signOf(each), tint = look.inkSoft) } },
			kind,
			{ if (it != kind) onChoose(it) },
			onLeave = { isChoosing = false },
		)
}
