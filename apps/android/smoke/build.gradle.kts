plugins { alias(libs.plugins.android.test) }

// It has a process of its own and knows only what somebody sees, so it runs on the app exactly as it is published.
android {
	namespace = "com.bittery.smoke"
	compileSdk {
		version = release(37) { minorApiLevel = 2 }
	}
	defaultConfig {
		minSdk = 30
		targetSdk = 37
		testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
	}
	targetProjectPath = ":app"
	experimentalProperties["android.experimental.self-instrumenting"] = true
	// Nobody publishes the test itself.
	buildTypes.register("release") { signingConfig = signingConfigs.getByName("debug") }
}

androidComponents.beforeVariants { it.enable = it.buildType == "release" }

dependencies {
	implementation(libs.android.test.runner)
	implementation(libs.android.test.junit)
	implementation(libs.android.test.uiautomator)
}
