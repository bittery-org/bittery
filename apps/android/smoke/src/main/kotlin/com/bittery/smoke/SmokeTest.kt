package com.bittery.smoke

import android.os.Bundle
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.BySelector
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith

private const val PATIENCE_MS = 30_000L
private const val QUESTION_MS = 5_000L

/**
 * The app as it is published, against a real Server: sign in, make a login, lock, unlock, find it again. It knows
 * only what somebody sees, so it also runs on the build that R8 has made. `apps/android/scripts/smoke-test.sh`
 * starts it, on a phone in English.
 */
@RunWith(AndroidJUnit4::class)
class SmokeTest {
	private val phone = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
	private val given: Bundle = InstrumentationRegistry.getArguments()

	private fun see(what: BySelector): UiObject2 = checkNotNull(phone.wait(Until.findObject(what), PATIENCE_MS)) { "Nobody sees $what" }

	private fun press(name: String) = see(By.text(name).enabled(true)).click()

	/** The page before has a field as well and may still fade away, so [name] says which one is meant. */
	private fun write(name: String, text: String) {
		see(By.clazz("android.widget.EditText").hasDescendant(By.desc(name))).text = text
	}

	@Test
	fun somebodySignsInMakesALoginAndFindsItAgain() {
		val server = given.getString("server")
		assumeTrue("No Server was named", server != null)
		val password = checkNotNull(given.getString("password"))
		phone.executeShellCommand("am start -W -n com.bittery.mobile/.MainActivity")

		write("Address", checkNotNull(server))
		press("Continue")
		// Only somebody whose Server is another machine is asked.
		phone.wait(Until.findObject(By.text("Allow insecure HTTP for this account")), QUESTION_MS)?.let { consent ->
			consent.click()
			press("Continue")
		}
		write("Email", checkNotNull(given.getString("email")))
		press("Continue")
		write("Secret Key", checkNotNull(given.getString("secretKey")))
		press("Continue")
		write("Master password", password)
		press("Sign in")

		val title = "Smoke ${System.currentTimeMillis()}"
		see(By.desc("New item")).click()
		write("Name", title)
		// It comes with the first answer of the Server.
		check(phone.wait(Until.gone(By.text("Choose a vault")), PATIENCE_MS)) { "No Vault came" }
		press("Save")
		see(By.textContains(title))
		// The new one is open, and the rest lies behind it.
		see(By.desc("Edit"))
		// Not the one of the phone: on a new phone the keyboard may come only now, and Android gives it that press.
		press("Back")

		see(By.descContains("account and settings")).click()
		press("Lock Bittery")
		write("Master password", password)
		press("Unlock")
		see(By.textContains(title))
	}
}
