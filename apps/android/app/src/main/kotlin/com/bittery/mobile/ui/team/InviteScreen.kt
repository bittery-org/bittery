package com.bittery.mobile.ui.team

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.NamedVaultAccess
import com.bittery.mobile.core.protocol.TeamPageInvitation
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VaultRole
import com.bittery.mobile.platform.Copied
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Choice
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.FormFrame
import com.bittery.mobile.ui.components.FormHead
import com.bittery.mobile.ui.components.LinkToCopy
import com.bittery.mobile.ui.components.ManyChoiceSheet
import com.bittery.mobile.ui.components.NameAbove
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.Segmented
import com.bittery.mobile.ui.components.VaultSign
import com.bittery.mobile.ui.peopleWord
import com.bittery.mobile.ui.sharing.EMAIL
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.vaults.RoleMenu
import com.bittery.mobile.ui.vaults.isManaged
import com.bittery.mobile.ui.vaults.isShared
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch

/** Invites one person into the Team. The link goes with the page, because nobody shows it again. */
class InviteViewModel(private val team: TeamViewModel) : ViewModel() {
	val email = TextFieldState()
	var isAdmin by mutableStateOf(false)
	var vaults by mutableStateOf(emptyList<NamedVaultAccess>())
	var isEmailWrong by mutableStateOf(false)
		private set
	var isSending by mutableStateOf(false)
		private set

	/** An Account keeps its address in lower case, and an Invitation has to match it. */
	val address get() = email.text.trim().toString().lowercase()

	var link by mutableStateOf<String?>(null)
		private set
	private var isCopied by mutableStateOf(false)

	/** Whether nobody has the link yet, also while it is being made. */
	val isUncopied get() = isSending || link != null && !isCopied

	fun markCopied() {
		isCopied = true
	}

	init {
		viewModelScope.launch { snapshotFlow { email.text.toString() }.drop(1).collect { isEmailWrong = false } }
	}

	suspend fun send() {
		isEmailWrong = !EMAIL.matches(address)
		if (isEmailWrong || isSending) return
		isSending = true
		try {
			link = team.invite(address, isAdmin, vaults)
		} finally {
			isSending = false
		}
	}
}

/** Bittery makes the link, and the person who invites sends it. */
@Composable
fun InviteScreen(model: InviteViewModel, vaults: List<VaultProjection>, copied: Copied?, onCopy: (link: String) -> Unit, onBack: () -> Unit) {
	val scope = rememberCoroutineScope()
	val focus = LocalFocusManager.current
	val link = model.link
	var isLeaving by remember { mutableStateOf(false) }
	fun leave() {
		if (model.isUncopied) isLeaving = true else onBack()
	}
	BackHandler(model.isUncopied) { isLeaving = true }
	FormFrame(
		isStill = model.isSending,
		button = {
			if (link != null) Button(stringResource(R.string.done), ::leave, size = ButtonSize.Wide)
			else
				Button(
					stringResource(R.string.invite_make),
					{
						focus.clearFocus()
						scope.launch { model.send() }
					},
					kind = ButtonKind.Main,
					size = ButtonSize.Wide,
					busy = if (model.isSending) stringResource(R.string.invite_sending) else null,
				)
		},
	) {
		FormHead(stringResource(R.string.invite_person), ::leave)
		if (link == null) InviteForm(model, vaults)
		else {
			val later =
				if (model.vaults.isEmpty()) stringResource(R.string.invite_vaults_later)
				else stringResource(R.string.invite_then_give, LocalResources.current.peopleWord(model.vaults.map { it.name }))
			Text("${stringResource(R.string.invite_send_link, model.address)} $later", color = look.inkSoft)
			LinkToCopy(link, isCopied = copied?.place == INVITATION) {
				onCopy(link)
				model.markCopied()
			}
		}
	}
	if (isLeaving)
		Question(
			stringResource(R.string.share_leave_title),
			stringResource(R.string.share_leave),
			onConfirm = onBack,
			onLeave = { isLeaving = false },
			cancel = stringResource(R.string.share_stay),
			text = stringResource(R.string.share_leave_text),
		)
}

/** The place where the copy of an Invitation is said. */
const val INVITATION = "invitation"

@Composable
private fun InviteForm(model: InviteViewModel, vaults: List<VaultProjection>) {
	val first = remember { FocusRequester() }
	LaunchedEffect(Unit) { first.requestFocus() }
	Field(
		model.email,
		stringResource(R.string.sign_in_email),
		Modifier.focusRequester(first),
		error = if (model.isEmailWrong) stringResource(R.string.sign_in_email_invalid) else null,
		keyboard = KeyboardOptions(KeyboardCapitalization.None, autoCorrectEnabled = false, keyboardType = KeyboardType.Email, imeAction = ImeAction.Done),
	)
	NameAbove(stringResource(R.string.invite_role)) {
		Segmented(listOf(false to stringResource(R.string.team_role_member), true to stringResource(R.string.team_role_admin)), model.isAdmin, { model.isAdmin = it })
		if (model.isAdmin) Text(stringResource(R.string.invite_role_admin), Modifier.padding(top = 6.dp), look.inkQuiet, style = Type.tiny)
	}
	if (vaults.any { it.isShared && it.isManaged }) WishedVaults(model.vaults, vaults) { model.vaults = it }
	Text(stringResource(R.string.invite_browser), color = look.inkSoft, style = Type.small)
}

/** What somebody gets as soon as they have joined: which Vaults, and what they may do in each. */
@Composable
private fun WishedVaults(wishes: List<NamedVaultAccess>, vaults: List<VaultProjection>, onChange: (List<NamedVaultAccess>) -> Unit) {
	var isChoosing by remember { mutableStateOf(false) }
	val toGive = vaults.filter { it.isShared && it.isManaged }
	NameAbove(stringResource(R.string.vaults)) {
		Column {
			for (wish in wishes)
				Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
					vaults.find { it.vaultId == wish.vaultId }?.let { VaultSign(it) }
					Text(wish.name, Modifier.weight(1f).padding(start = 12.dp))
					RoleMenu(
						wish.name,
						wish.role,
						stringResource(R.string.members_role_of, wish.name, stringResource(wish.role.label)),
						stringResource(R.string.wished_vaults_leave_out),
						onChange = { role -> onChange(wishes.map { if (it.vaultId == wish.vaultId) it.copy(role = role) else it }) },
						onRemove = { onChange(wishes - wish) },
					)
				}
			Button(stringResource(R.string.vault), { isChoosing = true }, Modifier.offset(x = (-4).dp), ButtonKind.Quiet, sign = R.drawable.lucide_plus)
			Text(stringResource(if (wishes.isEmpty()) R.string.wished_vaults_what else R.string.wished_vaults_wait), color = look.inkQuiet, style = Type.tiny)
		}
	}
	if (isChoosing)
		ManyChoiceSheet(
			stringResource(R.string.wished_vaults_choose),
			toGive.map { vault -> Choice(vault.vaultId, vault.name, alias = vault.shortForm) { VaultSign(vault) } },
			wishes.map { it.vaultId },
			onApply = { chosen ->
				onChange(toGive.filter { it.vaultId in chosen }.map { vault -> wishes.find { it.vaultId == vault.vaultId } ?: NamedVaultAccess(name = vault.name, role = VaultRole.Member, vaultId = vault.vaultId) })
			},
			onLeave = { isChoosing = false },
			ask = stringResource(R.string.vault_find),
		)
}

/** Changes what somebody gets who has not answered their Invitation yet. */
@Composable
fun InvitationVaultsScreen(model: TeamViewModel, invitation: TeamPageInvitation, vaults: List<VaultProjection>, onBack: () -> Unit) {
	// A Vault that Travel mode hides stays in the Invitation, and Core knows about it.
	var wishes by remember { mutableStateOf(invitation.vaults.filter { wish -> vaults.any { it.vaultId == wish.vaultId } }) }
	FormFrame(
		button = {
			Button(
				stringResource(R.string.save),
				{ model.setVaults(invitation, wishes, onBack) },
				kind = ButtonKind.Main,
				size = ButtonSize.Wide,
				busy = if (model.isBusy(invitation.id)) stringResource(R.string.form_saving) else null,
			)
		},
	) {
		FormHead(stringResource(R.string.invitation_vaults), onBack)
		Text(invitation.email, color = look.inkSoft)
		WishedVaults(wishes, vaults) { wishes = it }
	}
}
