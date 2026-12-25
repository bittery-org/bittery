package com.bittery.mobile.ui.vaults

import android.content.res.Resources
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VaultProjectionRole
import com.bittery.mobile.core.protocol.VaultProjectionType
import com.bittery.mobile.ui.peopleWord

fun firstNameOf(name: String) = name.substringBefore(' ').ifEmpty { name }

/** How many see a Vault. For a moment a new one names nobody, and then it is whoever made it. */
val VaultProjection.peopleCount get() = members.size.coerceAtLeast(1)

val VaultProjection.isWritable get() = role != VaultProjectionRole.ReadOnly

val VaultProjection.isOwned get() = role == VaultProjectionRole.Owner

/** Whoever manages a Vault decides who sees it and how it looks. */
val VaultProjection.isManaged get() = isOwned || role == VaultProjectionRole.Admin

val VaultProjection.isShared get() = vaultType == VaultProjectionType.Team

/** "For you, Jonas and 3 more". */
fun Resources.seenBy(vault: VaultProjection): String {
	if (vault.peopleCount == 1) return getString(R.string.vault_seen_by_you)
	return getString(R.string.vault_for, peopleWord(vault.members.map { if (it.isYou) getString(R.string.you) else firstNameOf(it.name) }, shown = 2))
}

/** Whoever looks after a Vault, besides the person who asks. */
val VaultProjection.host: String?
	get() {
		val others = members.filter { !it.isYou }
		return (others.find { it.role == VaultProjectionRole.Owner } ?: others.find { it.role == VaultProjectionRole.Admin })?.name
	}
