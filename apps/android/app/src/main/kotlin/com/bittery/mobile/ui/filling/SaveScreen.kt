package com.bittery.mobile.ui.filling

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.rememberViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import com.bittery.mobile.AppGraph
import com.bittery.mobile.R
import com.bittery.mobile.autofill.Asking
import com.bittery.mobile.autofill.Typed
import com.bittery.mobile.core.protocol.LoginForPage
import com.bittery.mobile.core.protocol.WhatToSave
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.components.QuietLink
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.items.entry.VaultLine
import com.bittery.mobile.ui.outside.MainButton
import com.bittery.mobile.ui.outside.OutsidePage
import com.bittery.mobile.ui.outside.PageHead
import com.bittery.mobile.ui.outside.QuietLinks
import com.bittery.mobile.ui.outside.WaitingPage
import com.bittery.mobile.ui.root.Root
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface

/** Asks once, and says who will see it. The password itself is not shown. */
@Composable
fun SaveScreen(graph: AppGraph, main: Root.Main, typed: Typed, onDone: (isSaved: Boolean) -> Unit) {
	val model = viewModel(rememberViewModelStoreOwner()) { SaveViewModel(graph.core, graph.logins, typed, main.account.accountId, onDone) }
	val what = model.what ?: return WaitingPage()
	val isChange = what is WhatToSave.Changed
	OutsidePage {
		PageHead(stringResource(if (isChange) R.string.save_change_title else R.string.save_title), stringResource(R.string.window_for_page, model.asking.name))
		Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
			if (what is WhatToSave.Changed) Changes(model, what.logins) else New(model)
			if (model.hasFailed) Problem(stringResource(R.string.save_failed))
		}
		MainButton(if (isChange) R.string.save_change else R.string.save, model::save, model.isWorking, R.string.save, isEnabled = if (isChange) model.changed != null else model.vaultId != null)
		QuietLinks { QuietLink(stringResource(R.string.save_not_now), { onDone(false) }, isEnabled = !model.isWorking) }
	}
}

@Composable
private fun New(model: SaveViewModel) {
	// It is saved without an address, so somebody has to see here what the page says it is.
	if (model.asking is Asking.Page)
		Column(Modifier.fillMaxWidth().surface(Shapes.inner, look.well, look.shadowWell).padding(16.dp), Arrangement.spacedBy(12.dp)) { WhoAsks(model.asking) }
	Field(model.title, stringResource(R.string.item_value_name))
	if (model.userName.isNotEmpty())
		Column(Modifier.fillMaxWidth().surface(Shapes.inner, look.well, look.shadowWell).padding(horizontal = 16.dp, vertical = 10.dp)) { Fact(stringResource(R.string.item_step_username), model.userName) }
	model.address?.let { Field(it, stringResource(R.string.server_step_address), hint = stringResource(R.string.mobile_fill_port_hint), keyboard = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Uri)) }
	model.places?.let { VaultLine(model.vaultId, it, onChoose = { id -> model.vaultId = id }) }
	val asking = model.asking
	if (asking is Asking.App && asking.app.certificates.isNotEmpty()) SwitchRow(stringResource(R.string.mobile_fill_remember, asking.label), model.isRemembered) { model.isRemembered = it }
}

@Composable
private fun Changes(model: SaveViewModel, logins: List<LoginForPage>) {
	val only = logins.singleOrNull()
	if (only != null) Text(stringResource(R.string.save_change_text, only.vaultName, only.title.ifEmpty { stringResource(R.string.untitled) }), color = look.inkSoft)
	else {
		Text(stringResource(R.string.save_which), style = Type.row.medium)
		for (login in logins) ChoiceRow(login.title.ifEmpty { stringResource(R.string.untitled) }, listOf(login.userName, login.vaultName), model.changed == login) { model.changed = login }
	}
	val others = model.changed?.otherPeople ?: 0
	if (others > 0) Text(if (others == 1L) stringResource(R.string.save_change_person) else stringResource(R.string.save_change_people, others), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, look.inkSoft, style = Type.small)
}

/** One of a few, with everything there is to know about each. */
@Composable
fun ChoiceRow(title: String, below: List<String>, isChosen: Boolean, onChoose: () -> Unit) =
	Row(
		Modifier.fillMaxWidth()
			.surface(Shapes.inner, look.well, look.shadowWell)
			.selectable(isChosen, role = Role.RadioButton, onClick = onChoose)
			.heightIn(min = 56.dp)
			.padding(horizontal = 16.dp, vertical = 8.dp),
		Arrangement.spacedBy(12.dp),
		Alignment.CenterVertically,
	) {
		Column(Modifier.weight(1f)) {
			Text(title, style = Type.row.medium)
			Text(below.filter(String::isNotEmpty).joinToString("  ·  "), color = look.inkSoft, style = Type.small)
		}
		if (isChosen) Sign(R.drawable.lucide_check)
	}
