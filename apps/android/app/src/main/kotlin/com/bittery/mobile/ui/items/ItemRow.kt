package com.bittery.mobile.ui.items

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.HitReason
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemDetail
import com.bittery.mobile.core.protocol.ItemProjectionStatus
import com.bittery.mobile.core.protocol.ItemStep
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.platform.Copied
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.VaultSign
import com.bittery.mobile.ui.components.foundIn
import com.bittery.mobile.ui.components.foundText
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface

/** What a row shows of the copies that are made in it. */
class RowCopies(val copied: Copied?, val next: NextStep?, val onCopy: (ListedItem, ItemStep) -> Unit)

/** An Item in a list. A row is one thing for TalkBack, and copying is what can be done with it. */
@Composable
fun ItemRow(
	item: ListedItem,
	copies: RowCopies,
	onOpen: () -> Unit,
	modifier: Modifier = Modifier,
	/** Where it lies, if the list does not say so already. */
	vault: VaultProjection? = null,
	/** Many Vaults look alike, so the name of one says more than its sign. */
	hasManyVaults: Boolean = false,
	/** What somebody types into the search. */
	query: String = "",
	reason: HitReason? = null,
) {
	val steps = quickSteps(item, copies.next)
	val copyWords = steps.associateWith { stringResource(R.string.item_copy_step, stringResource(it.label)) }
	Row(
		modifier.fillMaxWidth()
			.clickable(onClick = onOpen)
			.semantics(mergeDescendants = true) {
				customActions = copyWords.map { (step, word) ->
					CustomAccessibilityAction(word) {
						copies.onCopy(item, step)
						true
					}
				}
			}
			.heightIn(min = Sizes.spacingRow)
			.padding(start = Sizes.spacingInset, end = 4.dp),
		Arrangement.spacedBy(Sizes.spacingMid),
		Alignment.CenterVertically,
	) {
		ItemTile(item)
		Column(Modifier.weight(1f).padding(vertical = 8.dp)) {
			Title(item, query, vault.takeIf { hasManyVaults })
			Below(item, query, reason, vault.takeIf { !hasManyVaults })
		}
		Row(Modifier.clearAndSetSemantics {}) {
			for (step in steps) QuickCopy(item, step, copies)
		}
	}
}

@Composable
private fun Title(item: ListedItem, query: String, vault: VaultProjection?) {
	// The letters that were found are bright, so the others step back.
	val isFound = foundIn(item.title, query).isNotEmpty()
	Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
		Text(
			foundText(item.title.ifEmpty { stringResource(R.string.untitled) }, query),
			Modifier.weight(1f, fill = false),
			color = if (isFound) look.inkSoft else look.ink,
			overflow = TextOverflow.Ellipsis,
			maxLines = 1,
			style = Type.row.medium,
		)
		if (vault != null)
			Text(vault.name, Modifier.weight(0.6f, fill = false), look.inkSoft, overflow = TextOverflow.Ellipsis, maxLines = 1, style = Type.small)
		if (item.favorite) {
			val said = stringResource(R.string.item_favorite)
			Sign(R.drawable.star_full, Modifier.semantics { contentDescription = said }, 12.dp, look.inkQuiet)
		}
		if (item.status == ItemProjectionStatus.Pending) {
			val said = stringResource(R.string.vaults_detail_items_status_pending)
			Sign(R.drawable.lucide_clock, Modifier.semantics { contentDescription = said }, 12.dp, look.inkQuiet)
		}
	}
}

/** Whose it is and where it lies. What does not fit any more is left out as a whole. */
@Composable
private fun Below(item: ListedItem, query: String, reason: HitReason?, vault: VaultProjection?) {
	val detail = if (reason != null) reasonText(reason) else foundText(detailOf(item), query)
	FlowRow(
		horizontalArrangement = Arrangement.spacedBy(10.dp),
		itemVerticalAlignment = Alignment.CenterVertically,
		maxLines = 1,
	) {
		if (item.status == ItemProjectionStatus.Failed)
			Text(stringResource(R.string.unsaved_status), color = look.dangerInk, maxLines = 1, style = Type.small)
		if (detail.isNotEmpty())
			Text(detail, color = look.inkSoft, overflow = TextOverflow.Ellipsis, maxLines = 1, style = Type.small)
		if (vault != null) {
			VaultSign(vault, size = 14.dp)
			Text(foundText(vault.name, query), Modifier.offset(x = (-4).dp), look.inkSoft, maxLines = 1, style = Type.small)
		}
	}
}

@Composable
private fun reasonText(reason: HitReason): AnnotatedString = buildAnnotatedString {
	append(reason.before)
	withStyle(SpanStyle(look.ink, fontWeight = FontWeight.SemiBold)) { append(reason.found) }
	append(reason.after)
}

@Composable
fun detailOf(item: ListedItem): String =
	when (val detail = item.detail) {
		is ItemDetail.Text -> detail.value
		is ItemDetail.CardEnd -> stringResource(R.string.item_card_ends_in, detail.value)
		null -> ""
	}

/** Always the same two places: the @ is the user name, the key is the password. */
private fun quickSteps(item: ListedItem, next: NextStep?): List<ItemStep> {
	if (item.category != ItemCategory.Login) return item.steps.take(1)
	val usual = listOf(ItemStep.Username, ItemStep.Password).filter(item.steps::contains)
	// After the password the code takes its place, for the third step of signing in.
	return if (next == NextStep(item.itemId, ItemStep.Code)) usual.dropLast(1) + ItemStep.Code else usual
}

@Composable
private fun QuickCopy(item: ListedItem, step: ItemStep, copies: RowCopies) {
	val isCopied = copies.copied?.place == placeOf(item.itemId, step)
	val isNext = copies.next == NextStep(item.itemId, step)
	Box(
		Modifier.defaultMinSize(minWidth = 44.dp, minHeight = 48.dp)
			.clip(Shapes.round)
			.clickable { copies.onCopy(item, step) },
		Alignment.Center,
	) {
		val sign =
			when {
				isCopied -> R.drawable.lucide_check
				item.category != ItemCategory.Login -> R.drawable.lucide_copy
				step == ItemStep.Username -> R.drawable.lucide_at_sign
				step == ItemStep.Password -> R.drawable.lucide_key_round
				else -> R.drawable.lucide_copy
			}
		val ground = if (isNext) Modifier.surface(Shapes.round, look.key, look.shadowKey) else Modifier
		Row(
			ground.heightIn(min = 36.dp).padding(horizontal = 9.dp),
			Arrangement.spacedBy(6.dp),
			Alignment.CenterVertically,
		) {
			val ink = if (isCopied) look.ink else if (isNext) look.brand else look.inkQuiet
			Sign(sign, size = 18.dp, tint = ink)
			if (step == ItemStep.Code && isNext) Text(stringResource(R.string.item_step_code_short), maxLines = 1, style = Type.small.medium)
		}
	}
}
