package com.bittery.mobile.ui.items.unsaved

import android.icu.text.MeasureFormat
import android.icu.util.Measure
import android.icu.util.MeasureUnit
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ItemAuthor
import com.bittery.mobile.core.protocol.ItemProjection
import com.bittery.mobile.core.protocol.OpenedItem
import com.bittery.mobile.core.protocol.VersionToKeep
import com.bittery.mobile.platform.Copied
import com.bittery.mobile.ui.AppWords
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.HiddenSecret
import com.bittery.mobile.ui.components.Link
import com.bittery.mobile.ui.components.Secret
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.items.ItemDeeds
import com.bittery.mobile.ui.items.ItemValue
import com.bittery.mobile.ui.items.placeOf
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface
import com.bittery.mobile.ui.vaults.firstNameOf
import java.time.Duration
import java.time.OffsetDateTime
import kotlin.math.abs
import kotlin.math.roundToLong

/** Two people changed this Item. Shows both versions on its page, until somebody has said which one counts. */
@Composable
fun VersionQuestion(
	item: OpenedItem,
	accountId: String,
	deeds: ItemDeeds,
	/** Together with every other secret of the page. */
	isShown: Boolean,
	onToggle: () -> Unit,
	copied: Copied?,
	onCopy: (ItemValue, place: String) -> Unit,
) {
	val content = item.content
	val version = content.ownVersion ?: return
	val resources = LocalResources.current
	val fields = remember(content, resources) { content.differingFields(AppWords(resources), resources.configuration.locales[0]) }
	val isPassword = fields.singleOrNull()?.name == "password"
	val theirs =
		when (val author = content.changedBy) {
			is ItemAuthor.Member -> stringResource(R.string.version_of, firstNameOf(author.name))
			ItemAuthor.FormerMember -> stringResource(R.string.version_of_somebody)
			ItemAuthor.You -> stringResource(R.string.version_other_device)
		}
	Column(
		Modifier.padding(bottom = 16.dp).fillMaxWidth().surface(Shapes.inner, look.quiet).padding(start = 16.dp, top = 14.dp, end = 16.dp, bottom = 8.dp),
		Arrangement.spacedBy(10.dp),
	) {
		Text(notSaved(question(content, isPassword)))
		for (keep in VersionToKeep.entries) {
			val name = if (keep == VersionToKeep.Own) stringResource(R.string.version_yours) else theirs
			val take = @Composable { TakeButton(name, isEnabled = !deeds.isBusy(version.operationId)) { deeds.chooseVersion(accountId, content, keep) } }
			val value = @Composable { field: DifferingField, end: @Composable () -> Unit ->
				FieldValue(field, keep, name, isShown, placeOf(content.itemId, "version $keep ${field.name}"), copied, onCopy, end)
			}
			val only = fields.singleOrNull()
			if (only != null)
				Column {
					Text(name, color = look.inkSoft, style = Type.small)
					value(only, take)
				}
			else
				Column {
					Row(Modifier.heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
						Text(name, Modifier.weight(1f).semantics { heading() }, style = Type.row.medium)
						take()
					}
					for (field in fields) {
						Text(field.label, Modifier.padding(top = 6.dp), look.inkSoft, style = Type.small)
						value(field) {}
					}
				}
		}
		if (fields.any { it.name == "password" }) {
			val website = item.listed.website
			val advice = if (website == null) stringResource(R.string.version_try) else stringResource(R.string.version_try_at, website)
			Text("$advice ${stringResource(R.string.version_earlier)}", color = look.inkQuiet, style = Type.small)
		}
		if (fields.any { it.isSecret }) Link(stringResource(if (isShown) R.string.version_hide_both else R.string.version_show_both), onToggle)
	}
}

@Composable
private fun question(content: ItemProjection, isPassword: Boolean): String {
	/** Nobody else, if it was this person on another Device. */
	val other =
		when (val author = content.changedBy) {
			is ItemAuthor.Member -> firstNameOf(author.name)
			ItemAuthor.FormerMember -> stringResource(R.string.version_somebody)
			ItemAuthor.You -> null
		}
	return when {
		other == null -> stringResource(if (isPassword) R.string.version_password_device else R.string.version_several_device)
		else -> stringResource(if (isPassword) R.string.version_password else R.string.version_several, other, distance(content))
	}
}

/** "2 minutes before you". A phone that was offline sends its change later than somebody made it. */
@Composable
private fun distance(content: ItemProjection): String {
	val lead = Duration.between(OffsetDateTime.parse(content.updatedAt), OffsetDateTime.parse(checkNotNull(content.ownVersion).changedAt)).toMillis()
	val minutes = abs(lead) / 60_000.0
	val (count, unit) =
		when {
			minutes >= 24 * 60 -> minutes / (24 * 60) to MeasureUnit.DAY
			minutes >= 60 -> minutes / 60 to MeasureUnit.HOUR
			minutes >= 1 -> minutes to MeasureUnit.MINUTE
			else -> return stringResource(R.string.version_same_time)
		}
	val time = MeasureFormat.getInstance(LocalResources.current.configuration.locales[0], MeasureFormat.FormatWidth.WIDE).format(Measure(count.roundToLong(), unit))
	return stringResource(if (lead > 0) R.string.version_before else R.string.version_after, time)
}

@Composable
private fun TakeButton(version: String, isEnabled: Boolean, onTake: () -> Unit) {
	val label = stringResource(R.string.version_take_named, version)
	Button(stringResource(R.string.version_take), onTake, Modifier.semantics { contentDescription = label }, isEnabled = isEnabled)
}

@Composable
private fun FieldValue(
	field: DifferingField,
	keep: VersionToKeep,
	version: String,
	isShown: Boolean,
	place: String,
	copied: Copied?,
	onCopy: (ItemValue, place: String) -> Unit,
	end: @Composable () -> Unit,
) {
	val text = if (keep == VersionToKeep.Own) field.own else field.theirs
	Row(Modifier.fillMaxWidth().heightIn(min = 36.dp), verticalAlignment = Alignment.CenterVertically) {
		Row(Modifier.weight(1f)) {
			when {
				!field.isSecret -> Text(text)
				isShown -> Secret(text, style = Type.row)
				else -> HiddenSecret(length = 12)
			}
		}
		if (field.isSecret)
			SignButton(
				if (copied?.place == place) R.drawable.lucide_check else R.drawable.lucide_copy,
				stringResource(R.string.version_copy, field.label, version),
				{ onCopy(ItemValue(field.label, text, isSecret = true), place) },
			)
		end()
	}
}
