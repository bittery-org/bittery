import java.io.ByteArrayOutputStream
import org.gradle.process.ExecOperations

plugins {
	alias(libs.plugins.android.application)
	alias(libs.plugins.kotlin.compose)
	alias(libs.plugins.kotlin.serialization)
}

val repository = rootDir.resolve("../..")

/** One of them is enough for the phone or emulator at hand: -Pabis=arm64-v8a */
val phoneAbis = providers.gradleProperty("abis").getOrElse("arm64-v8a,x86_64").split(",")

/** `scripts/sync-version.mjs` writes it. */
val bitteryVersion = "0.7.0"

/** The key of a release stays outside of the repository. Without it the release is not signed. */
val releaseKey = providers.environmentVariable("BITTERY_ANDROID_KEYSTORE").orNull

android {
	namespace = "com.bittery.mobile"
	compileSdk {
		version = release(37) { minorApiLevel = 2 }
	}
	ndkVersion = "28.2.13676358"
	defaultConfig {
		applicationId = "com.bittery.mobile"
		minSdk = 30
		targetSdk = 37
		// 1.2.3 is 1002003, so a newer version always has the higher number.
		versionCode = bitteryVersion.split(".").fold(0) { sum, part -> sum * 1_000 + part.toInt() }
		versionName = bitteryVersion
		testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
	}
	// JNA brings its library for more kinds of phones than Core is built for.
	defaultConfig.ndk.abiFilters += phoneAbis
	if (releaseKey != null)
		signingConfigs.register("release") {
			storeFile = file(releaseKey)
			storePassword = System.getenv("BITTERY_ANDROID_KEYSTORE_PASSWORD")
			keyAlias = System.getenv("BITTERY_ANDROID_KEY_ALIAS")
			keyPassword = System.getenv("BITTERY_ANDROID_KEY_PASSWORD")
		}
	buildTypes {
		debug {
			// Beside the real app, so its data stays apart.
			applicationIdSuffix = ".debug"
		}
		release {
			signingConfig = signingConfigs.findByName("release")
			isMinifyEnabled = true
			isShrinkResources = true
			proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
		}
	}
	androidResources {
		generateLocaleConfig = true
	}
	// Somebody can choose the other language in the app, so it always comes along.
	bundle.language.enableSplit = false
	buildFeatures {
		compose = true
		buildConfig = true
	}
	lint {
		warningsAsErrors = true
		// The texts are those of the Web, and R8 leaves out what no screen shows.
		disable += listOf("UnusedResources", "Typos", "TypographyEllipsis", "TypographyDashes", "TypographyQuotes")
		// A new version is a decision, not a broken build.
		disable += listOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
		// x86_64 is there, but Lint does not look into `phoneAbis`.
		disable += "ChromeOsAbiSupport"
		// Bittery answers for passkeys and asks nobody for one, so it needs no Google Play services.
		disable += "CredentialDependency"
	}
	sourceSets["main"].kotlin.directories +=
		repository.resolve("packages/client-runtime/generated/runtime-protocol/kotlin").path
}

/** Texts, tokens, signs and fonts from the packages that the Web uses. */
abstract class SharedResources : DefaultTask() {
	@get:InputFile
	@get:PathSensitive(PathSensitivity.NONE)
	abstract val script: RegularFileProperty

	@get:InputFiles
	@get:PathSensitive(PathSensitivity.RELATIVE)
	abstract val shared: ConfigurableFileCollection

	@get:InputDirectory
	@get:PathSensitive(PathSensitivity.RELATIVE)
	abstract val sources: DirectoryProperty

	@get:OutputDirectory
	abstract val res: DirectoryProperty

	@get:OutputDirectory
	abstract val kotlin: DirectoryProperty

	@get:Inject
	abstract val exec: ExecOperations

	@TaskAction
	fun write() {
		exec.exec {
			commandLine(
				"node",
				script.get(),
				res.get(),
				kotlin.get(),
				sources.get(),
			)
		}
	}
}

val sharedResources = tasks.register<SharedResources>("sharedResources") {
	script = repository.resolve("scripts/generate-mobile-resources.mjs")
	shared.from(
		repository.resolve("packages/i18n/messages"),
		repository.resolve("packages/ui/src/tokens.css"),
		repository.resolve("packages/ui/src/fonts"),
		repository.resolve("packages/ui/src/components/wordmark.tsx"),
		repository.resolve("packages/ui/package.json"),
	)
	sources = layout.projectDirectory.dir("src/main/kotlin")
}

/**
 * The native crate for this computer. Its library is what the JVM tests load, and UniFFI reads the Kotlin
 * bindings out of it.
 */
abstract class HostCore : DefaultTask() {
	@get:InputFiles
	@get:PathSensitive(PathSensitivity.RELATIVE)
	abstract val crates: ConfigurableFileCollection

	@get:Internal
	abstract val runtime: DirectoryProperty

	@get:OutputDirectory
	abstract val library: DirectoryProperty

	@get:OutputDirectory
	abstract val kotlin: DirectoryProperty

	@get:Inject
	abstract val exec: ExecOperations

	@get:Inject
	abstract val files: FileSystemOperations

	private fun cargo(vararg arguments: String) {
		exec.exec {
			workingDir(runtime.get())
			commandLine("cargo", *arguments)
		}
	}

	@TaskAction
	fun build() {
		cargo("rustc", "--package", "bittery-client-native", "--features", "mobile", "--lib", "--crate-type", "cdylib")
		val name = System.mapLibraryName("bittery_client_native")
		val built = runtime.get().file("target/debug/$name")
		files.copy {
			from(built)
			into(library)
		}
		cargo(
			"run", "--package", "uniffi-bindgen", "--",
			"generate", built.asFile.path, "--language", "kotlin", "--no-format", "--out-dir", kotlin.get().asFile.path,
		)
	}
}

val nativeCrates = files(
	fileTree(repository.resolve("packages/client-runtime")) {
		include("Cargo.*", "crates/**/*.rs", "crates/**/*.toml", "crates/**/*.dat", "crates/**/*.txt")
	},
	fileTree(repository.resolve("packages/crypto/core/crates")) { include("**/*.rs", "**/*.toml") },
	repository.resolve("packages/crypto/kdf-policy.json"),
)

val hostCore = tasks.register<HostCore>("hostCore") {
	runtime = repository.resolve("packages/client-runtime")
	crates.from(nativeCrates)
	library = layout.buildDirectory.dir("host-core")
}

/** The native crate for phones, and in x86 for the emulators of a CI. */
abstract class PhoneCore : DefaultTask() {
	@get:InputFiles
	@get:PathSensitive(PathSensitivity.RELATIVE)
	abstract val crates: ConfigurableFileCollection

	/** Prints the flags that keep the folders of this computer out of the library. */
	@get:InputFile
	@get:PathSensitive(PathSensitivity.NONE)
	abstract val plainPaths: RegularFileProperty

	@get:Input
	abstract val abis: ListProperty<String>

	/**
	 * For a check and not for people: built in much less time, and larger. The crates of others stay as they
	 * are, so both ways take them out of the same cache.
	 */
	@get:Input
	abstract val quick: Property<Boolean>

	@get:Internal
	abstract val runtime: DirectoryProperty

	@get:Internal
	abstract val ndk: DirectoryProperty

	@get:OutputDirectory
	abstract val libraries: DirectoryProperty

	@get:Inject
	abstract val exec: ExecOperations

	@TaskAction
	fun build() {
		val flags = ByteArrayOutputStream()
		exec.exec {
			commandLine("sh", plainPaths.get())
			standardOutput = flags
		}
		val quickly = listOf("bittery-client-core", "bittery-crypto-core")
			.flatMap { listOf("--config", "profile.mobile.package.$it.codegen-units=16") } +
			listOf("--", "-C", "lto=thin", "-C", "codegen-units=16")
		exec.exec {
			workingDir(runtime.get())
			environment("ANDROID_NDK_HOME", ndk.get().asFile.path)
			// Not RUSTFLAGS, which would take the place of those in `.cargo/config.toml`.
			for (target in listOf("AARCH64", "X86_64")) environment("CARGO_TARGET_${target}_LINUX_ANDROID_RUSTFLAGS", flags.toString().trim())
			commandLine(
				listOf("cargo", "ndk", "--platform", "30", "--output-dir", libraries.get().asFile.path) +
					abis.get().flatMap { listOf("--target", it) } +
					listOf("rustc", "--package", "bittery-client-native", "--features", "mobile") +
					listOf("--lib", "--crate-type", "cdylib", "--profile", "mobile") +
					(if (quick.get()) quickly else emptyList()),
			)
		}
	}
}

val phoneCore = tasks.register<PhoneCore>("phoneCore") {
	runtime = repository.resolve("packages/client-runtime")
	crates.from(nativeCrates, repository.resolve(".cargo/config.toml"))
	plainPaths = repository.resolve("packages/crypto/core/plain-paths.sh")
	abis.set(phoneAbis)
	quick = providers.gradleProperty("quick").isPresent
	ndk = androidComponents.sdkComponents.ndkDirectory
}

tasks.withType<Test>().configureEach {
	val library = hostCore.flatMap { it.library }
	inputs.dir(library)
	// Pages with fields, which the Extension reads as well.
	inputs.file(repository.resolve("apps/extension/tests/lib/login-fields.json"))
	jvmArgumentProviders += CommandLineArgumentProvider { listOf("-Djna.library.path=${library.get().asFile}") }
	// The address of a real Server. Without one, the tests that need it are skipped.
	providers.environmentVariable("BITTERY_TEST_SERVER").orNull?.let {
		environment("BITTERY_TEST_SERVER", it)
		// Gradle does not know what the Server does, so an old result says nothing.
		outputs.upToDateWhen { false }
	}
}

androidComponents.onVariants { variant ->
	variant.sources.kotlin?.addGeneratedSourceDirectory(hostCore, HostCore::kotlin)
	variant.sources.jniLibs?.addGeneratedSourceDirectory(phoneCore, PhoneCore::libraries)
	variant.sources.res?.addGeneratedSourceDirectory(sharedResources, SharedResources::res)
	variant.sources.kotlin?.addGeneratedSourceDirectory(sharedResources, SharedResources::kotlin)
}

dependencies {
	implementation(platform(libs.compose.bom))
	implementation(libs.compose.foundation)
	implementation(libs.compose.material3)
	implementation(libs.activity.compose)
	implementation(libs.lifecycle.compose)
	implementation(libs.lifecycle.viewmodel.compose)
	implementation(libs.lifecycle.viewmodel.navigation3)
	implementation(libs.navigation3.ui)
	implementation(libs.serialization.json)
	implementation(libs.coroutines.android)
	implementation(libs.camera.camera2)
	implementation(libs.camera.compose)
	implementation(libs.camera.lifecycle)
	implementation(libs.zxing)
	implementation(libs.autofill)
	implementation(libs.credentials)
	implementation(libs.rustls.verifier)
	implementation(variantOf(libs.jna) { artifactType("aar") })
	testImplementation(libs.junit)
	testImplementation(libs.jna)
	testImplementation(libs.coroutines.test)
	androidTestImplementation(libs.android.test.runner)
	androidTestImplementation(libs.android.test.junit)
	androidTestImplementation(libs.android.test.uiautomator)
}
