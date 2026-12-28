package com.bittery.mobile.ui

import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.FakeCore
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.ui.settings.SettingsViewModel
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ServerRoutesTest {
	@Test fun onlyTheHostFromCoreReachesThePermissionCheck() = runTest {
		val hosts = mutableListOf<String>()
		val approved = "https://home.test/open#fixture"
		val core = object : CoreClient by FakeCore() {
			override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
				check(request is RuntimeRequest.InspectServerRoute)
				if (request.address != approved) {
					return RuntimeOutcome.Failed(RuntimeError(RuntimeErrorCode.AuthenticationUnavailable, "invalid"))
				}
				return RuntimeOutcome.Succeeded(RuntimeResponse.ServerRouteHost("home.test"))
			}
		}
		val model = SettingsViewModel(core, "one")
		var text = "malformed fixture"
		assertNull(model.prepareRoute(text) { hosts += it; true })
		text = approved
		val permission = model.prepareRoute(text) { hosts += it; text = "changed"; true }
		assertEquals(listOf("home.test"), hosts)
		assertEquals("changed", text)
		assertEquals(approved, permission?.address)
		assertEquals(true, permission?.needsPermission)
	}
}
