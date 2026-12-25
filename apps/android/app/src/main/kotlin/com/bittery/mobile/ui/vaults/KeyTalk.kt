package com.bittery.mobile.ui.vaults

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Conversation
import com.bittery.mobile.ui.components.Notice
import com.bittery.mobile.ui.components.Point

/** A Vault has a new key, and Bittery could not check who made it. Until somebody has asked, nothing is saved here. */
@Composable
fun KeyNotice(vault: VaultProjection, keyId: String, accountId: String, me: String, deeds: VaultDeeds) {
	// Another key could come while somebody is on the phone, and nobody has asked about that one.
	var askedKey by remember { mutableStateOf<String?>(null) }
	val isRefused = deeds.memoryOf(accountId).isRefused(keyId)
	val name = vault.host?.let(::firstNameOf)
	Notice(
		R.drawable.lucide_key_round,
		stringResource(if (isRefused) R.string.key_notice_refused else R.string.key_notice_new),
		when {
			isRefused -> stringResource(R.string.key_notice_refused_text)
			name != null -> stringResource(R.string.key_notice_new_text, name)
			else -> stringResource(R.string.key_notice_new_text_somebody)
		},
	) {
		Button(
			stringResource(if (isRefused) R.string.key_notice_ask_again else R.string.key_notice_ask),
			{ askedKey = keyId },
			kind = ButtonKind.Main,
			size = ButtonSize.Wide,
		)
	}
	askedKey?.let { asked -> KeyTalk(vault, asked, accountId, me, deeds) { askedKey = null } }
}

@Composable
private fun KeyTalk(vault: VaultProjection, keyId: String, accountId: String, me: String, deeds: VaultDeeds, onLeave: () -> Unit) {
	var hasRefused by remember { mutableStateOf(false) }
	val host = vault.host
	val name = host?.let(::firstNameOf)
	val people = me to (host ?: "?")
	if (hasRefused)
		return Conversation(people, stringResource(R.string.key_talk_refused_title), stringResource(R.string.key_talk_refused_text, vault.name), onLeave, isWrong = true) {
			Point(
				R.drawable.lucide_message_circle,
				if (name == null) stringResource(R.string.key_talk_tell_somebody) else stringResource(R.string.key_talk_tell, name),
				if (name == null) stringResource(R.string.key_talk_tell_text_somebody) else stringResource(R.string.key_talk_tell_text, name),
			)
			Button(stringResource(R.string.understood), onLeave, kind = ButtonKind.Main, size = ButtonSize.Wide)
		}
	val busy = if (deeds.isBusy(vault.vaultId)) stringResource(R.string.form_saving) else null
	Conversation(
		people,
		if (name == null) stringResource(R.string.key_talk_title_somebody) else stringResource(R.string.key_talk_title, name),
		if (name == null) stringResource(R.string.key_talk_text_somebody, vault.name) else stringResource(R.string.key_talk_text, vault.name, name),
		onLeave,
		R.drawable.lucide_key_round,
		isBusy = busy != null,
	) {
		Button(
			if (name == null) stringResource(R.string.key_talk_yes_somebody) else stringResource(R.string.key_talk_yes, name),
			{ deeds.confirmKey(accountId, vault, keyId, onLeave) },
			size = ButtonSize.Wide,
			busy = busy,
		)
		Button(
			if (name == null) stringResource(R.string.key_talk_no_somebody) else stringResource(R.string.key_talk_no, name),
			{
				deeds.memoryOf(accountId).setRefused(keyId, true)
				hasRefused = true
			},
			size = ButtonSize.Wide,
			isEnabled = busy == null,
		)
		Button(stringResource(R.string.later), onLeave, kind = ButtonKind.Quiet, size = ButtonSize.Wide, isEnabled = busy == null)
	}
}
