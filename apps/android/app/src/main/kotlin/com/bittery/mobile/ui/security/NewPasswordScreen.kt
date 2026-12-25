package com.bittery.mobile.ui.security

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ItemStep
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.PasswordRecipe
import com.bittery.mobile.core.protocol.PasswordReportProjection
import com.bittery.mobile.core.protocol.ReportedPassword
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.platform.save
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.FormFrame
import com.bittery.mobile.ui.components.Secret
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.items.ItemTile
import com.bittery.mobile.ui.items.RowCopies
import com.bittery.mobile.ui.items.detailOf
import com.bittery.mobile.ui.items.label
import com.bittery.mobile.ui.items.placeOf
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface
import com.bittery.mobile.ui.vaults.host
import com.bittery.mobile.ui.vaults.isWritable
import kotlinx.coroutines.launch

private val STRONG = PasswordRecipe.Characters(digits = true, length = 16, symbols = true)

/** For a website that does not take the strong one. */
private val PLAIN = STRONG.copy(length = 12, symbols = false)

/** From a bad password to a good one. What was made and not taken along is gone with this page. */
class NewPasswordViewModel(private val security: SecurityViewModel, private val itemId: String) : ViewModel() {
	/** It stays also when somebody deletes it elsewhere: the website may have the new password already. */
	var reported by mutableStateOf<ReportedPassword?>(null)
		private set
	private var made by mutableStateOf<String?>(null)
	val password get() = reported?.let(security::waitingFor) ?: made
	val step get() = if (reported?.let(security::waitingFor) != null) 3 else if (made != null) 2 else 1
	var isBusy by mutableStateOf(false)
		private set

	init {
		viewModelScope.launch { security.report.collect { report -> report?.passwordOf(itemId)?.let { reported = it } } }
	}

	fun make() = work { made = security.make(STRONG) }

	/** The website did not take this one. */
	fun makeOther(say: (PasswordRecipe.Characters) -> String) = work {
		val refused = password ?: return@work
		val recipe = if (refused.length == PLAIN.length) STRONG else PLAIN
		made = security.make(recipe) ?: return@work
		security.forget(reported ?: return@work, refused)
		security.say(say(recipe))
	}

	/** From now on it waits here, however somebody leaves. */
	fun noteTaken() = work { security.keep(reported ?: return@work, password ?: return@work) }

	fun save(others: List<ReportedPassword>, onSaved: () -> Unit) = work { if (security.save(reported ?: return@work, password ?: return@work, others)) onSaved() }

	private fun work(action: suspend () -> Unit) {
		if (isBusy) return
		isBusy = true
		viewModelScope.launch {
			try {
				action()
			} finally {
				isBusy = false
			}
		}
	}

	override fun onCleared() {
		reported?.let(security::remindOf)
		made = null
	}
}

/** Sign in there, set the new one there, save it here. */
@Composable
fun NewPasswordScreen(model: NewPasswordViewModel, report: PasswordReportProjection?, vault: VaultProjection?, copies: RowCopies, onWebsite: () -> Unit, onCopyNew: (String) -> Unit, onBack: () -> Unit) {
	val reported = model.reported
	// After the app began anew it may be done already.
	if (reported == null) return LaunchedEffect(report?.isRated) { if (report?.isRated == true) onBack() }
	val item = reported.item
	FormFrame(button = null) {
		Row(Modifier.fillMaxWidth().heightIn(min = 60.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
			SignButton(R.drawable.lucide_chevron_left, stringResource(R.string.ui_back), onBack, Modifier.offset(x = (-15).dp), look.ink)
			ItemTile(item, Modifier.offset(x = (-25).dp))
			Column(Modifier.offset(x = (-25).dp)) {
				Text(item.title.ifEmpty { stringResource(R.string.untitled) }, Modifier.semantics { heading() }, overflow = TextOverflow.Ellipsis, maxLines = 2, style = Type.lead)
				if (vault != null) Text(vault.name, color = look.inkQuiet, style = Type.small)
			}
		}
		if (report != null) Text(reasonOf(reported, report), color = look.inkSoft)
		if (vault?.isWritable == true) {
			OldAccess(item, copies)
			Steps(model, item, report?.alike(reported).orEmpty(), copies, onWebsite, onCopyNew, onBack)
		} else Text(vault?.host?.let { stringResource(R.string.change_not_yours_ask, it) } ?: stringResource(R.string.change_not_yours))
	}
}

/** What the website asks for before it lets somebody set a new password. */
@Composable
private fun OldAccess(item: ListedItem, copies: RowCopies) =
	Column(Modifier.padding(top = 6.dp, bottom = 8.dp), Arrangement.spacedBy(8.dp)) {
		Text(stringResource(R.string.change_to_sign_in), color = look.inkQuiet, style = Type.small)
		FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
			for (step in item.steps) {
				val name = stringResource(step.label)
				val isCopied = copies.copied?.place == placeOf(item.itemId, step)
				val said = stringResource(R.string.item_copy_step, name)
				Button(
					when (step) {
						ItemStep.Password -> stringResource(R.string.change_old_password)
						ItemStep.Username -> detailOf(item).ifEmpty { name }
						else -> name
					},
					{ copies.onCopy(item, step) },
					Modifier.semantics { contentDescription = said },
					sign = if (isCopied) R.drawable.lucide_check else R.drawable.lucide_copy,
				)
			}
		}
	}

private enum class StepState { Next, Now, Held, Past }

@Composable
private fun Steps(model: NewPasswordViewModel, item: ListedItem, others: List<ReportedPassword>, copies: RowCopies, onWebsite: () -> Unit, onCopyNew: (String) -> Unit, onSaved: () -> Unit) {
	val step = model.step
	val website = item.website
	Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
		Step(
			1,
			if (step == 1) StepState.Now else StepState.Past,
			if (website == null) stringResource(R.string.change_sign_in_there) else stringResource(R.string.change_sign_in_at, website),
		) {
			Button(
				stringResource(if (website == null) R.string.change_go_on else R.string.change_open_website),
				{
					model.make()
					if (website != null) onWebsite()
				},
				Modifier.weight(1f),
				ButtonKind.Main,
				ButtonSize.Big,
				R.drawable.lucide_arrow_up_right.takeIf { website != null },
			)
		}
		val password = model.password
		Step(2, if (step == 1) StepState.Next else if (step == 2) StepState.Now else StepState.Held, stringResource(R.string.change_set_there), { if (password != null) Secret(password) }) {
			if (password != null) {
				val isCopied = copies.copied?.place == placeOf(item.itemId, NEW_PASSWORD)
				Button(
					stringResource(R.string.change_copy_new),
					{
						onCopyNew(password)
						model.noteTaken()
					},
					Modifier.weight(1f),
					if (step == 2) ButtonKind.Main else ButtonKind.Normal,
					ButtonSize.Big,
					if (isCopied) R.drawable.lucide_check else R.drawable.lucide_copy,
				)
			}
		}
		Step(
			3,
			if (step == 3) StepState.Now else StepState.Next,
			stringResource(if (step < 3) R.string.change_then_save else if (website == null) R.string.change_worked else R.string.change_accepted_there),
		) {
			val words = LocalResources.current
			Button(
				stringResource(R.string.change_other),
				{ model.makeOther { words.getString(if (it.symbols) R.string.change_other_made else R.string.change_other_made_plain, "${it.length}") } },
				Modifier.weight(1f),
				size = ButtonSize.Big,
			)
			Button(
				stringResource(R.string.change_save_here),
				{ model.save(others, onSaved) },
				Modifier.weight(1f),
				ButtonKind.Main,
				ButtonSize.Big,
				busy = if (model.isBusy) stringResource(R.string.form_saving) else null,
			)
		}
	}
}

const val NEW_PASSWORD = "new-password"

@Composable
private fun Step(number: Int, state: StepState, text: String, below: @Composable () -> Unit = {}, actions: @Composable RowScope.() -> Unit) {
	val isNow = state == StepState.Now
	val isOpen = isNow || state == StepState.Held
	Column(
		Modifier.fillMaxWidth().then(if (isNow) Modifier.surface(Shapes.inner, look.well, look.shadowWell) else Modifier).padding(start = 16.dp, top = 12.dp, end = 12.dp, bottom = 12.dp),
		Arrangement.spacedBy(12.dp),
	) {
		Row(Modifier.heightIn(min = 28.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
			Box(
				// It grows with its number.
				Modifier.size(with(LocalDensity.current) { 22.sp.toDp() }).then(if (isNow) Modifier.background(look.ink, Shapes.round) else Modifier.border(1.dp, look.lineStrong, Shapes.round)),
				Alignment.Center,
			) {
				if (state == StepState.Past) Sign(R.drawable.lucide_check, size = 13.dp, tint = look.good)
				else Text("$number", color = if (isNow) look.page else look.inkQuiet, style = Type.tiny.medium)
			}
			Column(Modifier.weight(1f)) {
				Text(text, color = if (isNow) look.ink else if (isOpen) look.inkSoft else look.inkQuiet, style = if (isNow) Type.row.medium else Type.row)
				below()
			}
		}
		// Only there while it is this step's turn.
		if (isOpen) Row(horizontalArrangement = Arrangement.spacedBy(8.dp), content = actions)
	}
}
