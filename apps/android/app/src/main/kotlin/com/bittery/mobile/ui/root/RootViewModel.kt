package com.bittery.mobile.ui.root

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.ActiveAccount
import com.bittery.mobile.active
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.CoreFailure
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.AccountWaitingReason
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** What the whole app is about at this moment. Everything else lies behind it. */
sealed interface Root {
	data object Loading : Root

	/** What is stored here cannot be read. */
	data object BrokenStorage : Root

	data class Stopped(val code: RuntimeErrorCode) : Root

	/** No Account on this Device, or one that needs its Secret Key again. */
	data class SignIn(
		val account: AccountStatus?,
		val all: List<AccountStatus> = emptyList(),
		/** One more Account was asked for, and there is a way back to the others. */
		val isOneMore: Boolean = false,
		/** Why the Server opens the Account that was here no more. */
		val refusal: RuntimeErrorCode? = null,
		override val isRecovering: Boolean = false,
	) : Outside

	data class Unlock(val account: AccountStatus, val all: List<AccountStatus>, override val isRecovering: Boolean = false) : Outside

	/** Where somebody can say that they have forgotten their master password. */
	sealed interface Outside : Root {
		val isRecovering: Boolean
	}

	data class Main(val account: AccountStatus, val all: List<AccountStatus>) : Root
}

class RootViewModel(private val core: CoreClient, private val activeAccount: ActiveAccount) : ViewModel() {
	private val isAdding = MutableStateFlow(false)

	/** The Account that signs in again, because its Server has a new address. */
	private val moving = MutableStateFlow<String?>(null)

	/** Somebody pressed "Lock", so nothing opens by itself. */
	var isLockedByHand = false
		private set
	private val tries = MutableStateFlow(0)
	private val refusal = MutableStateFlow<RuntimeErrorCode?>(null)

	/** The Account opens before somebody has seen their new kit, so this page stays until they are done. */
	private val recovering = MutableStateFlow<Root?>(null)

	@OptIn(ExperimentalCoroutinesApi::class)
	val root: StateFlow<Root> =
		tries
			.flatMapLatest {
				core
					.observe(ObservationRequest.RuntimeStatus(accountId = null))
					.filterNotNull()
					.onEach { status -> activeAccount.keepOnly((status as RuntimeProjection.RuntimeStatus).value.accounts.map { it.accountId }.toSet()) }
					.combine(combine(activeAccount.id, isAdding, moving, ::Triple)) { status, (activeId, isAdding, moving) ->
						val moved = moving?.let { id -> (status as RuntimeProjection.RuntimeStatus).value.accounts.find { it.accountId == id } }
						if (isAdding || moved != null) Root.SignIn(moved, isOneMore = true) else rootOf(status, activeId)
					}
					.combine(refusal) { root, refusal -> if (root is Root.SignIn && !root.isOneMore) root.copy(refusal = refusal) else root }
					.combine(recovering) { root, recovering -> recovering ?: root }
					.onStart { emit(Root.Loading) }
					.catch { failure -> emit(rootOf(failure as? CoreFailure ?: throw failure)) }
			}
			// To begin again would take away the page that somebody left for a moment, and the files that they chose.
			.stateIn(viewModelScope, SharingStarted.Lazily, Root.Loading)

	/** Opens the storage again, also after it was reset. */
	fun retry() = tries.update { it + 1 }

	/** The page that asked goes at once, so the next one says why. */
	fun noteRefusal(code: RuntimeErrorCode) {
		refusal.value = code
	}

	fun startRecovery() {
		recovering.value =
			when (val now = root.value) {
				is Root.SignIn -> now.copy(isRecovering = true)
				is Root.Unlock -> now.copy(isRecovering = true)
				else -> null
			}
	}

	fun endRecovery() {
		recovering.value = null
	}

	fun choose(accountId: String) {
		// One that was deleted is only here so that somebody reads it, and they have.
		val gone = (root.value as? Root.SignIn)?.account?.takeIf { it.waitingReason == AccountWaitingReason.AccountDeleted && it.accountId != accountId }
		if (gone != null) viewModelScope.launch { core.request(RuntimeRequest.RemoveAccount(gone.accountId)) }
		refusal.value = null
		isAdding.value = false
		moving.value = null
		activeAccount.choose(accountId)
	}

	fun addAccount(isWanted: Boolean) {
		isAdding.value = isWanted
		moving.value = null
	}

	/** Nothing is lost meanwhile. Whoever turns back goes on as before. */
	fun enterNewAddress(accountId: String) {
		moving.value = accountId
	}

	/** Locks every open Account of this phone. The page changes as soon as Core says so. */
	fun lock(all: List<AccountStatus>) {
		isLockedByHand = true
		viewModelScope.launch {
			for (account in all) if (account.access == AccountAccessState.Unlocked) core.request(RuntimeRequest.Lock(account.accountId))
		}
	}

	private fun rootOf(projection: RuntimeProjection, activeId: String?): Root {
		val status = (projection as RuntimeProjection.RuntimeStatus).value
		if (status.closed) return Root.Stopped(RuntimeErrorCode.RuntimeClosed)
		val account = status.accounts.active(activeId)
		return when (account?.access) {
			null,
			AccountAccessState.SignedOut -> Root.SignIn(account, status.accounts)
			AccountAccessState.Locked -> Root.Unlock(account, status.accounts)
			AccountAccessState.Unlocked -> {
				isLockedByHand = false
				Root.Main(account, status.accounts)
			}
		}
	}

	private fun rootOf(failure: CoreFailure) =
		if (failure.code == RuntimeErrorCode.StorageUnavailable) Root.BrokenStorage else Root.Stopped(failure.code)
}
