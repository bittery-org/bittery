package com.bittery.mobile.ui.root

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.ActiveAccount
import com.bittery.mobile.active
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.CoreFailure
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeProjection
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update

/** What the whole app is about at this moment. Everything else lies behind it. */
sealed interface Root {
	data object Loading : Root

	/** What is stored here cannot be read. */
	data object BrokenStorage : Root

	data class Stopped(val code: RuntimeErrorCode) : Root

	/** No Account on this Device, or one that needs its Secret Key again. */
	data class SignIn(val account: AccountStatus?) : Root

	data class Unlock(val account: AccountStatus) : Root

	data class Main(val account: AccountStatus) : Root
}

class RootViewModel(core: CoreClient, private val activeAccount: ActiveAccount) : ViewModel() {
	private val tries = MutableStateFlow(0)

	@OptIn(ExperimentalCoroutinesApi::class)
	val root: StateFlow<Root> =
		tries
			.flatMapLatest {
				core
					.observe(ObservationRequest.RuntimeStatus(accountId = null))
					.filterNotNull()
					.map(::rootOf)
					.onStart { emit(Root.Loading) }
					.catch { failure -> emit(rootOf(failure as? CoreFailure ?: throw failure)) }
			}
			.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Root.Loading)

	/** Opens the storage again, also after it was reset. */
	fun retry() = tries.update { it + 1 }

	private fun rootOf(projection: RuntimeProjection): Root {
		val status = (projection as RuntimeProjection.RuntimeStatus).value
		if (status.closed) return Root.Stopped(RuntimeErrorCode.RuntimeClosed)
		val account = status.accounts.active(activeAccount.id)
		return when (account?.access) {
			null,
			AccountAccessState.SignedOut -> Root.SignIn(account)
			AccountAccessState.Locked -> Root.Unlock(account)
			AccountAccessState.Unlocked -> Root.Main(account)
		}
	}

	private fun rootOf(failure: CoreFailure) =
		if (failure.code == RuntimeErrorCode.StorageUnavailable) Root.BrokenStorage else Root.Stopped(failure.code)
}
