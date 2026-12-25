package com.bittery.mobile.ui.vaults

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.bittery.mobile.core.protocol.VaultMemberProjection
import com.bittery.mobile.core.protocol.VaultProjection

/** Where the IDs stay when the app ends. */
interface KeptIds {
	fun read(name: String): Set<String>

	fun write(name: String, ids: Set<String>)
}

private const val REFUSED_KEYS = "refusedVaultKeys"
private const val KNOWN_MEMBERS = "knownMembers"

/** What this phone remembers about Vaults, so that no question begins again and none is forgotten. */
class VaultMemory(private val kept: KeptIds) {
	private var refused by mutableStateOf(kept.read(REFUSED_KEYS))
	private var known by mutableStateOf(kept.read(KNOWN_MEMBERS))

	/** Somebody has said that nobody they know made this key. Core saves nothing with it either way. */
	fun isRefused(keyId: String) = keyId in refused

	fun setRefused(keyId: String, isRefused: Boolean) {
		refused = if (isRefused) refused + keyId else refused - keyId
		kept.write(REFUSED_KEYS, refused)
	}

	/**
	 * Whoever came into the Vault while its key was to be replaced. The new key would go to them as well, so
	 * whoever replaces it has to see them first. Only a Vault that still needs its new key can have some.
	 */
	fun strangersIn(vault: VaultProjection): List<VaultMemberProjection> {
		if (!vault.keyRotationDue || known.none { it.startsWith("${vault.vaultId}/") }) return emptyList()
		return vault.members.filter { "${vault.vaultId}/${it.userId}" !in known }
	}

	/** These people were in the list when somebody decided to replace the key. */
	fun rememberKnown(vault: VaultProjection) = changeKnown(vault.vaultId, vault.members.map { "${vault.vaultId}/${it.userId}" })

	/** The person has looked at the list. */
	fun acceptStrangers(vaultId: String) = changeKnown(vaultId, emptyList())

	private fun changeKnown(vaultId: String, now: List<String>) {
		known = known.filterNot { it.startsWith("$vaultId/") }.toSet() + now
		kept.write(KNOWN_MEMBERS, known)
	}
}
