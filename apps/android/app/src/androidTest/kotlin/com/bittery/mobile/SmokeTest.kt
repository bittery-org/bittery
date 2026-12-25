package com.bittery.mobile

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

	/** The page before has a field as well, so [headline] says that this one is there. */
	private fun write(headline: String, text: String) {
		see(By.text(headline))
		see(By.clazz("android.widget.EditText")).text = text
	}

	@Test
	fun somebodySignsInMakesALoginAndFindsItAgain() {
		val server = given.getString("server")
		assumeTrue("No Server was named", server != null)
		val password = checkNotNull(given.getString("password"))
		val context = InstrumentationRegistry.getInstrumentation().targetContext
		context.startActivity(checkNotNull(context.packageManager.getLaunchIntentForPackage(context.packageName)))

		write("Where is your Bittery?", checkNotNull(server))
		press("Continue")
		if (server.startsWith("http://")) {
			press("Allow insecure HTTP for this account")
			press("Continue")
		}
		write("Welcome back", checkNotNull(given.getString("email")))
		press("Continue")
		write("Your Secret Key", checkNotNull(given.getString("secretKey")))
		press("Continue")
		write("Finally, your password", password)
		press("Sign in")

		val title = "Smoke ${System.currentTimeMillis()}"
		see(By.desc("New item")).click()
		see(By.clazz("android.widget.EditText")).text = title
		press("Save")
		see(By.textContains(title))

		see(By.descContains("account and settings")).click()
		press("Lock Bittery")
		see(By.clazz("android.widget.EditText")).text = password
		press("Unlock")
		see(By.textContains(title))
	}
}
