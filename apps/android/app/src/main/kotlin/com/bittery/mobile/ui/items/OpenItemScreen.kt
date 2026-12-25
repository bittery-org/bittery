package com.bittery.mobile.ui.items

import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.AppOfLogin
import com.bittery.mobile.core.protocol.AttachmentProjection
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemProjectionStatus
import com.bittery.mobile.core.protocol.ItemStep
import com.bittery.mobile.core.protocol.OpenedItem
import com.bittery.mobile.core.protocol.PasswordHistoryEntry
import com.bittery.mobile.core.protocol.PublicPasskey
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.platform.Copied
import com.bittery.mobile.platform.fileSize
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.HiddenSecret
import com.bittery.mobile.ui.components.QuietPlace
import com.bittery.mobile.ui.components.Secret
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.components.Spinner
import com.bittery.mobile.ui.components.VaultSign
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.quiet
import com.bittery.mobile.ui.theme.surface
import com.bittery.mobile.ui.vaults.isWritable
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.firstOrNull

/** What somebody can do with the open Item. Copies are said where they were made. */
class ItemActions(
	val copied: Copied?,
	val next: NextStep?,
	val onCopyStep: (OpenedItem, ItemStep) -> Unit,
	val onCopyValue: (OpenedItem, ItemValue) -> Unit,
	val onFavorite: (OpenedItem) -> Unit,
	val onWebsite: (OpenedItem) -> Unit,
	val onTag: (String) -> Unit,
	val busyFile: String?,
	val onOpenFile: (AttachmentProjection) -> Unit,
	val onSaveFile: (AttachmentProjection) -> Unit,
	val onForgetApp: (AppOfLogin) -> Unit,
	/** Says that the open change was not saved, or asks which of two versions counts. */
	val decision: @Composable (OpenedItem) -> Unit,
)

@Composable
fun OpenItemScreen(
	model: OpenItemViewModel,
	vaults: List<VaultProjection>,
	tagColor: (String) -> Int,
	actions: ItemActions,
	/** What is wrong with the password. */
	passwordHint: @Composable () -> Unit,
	onEdit: () -> Unit,
	onShare: () -> Unit,
	more: MoreActions,
	onBack: () -> Unit,
	modifier: Modifier = Modifier,
) {
	val open by model.item.collectAsStateWithLifecycle()
	val isShown by model.isShown.collectAsStateWithLifecycle()
	Column(
		modifier.fillMaxSize()
			.background(Brush.verticalGradient(listOf(look.sheet, look.sheetEnd)))
			.safeDrawingPadding()
			.verticalScroll(rememberScrollState())
			.padding(horizontal = 20.dp),
	) {
		val item = (open as? OpenItem.Shown)?.item
		Row(Modifier.fillMaxWidth().height(56.dp), verticalAlignment = Alignment.CenterVertically) {
			BackButton(onBack)
			Box(Modifier.weight(1f))
			if (item != null && item.content.unsaved == null && item.listed.deletedAt == null) {
				Star(item, actions)
				SignButton(R.drawable.lucide_share_2, stringResource(R.string.item_share), onShare, tint = look.ink)
				val canWrite = vaults.find { it.vaultId == item.listed.vaultId }?.isWritable == true && item.content.editGuard != null
				if (canWrite) SignButton(R.drawable.lucide_pencil, stringResource(R.string.item_edit), onEdit, tint = look.ink)
				MoreButton(item.listed, canWrite, more)
			}
		}
		if (open is OpenItem.Gone) QuietPlace(R.drawable.lucide_key_round, text = stringResource(R.string.mobile_error_gone))
		if (item != null) {
			Head(item, vaults.find { it.vaultId == item.listed.vaultId }, actions)
			actions.decision(item)
			if (item.listed.status == ItemProjectionStatus.Pending)
				Text(stringResource(R.string.vaults_detail_items_status_pending), Modifier.padding(bottom = 8.dp), look.inkSoft, style = Type.small)
			val code by model.code.collectAsStateWithLifecycle()
			val hasSteps = item.listed.category == ItemCategory.Login || item.listed.category == ItemCategory.CreditCard
			if (hasSteps) SignInSteps(item, code, isShown, actions) { model.isShown.value = !isShown }
			else MainValue(item, code, actions)
			if (item.content.unsaved == null && item.content.ownVersion == null && item.listed.deletedAt == null) passwordHint()
			Rest(item, isShown, !hasSteps, tagColor, actions) { model.isShown.value = !isShown }
		}
	}
}

@Composable
fun BackButton(onBack: () -> Unit) {
	Row(
		Modifier.clip(Shapes.round).clickable(role = Role.Button, onClick = onBack).heightIn(min = 48.dp).padding(end = 10.dp),
		Arrangement.spacedBy(10.dp),
		Alignment.CenterVertically,
	) {
		Sign(R.drawable.lucide_chevron_left, tint = look.ink)
		Text(stringResource(R.string.ui_back), color = look.inkSoft, style = Type.row.quiet)
	}
}

@Composable
private fun Star(item: OpenedItem, actions: ItemActions) {
	val isFavorite = item.listed.favorite
	SignButton(
		if (isFavorite) R.drawable.star_full else R.drawable.lucide_star,
		stringResource(if (isFavorite) R.string.item_favorite_remove else R.string.item_favorite_add),
		{ actions.onFavorite(item) },
		tint = look.ink,
	)
}

@StringRes
fun kindOf(category: ItemCategory) =
	when (category) {
		ItemCategory.Login -> R.string.item_kind_login
		ItemCategory.SecureNote -> R.string.item_kind_note
		ItemCategory.CreditCard -> R.string.item_kind_card
		ItemCategory.Identity -> R.string.item_kind_identity
		ItemCategory.Authenticator -> R.string.item_kind_authenticator
	}

/** The name, where it belongs to, and who sees it. */
@Composable
private fun Head(item: OpenedItem, vault: VaultProjection?, actions: ItemActions) {
	val listed = item.listed
	Row(Modifier.padding(top = 4.dp, bottom = 20.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
		ItemTile(listed, size = 48.dp)
		Column {
			Text(listed.title.ifEmpty { stringResource(R.string.untitled) }, Modifier.semantics { heading() }, style = Type.title)
			FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
				val website = listed.website
				if (website == null) Text(stringResource(kindOf(listed.category)), color = look.inkQuiet, style = Type.small)
				else {
					val label = stringResource(R.string.mobile_open_website, website)
					Row(
						Modifier.clip(Shapes.inner)
							.clickable(role = Role.Button) { actions.onWebsite(item) }
							.semantics { contentDescription = label },
						Arrangement.spacedBy(4.dp),
						Alignment.CenterVertically,
					) {
						Text(website, color = look.inkSoft, style = Type.small.quiet)
						Sign(R.drawable.lucide_arrow_up_right, size = 14.dp, tint = look.inkQuiet)
					}
				}
				if (vault != null)
					Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
						VaultSign(vault, size = 14.dp)
						val people = if (vault.members.size > 1) " · " + stringResource(R.string.vault_people, vault.members.size) else ""
						Text(vault.name + people, color = look.inkQuiet, style = Type.small)
					}
			}
		}
	}
}

@Composable
private fun Well(content: @Composable ColumnScope.() -> Unit) {
	Column(Modifier.fillMaxWidth().surface(Shapes.inner, look.well, look.shadowWell).clip(Shapes.inner), content = content)
}

/** What a website asks for, below each other and in its order. The whole line copies, not only the button. */
@Composable
private fun SignInSteps(item: OpenedItem, code: OneTimeCode?, isShown: Boolean, actions: ItemActions, onToggle: () -> Unit) {
	// The question above shows both passwords, and which one counts is the first thing to say.
	val isAsked = item.content.ownVersion?.differs?.contains("password") == true
	val steps = if (isAsked) item.listed.steps - ItemStep.Password else item.listed.steps
	if (steps.isEmpty()) return
	val next = actions.next?.takeIf { it.itemId == item.listed.itemId && it.step in steps }?.step ?: steps.first()
	Well {
		steps.forEachIndexed { index, step ->
			if (index > 0) Box(Modifier.padding(start = 16.dp).fillMaxWidth().height(1.dp).background(look.line))
			StepLine(item, step, code, isShown, isNext = !isAsked && step == next, actions, onToggle)
		}
	}
}

@Composable
private fun StepLine(
	item: OpenedItem,
	step: ItemStep,
	code: OneTimeCode?,
	isShown: Boolean,
	isNext: Boolean,
	actions: ItemActions,
	onToggle: () -> Unit,
) {
	val place = placeOf(item.listed.itemId, step)
	val label = stringResource(step.label)
	val text = textOf(item.content.data, step, item.listed.website)
	CopyLine(label, place, actions.copied, { actions.onCopyStep(item, step) }) {
		Column(Modifier.weight(1f)) {
			Label(label, place, actions.copied)
			Row(Modifier.heightIn(min = 28.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
				when {
					step == ItemStep.Code -> Code(code, Type.big)
					step == ItemStep.Number && !isShown -> HiddenSecret(isBig = true, end = text.takeLast(4))
					step == ItemStep.Number -> Secret(text.chunked(4).joinToString(" "))
					step == ItemStep.Expiry -> Text(text.replace("/", " / "), style = Type.lead.medium)
					!step.isSecret -> Text(text, style = Type.lead.medium)
					isShown -> Secret(text)
					step == ItemStep.Cvv -> HiddenSecret(length = text.length)
					else -> HiddenSecret(isBig = true)
				}
			}
		}
		if (step.isSecret && step != ItemStep.Code) QuietShow(isShown, label, onToggle)
		RoundCopy(isMain = isNext, isCopied = actions.copied?.place == place)
	}
}

/** One line that copies. TalkBack reads it as one thing. */
@Composable
private fun CopyLine(
	label: String,
	place: String,
	copied: Copied?,
	onCopy: () -> Unit,
	content: @Composable RowScope.() -> Unit,
) {
	Box {
		Row(
			Modifier.fillMaxWidth()
				.clickable(onClickLabel = stringResource(R.string.item_copy_step, label), role = Role.Button, onClick = onCopy)
				.heightIn(min = 68.dp)
				.padding(start = 16.dp, top = 10.dp, end = 10.dp, bottom = 10.dp),
			Arrangement.spacedBy(8.dp),
			Alignment.CenterVertically,
			content,
		)
		if (copied?.place == place) RunsEmpty(copied, Modifier.align(Alignment.BottomStart).padding(horizontal = 16.dp))
	}
}

@Composable
private fun Label(text: String, place: String, copied: Copied?) {
	Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
		Text(text, color = look.inkQuiet, style = Type.small)
		if (copied?.place == place) CopiedFor(copied)
	}
}

@Composable
private fun QuietShow(isShown: Boolean, label: String, onToggle: () -> Unit) {
	val said = stringResource(if (isShown) R.string.vaults_detail_items_detail_action_hide_field else R.string.vaults_detail_items_detail_action_show_field, label)
	Box(
		Modifier.clip(Shapes.round)
			.clickable(role = Role.Button, onClick = onToggle)
			.clearAndSetSemantics {
				contentDescription = said
				customActions = listOf(CustomAccessibilityAction(said) { onToggle(); true })
			}
			.heightIn(min = 48.dp)
			.padding(horizontal = 12.dp),
		Alignment.Center,
	) {
		Text(stringResource(if (isShown) R.string.ui_hide else R.string.ui_show), style = Type.row.medium)
	}
}

/** Only a picture: the line around it is what somebody presses. */
@Composable
private fun RoundCopy(isMain: Boolean, isCopied: Boolean) {
	val ground = if (isMain) Modifier.surface(Shapes.round, look.main, look.shadowMain) else Modifier.surface(Shapes.round, look.key, look.shadowKey)
	Box(Modifier.size(44.dp).then(ground), Alignment.Center) {
		Sign(if (isCopied) R.drawable.lucide_check else R.drawable.lucide_copy, tint = if (isMain) look.onMain else look.ink)
	}
}

/** One thing alone in the well: a code, a note, an address. */
@Composable
private fun MainValue(item: OpenedItem, code: OneTimeCode?, actions: ItemActions) {
	val step = item.listed.steps.firstOrNull() ?: return
	val place = placeOf(item.listed.itemId, step)
	Well {
		Column(Modifier.padding(16.dp)) {
			Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
				Label(stringResource(step.label), place, actions.copied)
				if (step == ItemStep.Code && code != null) CodeRing(code)
			}
			if (step == ItemStep.Code) CodeText(code, Type.hero)
			else Text(textOf(item.content.data, step, null), Modifier.padding(top = 4.dp), style = Type.value)
			Button(
				stringResource(R.string.item_copy),
				{ actions.onCopyStep(item, step) },
				Modifier.padding(top = 14.dp),
				ButtonKind.Main,
				ButtonSize.Wide,
				if (actions.copied?.place == place) R.drawable.lucide_check else R.drawable.lucide_copy,
			)
		}
	}
}

@Composable
private fun Code(code: OneTimeCode?, style: TextStyle) {
	CodeText(code, style)
	if (code != null) CodeRing(code)
}

/** Everything else: what it is called, and what it says. */
@Composable
private fun Rest(
	item: OpenedItem,
	isShown: Boolean,
	/** Nothing above has a button for it. */
	needsShow: Boolean,
	tagColor: (String) -> Int,
	actions: ItemActions,
	onToggle: () -> Unit,
) {
	val words = LocalResources.current
	val rest = remember(item, words) { restOf(item.content.data, words) }
	val firstSecret = rest.values.firstOrNull { it.isSecret }
	val lines =
		buildList<@Composable () -> Unit> {
			if (!rest.notes.isNullOrEmpty()) add { Said(stringResource(R.string.item_value_note)) { Text(rest.notes, style = Type.value) } }
			for (value in rest.values) add { ValueLine(item, value, isShown, actions, onToggle.takeIf { needsShow && value === firstSecret }) }
			if (rest.passkeys.isNotEmpty()) add { Passkeys(rest.passkeys) }
			if (item.apps.isNotEmpty()) add { Apps(item.apps, actions.onForgetApp) }
			val files = item.content.attachments
			if (files.isNotEmpty()) add { Files(files, actions) }
			if (rest.earlier.isNotEmpty()) add { Earlier(rest.earlier, isShown) }
		}
	Column(Modifier.padding(top = 12.dp)) {
		lines.forEachIndexed { index, line ->
			if (index > 0) Box(Modifier.padding(start = 16.dp).fillMaxWidth().height(1.dp).background(look.line))
			line()
		}
	}
	Foot(item, rest.tags, tagColor, actions)
}

@Composable
private fun ValueLine(
	item: OpenedItem,
	value: ItemValue,
	isShown: Boolean,
	actions: ItemActions,
	/** Stands at the first secret and shows all of them. */
	onToggle: (() -> Unit)?,
) {
	val place = placeOf(item.listed.itemId, value.label)
	CopyLine(value.label, place, actions.copied, { actions.onCopyValue(item, value) }) {
		Column(Modifier.weight(1f)) {
			Label(value.label, place, actions.copied)
			when {
				!value.isSecret -> Text(value.text, style = Type.value)
				isShown -> Secret(value.text, style = Type.row)
				else -> HiddenSecret()
			}
		}
		if (onToggle != null) QuietShow(isShown, value.label, onToggle)
		Box(Modifier.size(44.dp), Alignment.Center) {
			Sign(if (actions.copied?.place == place) R.drawable.lucide_check else R.drawable.lucide_copy, tint = look.inkQuiet)
		}
	}
}

/** Bittery shows where they belong. Signing in with one is up to the browser. */
@Composable
private fun Passkeys(passkeys: List<PublicPasskey>) {
	Said(stringResource(R.string.item_value_passkey)) {
		for (passkey in passkeys)
			Text(
				listOf(passkey.rpName.ifEmpty { passkey.rpId }, passkey.userName).filter(String::isNotEmpty).joinToString("  "),
				style = Type.value,
			)
	}
}

/** Other apps that somebody wants this Login for, although no website names them. */
@Composable
private fun Apps(apps: List<AppOfLogin>, onForget: (AppOfLogin) -> Unit) {
	Column(Modifier.fillMaxWidth().padding(start = 16.dp, top = 10.dp, bottom = 4.dp)) {
		Text(stringResource(R.string.mobile_fill_apps), color = look.inkQuiet, style = Type.small)
		for (app in apps)
			Row(verticalAlignment = Alignment.CenterVertically) {
				Column(Modifier.weight(1f)) {
					Text(app.name, style = Type.value)
					Text(app.packageName, color = look.inkQuiet, style = Type.small)
				}
				SignButton(R.drawable.lucide_x, stringResource(R.string.mobile_fill_app_forget, app.name), { onForget(app) })
			}
	}
}

@Composable
private fun Said(label: String, content: @Composable ColumnScope.() -> Unit) {
	Column(Modifier.fillMaxWidth().padding(start = 16.dp, top = 10.dp, bottom = 10.dp).semantics(mergeDescendants = true) {}) {
		Text(label, color = look.inkQuiet, style = Type.small)
		content()
	}
}

/** A file opens in another app, or goes where somebody wants it. */
@Composable
private fun Files(files: List<AttachmentProjection>, actions: ItemActions) {
	val locale = LocalResources.current.configuration.locales[0]
	Column(Modifier.fillMaxWidth().padding(start = 16.dp, top = 10.dp, bottom = 4.dp)) {
		Text(stringResource(if (files.size == 1) R.string.item_value_file else R.string.item_value_files), color = look.inkQuiet, style = Type.small)
		for (file in files)
			Row(Modifier.heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
				Column(
					Modifier.weight(1f).clip(Shapes.inner).clickable(
						actions.busyFile == null,
						onClickLabel = stringResource(R.string.mobile_open_file),
						role = Role.Button,
					) { actions.onOpenFile(file) },
				) {
					Text(file.name, style = Type.value)
					Text(fileSize(file.fileSize.toLong(), locale), color = look.inkQuiet, style = Type.small)
				}
				if (actions.busyFile == file.attachmentId) Box(Modifier.size(48.dp), Alignment.Center) { Spinner() }
				else SignButton(R.drawable.lucide_download, stringResource(R.string.item_file_download, file.name), { actions.onSaveFile(file) }, tint = look.inkQuiet)
			}
	}
}

@Composable
private fun Earlier(earlier: List<PasswordHistoryEntry>, isShown: Boolean) {
	var isOpen by remember { mutableStateOf(false) }
	val locale = LocalResources.current.configuration.locales[0]
	if (!isOpen)
		Column(
			Modifier.fillMaxWidth().clickable(role = Role.Button) { isOpen = true }.padding(start = 16.dp, top = 10.dp, bottom = 10.dp),
		) {
			Text(stringResource(R.string.item_value_earlier), color = look.inkQuiet, style = Type.small)
			val text = if (earlier.size == 1) stringResource(R.string.item_earlier_show_one) else stringResource(R.string.item_earlier_show, earlier.size)
			Text(text, color = look.inkQuiet, style = Type.value.quiet)
		}
	else
		Said(stringResource(R.string.item_value_earlier)) {
			for (entry in earlier)
				Row(Modifier.heightIn(min = 40.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
					if (isShown) Secret(entry.password, Modifier.weight(1f, fill = false), Type.row) else HiddenSecret()
					Text(stringResource(R.string.item_earlier_until, longDate(entry.changedAt, locale)), color = look.inkQuiet, style = Type.small)
				}
		}
}

@Composable
private fun Foot(item: OpenedItem, tags: List<String>, tagColor: (String) -> Int, actions: ItemActions) {
	val locale = LocalResources.current.configuration.locales[0]
	Column(Modifier.padding(top = 12.dp, bottom = 24.dp)) {
		Box(Modifier.fillMaxWidth().height(1.dp).background(look.line))
		FlowRow(
			Modifier.padding(start = 16.dp, top = 12.dp),
			Arrangement.spacedBy(6.dp),
			Arrangement.spacedBy(10.dp),
			itemVerticalAlignment = Alignment.CenterVertically,
		) {
			for (tag in tags)
				Row(
					Modifier.clip(Shapes.round)
						.background(look.quiet)
						.clickable(role = Role.Button) { actions.onTag(tag) }
						.heightIn(min = 32.dp)
						.padding(horizontal = 12.dp),
					Arrangement.spacedBy(8.dp),
					Alignment.CenterVertically,
				) {
					TagDot(tagColor(tag))
					Text(tag, color = look.inkQuiet, style = Type.small)
				}
			Text(
				stringResource(R.string.item_changed_on, longDate(item.content.updatedAt, locale)),
				Modifier.widthIn(min = 120.dp).padding(start = if (tags.isEmpty()) 0.dp else 10.dp),
				color = look.inkQuiet,
				style = Type.tiny,
			)
		}
	}
}
