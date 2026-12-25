package com.bittery.mobile.ui

import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.CustomField
import com.bittery.mobile.core.protocol.CustomFieldKind
import com.bittery.mobile.core.protocol.ItemAuthor
import com.bittery.mobile.core.protocol.ItemProjection
import com.bittery.mobile.core.protocol.ItemProjectionStatus
import com.bittery.mobile.core.protocol.OwnVersion
import com.bittery.mobile.core.protocol.PublicItemDraft
import com.bittery.mobile.core.protocol.PublicLoginItemData
import com.bittery.mobile.ui.items.unsaved.differingFields
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Test

class VersionFieldsTest {
	private fun login(password: String, pin: String?) =
		PublicItemDraft.Login(
			PublicLoginItemData(title = "Bank", username = "lena", password = password, customFields = listOfNotNull(pin?.let { CustomField("1", "PIN", CustomFieldKind.Password, it) })),
		)

	@Test
	fun `only what differs is shown, in the order of an open Item, and what nobody can see is said`() {
		val item =
			ItemProjection(
				accountId = "lena",
				changedBy = ItemAuthor.Member("Jonas Brandt"),
				createdAt = "",
				data = login("theirs", pin = null),
				favorite = false,
				hasTotp = true,
				itemId = "bank",
				ownVersion = OwnVersion(changedAt = "", data = login("mine", pin = "1234"), differs = listOf("customFields", "newerField", "totpSecret", "password"), hasTotp = true, operationId = "1"),
				status = ItemProjectionStatus.Failed,
				updatedAt = "",
				vaultId = "home",
			)
		val fields = item.differingFields(PlainWords, Locale.GERMAN)
		assertEquals(listOf("password", "totpSecret", "customFields", "newerField"), fields.map { it.name })
		assertEquals(listOf("mine", "theirs"), fields[0].let { listOf(it.own, it.theirs) })
		assertEquals("the key is in no list", listOf("${R.string.version_own_differs}", "${R.string.version_theirs_differs}"), fields[1].let { listOf(it.own, it.theirs) })
		assertEquals(listOf("PIN: 1234", "${R.string.version_nothing}"), fields[2].let { listOf(it.own, it.theirs) })
		assertEquals(listOf(true, false, true, false), fields.map { it.isSecret })
	}
}
