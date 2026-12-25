package com.bittery.mobile.ui.vaults

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.VaultColor
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.platform.OwnPicture
import com.bittery.mobile.ui.team.TeamViewModel
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

const val LONGEST_SHORT_FORM = 5
private const val SHOWN_WITHIN_MS = 5_000L

/** What a Vault is called and how it looks, for a new one and for one that is there. */
class VaultFormViewModel(
	private val core: CoreClient,
	private val deeds: VaultDeeds,
	private val accountId: String,
	/** The one that is changed. */
	val vault: VaultProjection?,
	private val places: StateFlow<ItemPlacesProjection?>,
	/** Who could see a new one. */
	val team: TeamViewModel?,
) : ViewModel() {
	val name = TextFieldState(vault?.name.orEmpty())
	val shortForm = TextFieldState(vault?.shortForm.orEmpty())
	private val firstColor = vault?.color ?: places.value?.nextVaultColor ?: VaultColor.Teal
	var color by mutableStateOf(firstColor)

	var icon by mutableStateOf(vault?.icon ?: "folder")
		private set
	private var isIconOwn = vault != null

	/** One that somebody has just chosen. */
	var newPicture by mutableStateOf<OwnPicture?>(null)
		private set

	/** The one that is there already. */
	var pictureUrl by mutableStateOf(vault?.imageUrl)
		private set
	val hasPicture get() = newPicture != null || pictureUrl != null

	var chosen by mutableStateOf(emptyList<String>())

	var isShortFormWrong by mutableStateOf(false)
		private set
	var isSaving by mutableStateOf(false)
		private set
	val isNameless get() = name.text.isBlank()

	/** Whether anything here would be lost. The sign that Bittery suggests is nobody's work. */
	val isChanged
		get() =
			name.text.toString() != vault?.name.orEmpty() || shortForm.text.toString() != vault?.shortForm.orEmpty() || color != firstColor ||
				isIconOwn && icon != (vault?.icon ?: "folder") || newPicture != null || pictureUrl != vault?.imageUrl || chosen.isNotEmpty()

	init {
		viewModelScope.launch {
			snapshotFlow { name.text.toString() }.drop(1).collectLatest { name ->
				if (isIconOwn) return@collectLatest
				val answer = core.request(RuntimeRequest.SuggestVaultIcon(name)) as? RuntimeOutcome.Succeeded
				(answer?.value as? RuntimeResponse.VaultIconSuggested)?.let { if (!isIconOwn) icon = it.icon }
			}
		}
		viewModelScope.launch { snapshotFlow { shortForm.text.toString() }.drop(1).collect { isShortFormWrong = false } }
	}

	/** A sign takes the place of a picture. */
	fun chooseIcon(value: String) {
		icon = value
		isIconOwn = true
		removePicture()
	}

	fun choosePicture(picture: OwnPicture) {
		newPicture = picture
	}

	fun removePicture() {
		newPicture = null
		pictureUrl = null
	}

	/** Answers with the Vault, or with nothing if it is not saved. Then the form stays. */
	suspend fun save(): String? {
		if (isSaving || isNameless) return null
		// One letter is not enough to find something with.
		isShortFormWrong = shortForm.text.length == 1
		if (isShortFormWrong) return null
		isSaving = true
		try {
			val look = VaultLook(name.text.trim().toString(), icon, color, shortForm.text.toString())
			if (vault == null) {
				val made = deeds.make(accountId, look, newPicture, team?.others.orEmpty().filter { it.userId in chosen }) ?: return null
				// Whoever goes there must not read that it does not exist.
				withTimeoutOrNull(SHOWN_WITHIN_MS) { places.first { shown -> shown?.vaults?.any { it.vaultId == made } == true } }
				return made
			}
			return vault.vaultId.takeIf { deeds.change(accountId, vault, look, newPicture, isPictureGone = vault.imageUrl != null && pictureUrl == null) }
		} finally {
			isSaving = false
		}
	}
}
