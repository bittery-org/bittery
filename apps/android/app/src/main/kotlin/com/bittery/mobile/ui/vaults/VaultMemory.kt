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

	/**
	 * Whoever came into the Vault while its key was to be replaced. The new key would go to them as well, so
	 * whoever replaces it has to see them first. Only a Vault that still needs its new key can have some.
	 */
	fun strangersIn(vault: VaultProjection): List<VaultMemberProjection> {
		if (!vault.keyRotationDue || notes.none { it.startsWith(known(vault.vaultId)) }) return emptyList()
		return vault.members.filter { known(vault.vaultId) + it.userId !in notes }
	}

	/** These people were in the list when somebody decided to replace the key. */
	fun rememberKnown(vault: VaultProjection) = change { without(vault.vaultId) + vault.members.map { known(vault.vaultId) + it.userId } }

	/** The person has looked at the list. */
	fun acceptStrangers(vaultId: String) = change { without(vaultId) }

	private fun known(vaultId: String) = "known/$vaultId/"

	private fun Set<String>.without(vaultId: String) = filterNot { it.startsWith(known(vaultId)) }.toSet()
}
