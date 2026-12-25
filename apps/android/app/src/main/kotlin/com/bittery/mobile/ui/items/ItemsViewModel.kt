package com.bittery.mobile.ui.items

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.ItemListProjection
import com.bittery.mobile.core.protocol.ItemPlace
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.ItemSearchResult
import com.bittery.mobile.core.protocol.ItemSorting
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import java.time.OffsetDateTime
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.mapLatest
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

/** How somebody wants a list sorted. This phone remembers it, apart for one Vault and for all the others. */
interface SortingChoices {
	operator fun get(isInVault: Boolean): ItemSorting?

	operator fun set(isInVault: Boolean, sorting: ItemSorting)
}

/** What was found for one word. The word that is being typed may be another one by now. */
class Found(val query: String, val result: ItemSearchResult)

/** The list and the ways into it. It ends with a Lock, and everything it knows ends with it. */
@OptIn(ExperimentalCoroutinesApi::class)
class ItemsViewModel(
	private val core: CoreClient,
	private val accountId: String,
	private val sortings: SortingChoices,
) : ViewModel() {
	private val chosenPlace = MutableStateFlow<ItemPlace>(ItemPlace.Everything)
	private val sortingChanges = MutableStateFlow(0)
	val place: StateFlow<ItemPlace> = chosenPlace
	val query = TextFieldState()

	/** `null` until Core has answered for this place. */
	val list: StateFlow<ItemListProjection?> =
		combine(chosenPlace, sortingChanges) { place, _ -> place }
			.flatMapLatest { place ->
				val request =
					ObservationRequest.ItemList(
						accountId,
						place,
						sortings[place is ItemPlace.Vault],
						OffsetDateTime.now().offset.totalSeconds / 60,
					)
				core.observeOpen(request).map { (it as RuntimeProjection.ItemList?)?.value }.onStart { emit(null) }
			}
			// As long as somebody is here. Another observation would put the rows in another order.
			.stateIn(viewModelScope, SharingStarted.Lazily, null)

	val places: StateFlow<ItemPlacesProjection?> =
		core
			.observeOpen(ObservationRequest.ItemPlaces(accountId))
			.map { (it as RuntimeProjection.ItemPlaces?)?.value }
			.stateIn(viewModelScope, SharingStarted.Lazily, null)

	/** Some Vaults are not here, and nothing says which. */
	val isTravelling: StateFlow<Boolean> =
		core
			.observeOpen(ObservationRequest.TravelMode(accountId))
			.map { (it as RuntimeProjection.TravelMode?)?.value?.isOn == true }
			.stateIn(viewModelScope, SharingStarted.Eagerly, false)

	/** `null` while nobody searches. */
	val found: StateFlow<Found?> =
		combine(snapshotFlow { query.text.trim().toString() }.distinctUntilChanged(), chosenPlace, list) { query, place, _ ->
			query to (place as? ItemPlace.Vault)?.vaultId
		}
			.mapLatest { (query, vaultId) ->
				if (query.isEmpty()) return@mapLatest null
				val answer = core.request(RuntimeRequest.SearchItems(accountId, query, vaultId)) as? RuntimeOutcome.Succeeded
				(answer?.value as? RuntimeResponse.ItemsFound)?.let { Found(query, it.found) }
			}
			.stateIn(viewModelScope, SharingStarted.Lazily, null)

	fun goTo(place: ItemPlace) {
		chosenPlace.value = place
		if (place is ItemPlace.Vault)
			viewModelScope.launch { core.request(RuntimeRequest.NoteVaultOpened(accountId, place.vaultId)) }
	}

	fun sort(sorting: ItemSorting) {
		sortings[place.value is ItemPlace.Vault] = sorting
		sortingChanges.value++
	}
}
