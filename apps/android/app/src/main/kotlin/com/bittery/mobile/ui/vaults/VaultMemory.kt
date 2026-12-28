package com.bittery.mobile.ui.vaults

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.bittery.mobile.core.protocol.VaultMemberProjection
import com.bittery.mobile.core.protocol.VaultProjection

/** Where the notes about an Account stay when the app ends. They are IDs, and they go with the Account. */
interface KeptNotes {
	fun read(accountId: String): Set<String>

	fun write(accountId: String, notes: Set<String>)
}

/** What this phone remembers about the Vaults of an Account, so that no question begins again and none is forgotten. */
class VaultMemory(private val kept: KeptNotes, private val accountId: String) {
	private var notes by mutableStateOf(kept.read(accountId))

	private fun change(how: Set<String>.() -> Set<String>) {
		notes = notes.how()
		kept.write(accountId, notes)
	}

	/** Somebody has said that nobody they know made this key. Core saves nothing with it either way. */
	fun isRefused(keyId: String) = "refused/$keyId" in notes

	fun setRefused(keyId: String, isRefused: Boolean) = change { if (isRefused) this + "refused/$keyId" else this - "refused/$keyId" }

	/** Who waits for which Vault, as far as somebody does not want to see it on the first page any more. */
	fun isHidden(wish: String) = "hidden/$wish" in notes

	fun hide(wishes: List<String>) = change { this + wishes.map { "hidden/$it" } }
}

/**
 * Whom the person has not confirmed on this phone. The Server says who is in a Vault, and a new key would go to all
 * of them, so whoever replaces it has to see these first.
 */
val VaultProjection.strangers: List<VaultMemberProjection>
	get() = if (keyRotationDue) members.filter { it.isUnconfirmed == true } else emptyList()
