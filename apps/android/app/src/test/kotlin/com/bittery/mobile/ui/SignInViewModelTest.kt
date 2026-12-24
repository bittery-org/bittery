package com.bittery.mobile.ui

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.EmergencyKit
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.ServerSearch
import com.bittery.mobile.platform.hostOf
import com.bittery.mobile.platform.isInLocalNetwork
import com.bittery.mobile.ui.outside.SignInStep
import com.bittery.mobile.ui.outside.SignInViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

private const val KEY = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2"

@OptIn(ExperimentalCoroutinesApi::class)
class SignInViewModelTest {
	/** The Server of the Brandts. It takes the password `richtig`, and `nas` has no encryption. */
	private class Brandts : CoreClient {
		override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
			val answer =
				when (request) {
					is RuntimeRequest.FindServer ->
						RuntimeResponse.ServerSearched(
							when {
								"nas" in request.address && !request.insecureTransportConfirmed -> ServerSearch.NotEncrypted
								else -> ServerSearch.Found(sendsMail = false, serverUrl = "https://bittery.brandt.example")
							},
						)
					is RuntimeRequest.ReadSecretKeyHint -> RuntimeResponse.SecretKeyHintRead("A3-ABCDEF")
					// The text of these kits is only the address on them.
					is RuntimeRequest.ReadEmergencyKit ->
						RuntimeResponse.EmergencyKitRead(
							if ('@' !in request.text) null
							else EmergencyKit(request.text, secretKey = KEY, serverUrl = "https://bittery.brandt.example/"),
						)
					is RuntimeRequest.SignIn ->
						if (request.masterPassword == "richtig") RuntimeResponse.SignedIn("lena", "user-lena")
						else return RuntimeOutcome.Failed(RuntimeError(RuntimeErrorCode.CredentialsRejected, ""))
					else -> error("not asked here: $request")
				}
			return RuntimeOutcome.Succeeded(answer)
		}

		override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = emptyFlow()
	}

	private var isLocalNetworkAllowed = false
	private var signedIn: String? = null
	private val model by lazy { SignInViewModel(Brandts(), null, { "home" in it && !isLocalNetworkAllowed }) { signedIn = it } }

	@Before fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

	@After fun tearDown() = Dispatchers.resetMain()

	private fun toTheKey() {
		model.address.setTextAndPlaceCursorAtEnd("bittery.brandt.example")
		model.next()
		model.email.setTextAndPlaceCursorAtEnd(" Lena@brandt.example")
		model.next()
		assertEquals(SignInStep.SecretKey, model.steps.last())
	}

	@Test
	fun `four questions, and a wrong password only asks for the password again`() {
		toTheKey()
		assertEquals("A3-ABCDEF", model.signIn.value.keyBegins)
		model.secretKey.setTextAndPlaceCursorAtEnd(KEY)
		model.next()
		model.masterPassword.setTextAndPlaceCursorAtEnd("falsch")
		model.next()
		assertEquals(R.string.sign_in_wrong, model.signIn.value.problem)
		assertEquals("", model.masterPassword.text.toString())
		assertEquals(SignInStep.Password, model.steps.last())
		model.masterPassword.setTextAndPlaceCursorAtEnd("richtig")
		model.next()
		assertEquals("lena", signedIn)
	}

	@Test
	fun `a way without encryption is only taken once somebody agrees`() {
		model.address.setTextAndPlaceCursorAtEnd("http://nas")
		model.next()
		assertTrue(model.signIn.value.needsConsent)
		assertEquals(listOf(SignInStep.Server), model.steps)
		model.allowPlainHttp(true)
		model.next()
		assertEquals(SignInStep.Email, model.steps.last())
	}

	@Test
	fun `a Server at home is only reached once Android allows it`() {
		model.address.setTextAndPlaceCursorAtEnd("home.brandt.example")
		model.next()
		assertTrue(model.signIn.value.asksForLocalNetwork)
		model.answerLocalNetwork(false)
		assertEquals(R.string.mobile_local_network_refused, model.signIn.value.problem)
		assertTrue(model.signIn.value.isLocalNetworkRefused)
		model.next()
		isLocalNetworkAllowed = true
		model.answerLocalNetwork(true)
		assertFalse(model.signIn.value.isLocalNetworkRefused)
		assertEquals(SignInStep.Email, model.steps.last())
	}

	@Test
	fun `an address at home is told from one in the internet`() = runTest {
		for (home in listOf("192.168.178.20:3000", "https://nas.fritz.box/bittery", "http://[fd00::20]:8443", "10.0.0.4", "bittery.local"))
			assertTrue(home, isInLocalNetwork(hostOf(home)))
		for (away in listOf("https://203.0.113.7/a", "localhost:3000", "[2001:db8::1]")) assertFalse(away, isInLocalNetwork(hostOf(away)))
	}

	@Test
	fun `the kit of somebody else is not used without a question`() = runTest {
		toTheKey()
		assertFalse(model.readCode("a menu of a restaurant"))
		assertTrue(model.readCode("jonas@brandt.example"))
		assertEquals("", model.secretKey.text.toString())
		assertEquals("jonas@brandt.example", model.signIn.value.otherKit?.email)
		assertNull(model.signIn.value.otherKit?.server)
		model.answerOtherKit(false)
		assertEquals("", model.secretKey.text.toString())
		assertTrue(model.readCode("lena@brandt.example"))
		assertEquals(KEY, model.secretKey.text.toString())
	}
}
