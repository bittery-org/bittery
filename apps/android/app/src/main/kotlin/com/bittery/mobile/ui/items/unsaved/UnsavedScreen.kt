package com.bittery.mobile.ui.items.unsaved

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.UnsavedChange
import com.bittery.mobile.core.protocol.UnsavedMark
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Choice
import com.bittery.mobile.ui.components.ChoiceSheet
import com.bittery.mobile.ui.components.FormFrame
import com.bittery.mobile.ui.components.FormHead
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.VaultSign
import com.bittery.mobile.ui.items.ItemDeeds
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface
import com.bittery.mobile.ui.vaults.isWritable

/** An Import can hold hundreds. */
private const val SHOWN_NAMES = 3

/** Every change that the Server refused, until the person has decided about it. */
@Composable
fun UnsavedScreen(places: ItemPlacesProjection, accountId: String, deeds: ItemDeeds, onOpen: (itemId: String) -> Unit, onBack: () -> Unit) {
	LaunchedEffect(places.unsaved.isEmpty()) { if (places.unsaved.isEmpty()) onBack() }
	FormFrame(button = { Button(stringResource(R.string.done), onBack, size = ButtonSize.Wide) }) {
		FormHead(stringResource(R.string.unsaved_dialog_title), onBack)
		Text(stringResource(R.string.unsaved_dialog_description), color = look.inkSoft)
		for (change in places.unsaved) ChangeCard(change, places.vaults, accountId, deeds, onOpen)
	}
}

@Composable
private fun ChangeCard(change: UnsavedChange, vaults: List<VaultProjection>, accountId: String, deeds: ItemDeeds, onOpen: (itemId: String) -> Unit) {
	val names = if (change.items.isEmpty()) listOfNotNull(vaults.find { it.vaultId == change.vaultId }?.name) else change.items.mapNotNull { it.title }
	val more = names.size - SHOWN_NAMES
	val label =
		listOfNotNull(
			(names.take(SHOWN_NAMES).joinToString(", ") + if (more > 0) " +$more" else "").ifEmpty { null },
			stringResource(change.kind.label),
			if (change.items.size > 1) stringResource(R.string.unsaved_import_count, change.items.size) else null,
		)
	Column(Modifier.fillMaxWidth().surface(Shapes.inner, look.well, look.shadowWell).padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 6.dp)) {
		Text(label.joinToString(" · "), style = Type.row.medium)
		Text(stringResource(reasonOf(change.rejectionCode, change.kind)), color = look.inkSoft, style = Type.small)
		// Which of two versions counts is asked where both can be seen.
		val asked = change.items.singleOrNull()?.takeIf { change.isQuestion }
		if (asked != null) Button(stringResource(R.string.unsaved_notice_action), { onOpen(asked.itemId) }, Modifier.padding(top = 4.dp))
		else ChangeActions(accountId, change.operationId, change.hasContent, vaults, deeds)
	}
}

/** What somebody can do with a change that the Server refused. */
@Composable
private fun ChangeActions(accountId: String, operationId: String, hasContent: Boolean, vaults: List<VaultProjection>, deeds: ItemDeeds) {
	var isSaving by remember { mutableStateOf(false) }
	var isDiscarding by remember { mutableStateOf(false) }
	val isEnabled = !deeds.isBusy(operationId)
	val writable = vaults.filter(VaultProjection::isWritable)
	FlowRow(Modifier.padding(top = 4.dp), Arrangement.spacedBy(8.dp)) {
		if (hasContent) Button(stringResource(R.string.unsaved_action_save), { isSaving = true }, isEnabled = isEnabled && writable.isNotEmpty())
		Button(stringResource(R.string.unsaved_action_discard), { if (hasContent) isDiscarding = true else deeds.dismissUnsaved(accountId, operationId) }, isEnabled = isEnabled)
	}
	if (isSaving)
		ChoiceSheet(
			stringResource(R.string.unsaved_action_save),
			writable.map { vault -> Choice(vault.vaultId, vault.name, alias = vault.shortForm) { VaultSign(vault) } },
			chosen = null,
			onChoose = { deeds.saveUnsaved(accountId, operationId, it) },
			onLeave = { isSaving = false },
			ask = stringResource(R.string.vault_find),
		)
	if (isDiscarding)
		Question(
			stringResource(R.string.unsaved_discard_title),
			stringResource(R.string.unsaved_action_discard),
			onConfirm = {
				isDiscarding = false
				deeds.dismissUnsaved(accountId, operationId)
			},
			onLeave = { isDiscarding = false },
			cancel = stringResource(R.string.unsaved_discard_cancel),
			text = stringResource(R.string.unsaved_discard_description),
			isDangerous = true,
		)
}

/** "Not saved." in red, and why. */
@Composable
fun notSaved(rest: String) =
	buildAnnotatedString {
		withStyle(SpanStyle(look.dangerInk, fontWeight = FontWeight.Medium)) { append(stringResource(R.string.unsaved_status) + ".") }
		append(" $rest")
	}

/**
 * Says on the page of an Item that this change was not saved, until somebody has said what becomes of it. An
 * Import is decided about as a whole, so not here.
 */
@Composable
fun UnsavedBar(mark: UnsavedMark, accountId: String, vaults: List<VaultProjection>, deeds: ItemDeeds, onShowAll: () -> Unit) {
	val isPartOfImport = mark.itemCount > 1
	val part = if (isPartOfImport) " " + stringResource(R.string.unsaved_import_part, mark.itemCount) else ""
	Column(Modifier.padding(bottom = 16.dp).fillMaxWidth().surface(Shapes.inner, look.quiet).padding(start = 16.dp, top = 14.dp, end = 16.dp, bottom = 8.dp)) {
		Text(notSaved(stringResource(reasonOf(mark.rejectionCode)) + part))
		if (isPartOfImport) Button(stringResource(R.string.unsaved_notice_action), onShowAll, Modifier.padding(top = 4.dp))
		else ChangeActions(accountId, mark.operationId, hasContent = true, vaults, deeds)
	}
}
