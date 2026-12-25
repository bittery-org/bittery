package com.bittery.mobile.ui

import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemProjectionStatus
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.VaultColor
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VaultProjectionRole
import com.bittery.mobile.core.protocol.VaultProjectionType
import com.bittery.mobile.core.protocol.WritableVaultProjection
import com.bittery.mobile.ui.items.elsewhere
import org.junit.Assert.assertEquals
import org.junit.Test

class DestinationTest {
	private val item = ListedItem(category = ItemCategory.Login, favorite = false, itemId = "shop", status = ItemProjectionStatus.Authoritative, steps = emptyList(), title = "Shop", vaultId = "lenas")

	private fun of(accountId: String, vaultId: String) =
		WritableVaultProjection(accountId, VaultColor.Blue, members = emptyList(), name = vaultId, role = VaultProjectionRole.Member, vaultId = vaultId, vaultType = VaultProjectionType.Team)

	private fun here(vaultId: String) =
		VaultProjection(keyRotationDue = false, color = VaultColor.Blue, members = emptyList(), name = vaultId, role = VaultProjectionRole.Owner, vaultId = vaultId, vaultType = VaultProjectionType.Team)

	@Test
	fun `a Vault that two open Accounts share stands there once, and the others belong to their Account`() {
		val writable = listOf(of("lena", "lenas"), of("lena", "family"), of("jonas", "family"), of("jonas", "lenas"), of("jonas", "work"), of("mila", "work"))
		val found = elsewhere("lena", item, listOf(here("lenas"), here("family")), writable).map { it.accountId to it.vaultId }
		assertEquals(listOf("jonas" to "work", "mila" to "work"), found)
	}
}
