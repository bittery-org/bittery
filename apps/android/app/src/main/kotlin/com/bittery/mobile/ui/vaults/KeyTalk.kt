package com.bittery.mobile.ui.vaults

import androidx.annotation.DrawableRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.UnconfirmedKeyReason
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Conversation
import com.bittery.mobile.ui.components.Notice
import com.bittery.mobile.ui.components.Point

/** What is said about a key that Bittery could not check. It depends on whose Vault it is, and on who could know. */
private class KeyTexts(
	val notice: String,
	val noticeText: String,
	val title: String,
	val text: String,
	val yes: String,
	val no: String,
	val refusedText: String,
	@DrawableRes val wayOutSign: Int,
	val wayOut: String,
	val wayOutText: String,
)

@Composable
private fun keyTextsOf(vault: VaultProjection): KeyTexts {
	val name = vault.host?.let(::firstNameOf)
	return when {
		vault.unconfirmedKeyReason == UnconfirmedKeyReason.NotMadeByYou ->
			KeyTexts(
				stringResource(R.string.key_own_notice),
				stringResource(R.string.key_own_notice_text),
				stringResource(R.string.key_own_title, vault.name),
				stringResource(R.string.key_own_text),
				stringResource(R.string.key_own_yes),
				stringResource(R.string.key_own_no),
				stringResource(R.string.key_own_refused_text),
				R.drawable.lucide_vault,
				stringResource(R.string.key_own_new_vault),
				stringResource(R.string.key_own_new_vault_text),
			)
		name != null ->
			KeyTexts(
				stringResource(R.string.key_notice_new),
				stringResource(R.string.key_notice_new_text, name),
				stringResource(R.string.key_talk_title, name),
				stringResource(R.string.key_talk_text, vault.name, name),
				stringResource(R.string.key_talk_yes, name),
				stringResource(R.string.key_talk_no, name),
				stringResource(R.string.key_talk_refused_text, vault.name),
				R.drawable.lucide_message_circle,
				stringResource(R.string.key_talk_tell, name),
				stringResource(R.string.key_talk_tell_text, name),
			)
		else ->
			KeyTexts(
				stringResource(R.string.key_notice_new),
				stringResource(R.string.key_notice_new_text_somebody),
				stringResource(R.string.key_talk_title_somebody),
				stringResource(R.string.key_talk_text_somebody, vault.name),
				stringResource(R.string.key_talk_yes_somebody),
				stringResource(R.string.key_talk_no_somebody),
				stringResource(R.string.key_talk_refused_text, vault.name),
				R.drawable.lucide_message_circle,
				stringResource(R.string.key_talk_tell_somebody),
				stringResource(R.string.key_talk_tell_text_somebody),
			)
	}
}

/** Bittery could not check who made the key of a Vault. Until somebody has cleared it up, nothing is saved here. */
@Composable
fun KeyNotice(vault: VaultProjection, keyId: String, accountId: String, me: String, deeds: VaultDeeds) {
	// Another key could come while somebody is on the phone, and nobody has asked about that one.
	var askedKey by remember { mutableStateOf<String?>(null) }
	val isRefused = deeds.memoryOf(accountId).isRefused(keyId)
	val texts = keyTextsOf(vault)
	Notice(
		R.drawable.lucide_key_round,
		if (isRefused) stringResource(R.string.key_notice_refused) else texts.notice,
		if (isRefused) stringResource(R.string.key_notice_refused_text) else texts.noticeText,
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

/** Asks whether the key [keyId] of [vault] is fine. */
@Composable
fun KeyTalk(vault: VaultProjection, keyId: String, accountId: String, me: String, deeds: VaultDeeds, onConfirmed: () -> Unit = {}, onLeave: () -> Unit) {
	val texts = keyTextsOf(vault)
	var hasRefused by remember { mutableStateOf(false) }
	val people = me to (vault.host ?: "?")
	if (hasRefused)
		return Conversation(people, stringResource(R.string.key_talk_refused_title), texts.refusedText, onLeave, isWrong = true) {
			Point(texts.wayOutSign, texts.wayOut, texts.wayOutText)
			Button(stringResource(R.string.understood), onLeave, kind = ButtonKind.Main, size = ButtonSize.Wide)
		}
	val busy = if (deeds.isBusy(vault.vaultId)) stringResource(R.string.form_saving) else null
	Conversation(people, texts.title, texts.text, onLeave, R.drawable.lucide_key_round, isBusy = busy != null) {
		Button(texts.yes, {
				deeds.confirmKey(accountId, vault, keyId) {
					onLeave()
					onConfirmed()
				}
			}, size = ButtonSize.Wide, busy = busy)
		Button(
			texts.no,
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
