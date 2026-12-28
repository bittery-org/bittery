package com.bittery.mobile.ui

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.lifecycle.ViewModelStore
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
import com.bittery.mobile.ui.outside.nameOfServer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.delay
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
		val searched = mutableListOf<String>()
		var beforeAnswer: suspend () -> Unit = {}

		override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
			beforeAnswer()
			val answer =
				when (request) {
					is RuntimeRequest.FindServer -> {
						searched += request.address
						RuntimeResponse.ServerSearched(
							when {
								"changed" in request.address -> ServerSearch.KeyChanged
								"closed" in request.address -> ServerSearch.Closed(hasSecret = "#k7qm-x2pd-9rtw-h4vz-c3nb" in request.address)
								"nas" in request.address && !request.insecureTransportConfirmed -> ServerSearch.NotEncrypted
								else -> ServerSearch.Found(sendsMail = false, serverUrl = "https://bittery.brandt.example")
							},
						)
					}
					is RuntimeRequest.ConfirmServerKey -> RuntimeResponse.ServerSearched(ServerSearch.Found(false, request.address))
					is RuntimeRequest.ReadSecretKeyHint -> RuntimeResponse.SecretKeyHintRead("A3-ABCDEF")
					is RuntimeRequest.ReadServerCode ->
						RuntimeResponse.ServerCodeRead(
							when {
								request.text.startsWith("https://") -> request.text
								'@' in request.text -> "https://bittery.brandt.example/open#k7qm-x2pd-9rtw-h4vz-c3nb"
								else -> null
							},
						)
					// The text of these kits is only the address on them.
					is RuntimeRequest.ReadEmergencyKit ->
						RuntimeResponse.EmergencyKitRead(
							if ('@' !in request.text) null
							else EmergencyKit(request.text, secretKey = KEY, serverUrl = "https://bittery.brandt.example/open#k7qm-x2pd-9rtw-h4vz-c3nb"),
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
	private val core = Brandts()
	private val model by lazy { SignInViewModel(core, null, { "home" in it && !isLocalNetworkAllowed }) { signedIn = it } }

	@Before fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

	@After fun tearDown() = Dispatchers.resetMain()

	@Test
	fun `a different server key needs a decision about that exact code`() {
		val link = "https://changed.example/open#k7qm-x2pd-9rtw-h4vz-c3nb?pin=" + "cd".repeat(32)
		runTest { assertTrue(model.readAddress(link)) }
		model.next()
		assertTrue(model.signIn.value.needsKeyConfirmation)
		assertEquals(SignInStep.Server, model.steps.last())
		model.confirmKey(true)
		model.next()
		assertEquals(SignInStep.Email, model.steps.last())
		assertEquals(link, model.signIn.value.serverUrl)
	}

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
		model.secretKey.text.setTextAndPlaceCursorAtEnd(KEY)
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
	fun `whoever has signed in is known, also when the page is gone before Core has answered`() = runTest {
		toTheKey()
		model.secretKey.text.setTextAndPlaceCursorAtEnd(KEY)
		model.next()
		val page = ViewModelStore().apply { put("page", model) }
		core.beforeAnswer = { delay(100) }
		model.masterPassword.setTextAndPlaceCursorAtEnd("richtig")
		model.next()
		page.clear()
		delay(200)
		assertEquals("lena", signedIn)
	}

	@Test
	fun `a closed Server says what is wrong with the address`() {
		for ((address, problem) in
			listOf(
				"closed.brandt.example" to R.string.closed_part_missing,
				"closed.brandt.example/open#k7qm-x2" to R.string.closed_cut_off,
				"closed.brandt.example/open#k7qm-x2pd-9rtw-h4vz-c3nb" to R.string.closed_refused,
			)) {
			model.address.setTextAndPlaceCursorAtEnd(address)
			model.next()
			assertEquals(address, problem, model.signIn.value.problem)
			assertEquals(listOf(SignInStep.Server), model.steps)
		}
	}

	@Test
	fun `the secret part of an address is neither shown nor compared`() {
		val whole = "https://nas.brandt.example:8443/bittery/open#k7qm-x2pd-9rtw-h4vz-c3nb"
		assertEquals("nas.brandt.example:8443/bittery", nameOfServer(whole))
		assertEquals("open.example/open", nameOfServer("https://open.example/open"))
		assertEquals("nas.brandt.example", hostOf("nas.brandt.example#k7qm:x2pd@9rtw"))
	}

	@Test
	fun `a server code passes the pin to Core and still asks for both secrets`() = runTest {
		val link = "https://bittery.brandt.example/open#k7qm-x2pd-9rtw-h4vz-c3nb?pin=" + "ab".repeat(32)
		assertTrue(model.readAddress(link))
		assertEquals("bittery.brandt.example", model.address.text.toString())
		model.next()
		assertEquals(link, core.searched.single())
		assertEquals(SignInStep.Email, model.steps.last())
		model.email.setTextAndPlaceCursorAtEnd("lena@brandt.example")
		model.next()
		assertEquals(SignInStep.SecretKey, model.steps.last())
		assertTrue(model.secretKey.text.text.isEmpty())
		assertTrue(model.secretKey.readCode("lena@brandt.example"))
		model.next()
		assertEquals(SignInStep.Password, model.steps.last())
		assertNull(signedIn)
	}

	@Test
	fun `a kit brings the whole address, and the field shows only the Server`() = runTest {
		assertFalse(model.readAddress("a shopping list"))
		assertTrue(model.readAddress("lena@brandt.example"))
		assertEquals("bittery.brandt.example", model.address.text.toString())
		model.next()
		assertEquals("https://bittery.brandt.example/open#k7qm-x2pd-9rtw-h4vz-c3nb", core.searched.last())
		model.back()
		model.address.setTextAndPlaceCursorAtEnd("bittery.brandt.example/")
		model.next()
		assertEquals("somebody wrote another one", "bittery.brandt.example/", core.searched.last())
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
		assertFalse(model.secretKey.readCode("a menu of a restaurant"))
		assertTrue(model.secretKey.readCode("jonas@brandt.example"))
		assertEquals("", model.secretKey.text.text.toString())
		assertEquals("jonas@brandt.example", model.secretKey.otherKit?.email)
		assertNull(model.secretKey.otherKit?.server)
		model.secretKey.answerOtherKit(false)
		assertEquals("", model.secretKey.text.text.toString())
		assertTrue(model.secretKey.readCode("lena@brandt.example"))
		assertEquals(KEY, model.secretKey.text.text.toString())
	}
}
