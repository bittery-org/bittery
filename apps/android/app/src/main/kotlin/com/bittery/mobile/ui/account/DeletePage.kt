package com.bittery.mobile.ui.account

import android.content.res.Resources
import android.icu.text.ListFormatter
import androidx.annotation.StringRes
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.AccountDeletionOutcome
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.text
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch

/** Core deletes the Account at the Server and then on this phone. Afterwards the page before the app comes by itself. */
class DeleteViewModel(private val core: CoreClient, private val accountId: String, private val email: String) : ViewModel() {
	val masterPassword = TextFieldState()

	@get:StringRes
	var problem by mutableStateOf<Int?>(null)
		private set
	var isBusy by mutableStateOf(false)
		private set

	init {
		viewModelScope.launch { snapshotFlow { masterPassword.text.toString() }.drop(1).collect { problem = null } }
	}

	/** Also what lies in the Trash, and what does not open here. Nothing when Core does not know. */
	suspend fun countIn(vaultIds: List<String>): Long? =
		vaultIds.sumOf {
			val answer = core.request(RuntimeRequest.CountVaultItems(accountId = accountId, vaultId = it)) as? RuntimeOutcome.Succeeded
			val counted = answer?.value as? RuntimeResponse.VaultItemsCounted ?: return null
			counted.items + counted.trashed
		}

	fun delete() {
		if (isBusy) return
		if (masterPassword.text.isEmpty()) {
			problem = R.string.master_password_missing
			return
		}
		isBusy = true
		viewModelScope.launch {
			val outcome = core.request(RuntimeRequest.DeleteAccount(accountId = accountId, confirmEmail = email, masterPassword = masterPassword.text.toString()))
			isBusy = false
			problem =
				when (outcome) {
					is RuntimeOutcome.Succeeded ->
						when ((outcome.value as RuntimeResponse.AccountDeletion).outcome) {
							// If something of it is still here, Core removes that when the app starts again.
							is AccountDeletionOutcome.Deleted -> null
							AccountDeletionOutcome.Blocked -> R.string.account_delete_blocked
							AccountDeletionOutcome.ConfirmationEmailMismatch -> R.string.account_delete_other_email
						}
					is RuntimeOutcome.Failed ->
						when (val code = outcome.value.code) {
							in MAYBE_APPLIED -> R.string.account_delete_unknown
							RuntimeErrorCode.CredentialsRejected -> R.string.error_master_password_wrong
							RuntimeErrorCode.AuthenticationUnavailable -> R.string.account_not_deleted
							else -> code.text
						}
				}
		}
	}

	override fun onCleared() = masterPassword.clearText()
}

/** "Privat, Kita and 2 more" */
private fun Resources.vaultNames(names: List<String>): String =
	ListFormatter.getInstance(configuration.locales[0]).format(if (names.size > 3) names.take(2) + getString(R.string.vaults_more_count, "${names.size - 2}") else names)

@Composable
fun DeletePage(
	model: DeleteViewModel,
	vaults: List<VaultProjection>,
	/** How many Items lie in the Vaults that only this person sees. */
	ownItems: Long?,
	onBack: () -> Unit,
) {
	val mine = vaults.filter { it.members.size <= 1 }
	val names = LocalResources.current.vaultNames(mine.map { it.name })
	SettingPage(stringResource(R.string.account_delete), onBack, stringResource(R.string.account_delete), model::delete, if (model.isBusy) stringResource(R.string.account_delete_busy) else null, ButtonKind.Danger) {
		val here =
			when {
				mine.isEmpty() || ownItems == null || ownItems == 0L -> null
				ownItems == 1L -> stringResource(R.string.account_delete_items_one, names)
				else -> stringResource(R.string.account_delete_items, ownItems, names)
			}
		val shared = if (mine.size < vaults.size) stringResource(R.string.account_delete_shared) else null
		SettingText(listOfNotNull(here, shared, stringResource(R.string.account_delete_final)).joinToString(" "), stringResource(R.string.account_delete_all))
		MasterPasswordField(model.masterPassword, model.problem?.let { stringResource(it) }, onDone = model::delete)
	}
}
