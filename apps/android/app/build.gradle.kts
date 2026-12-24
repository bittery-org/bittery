import org.gradle.process.ExecOperations

plugins {
	alias(libs.plugins.android.application)
	alias(libs.plugins.kotlin.compose)
	alias(libs.plugins.kotlin.serialization)
}

val repository = rootDir.resolve("../..")

android {
	namespace = "com.bittery.mobile"
	compileSdk {
		version = release(37) { minorApiLevel = 2 }
	}
	defaultConfig {
		applicationId = "com.bittery.mobile"
		minSdk = 30
		targetSdk = 37
		versionCode = 1
		versionName = "0.5.2"
	}
	buildTypes {
		debug {
			// Beside the real app, so its data stays apart.
			applicationIdSuffix = ".debug"
		}
		release {
			isMinifyEnabled = true
			isShrinkResources = true
			proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
		}
	}
	androidResources {
		generateLocaleConfig = true
	}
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
		val crate = arrayOf("--package", "bittery-client-native", "--features", "bindgen")
		cargo("rustc", *crate, "--lib", "--crate-type", "cdylib")
		val name = System.mapLibraryName("bittery_client_native")
		val built = runtime.get().file("target/debug/$name")
		files.copy {
			from(built)
			into(library)
		}
		cargo(
			"run", *crate, "--bin", "uniffi-bindgen", "--",
			"generate", built.asFile.path, "--language", "kotlin", "--no-format", "--out-dir", kotlin.get().asFile.path,
		)
	}
}

val hostCore = tasks.register<HostCore>("hostCore") {
	runtime = repository.resolve("packages/client-runtime")
	crates.from(
		fileTree(repository.resolve("packages/client-runtime")) {
			include("Cargo.*", "crates/**/*.rs", "crates/**/*.toml", "crates/**/*.dat", "crates/**/*.txt")
		},
		fileTree(repository.resolve("packages/crypto/core/crates")) { include("**/*.rs", "**/*.toml") },
	)
	library = layout.buildDirectory.dir("host-core")
}

tasks.withType<Test>().configureEach {
	val library = hostCore.flatMap { it.library }
	inputs.dir(library)
	jvmArgumentProviders += CommandLineArgumentProvider { listOf("-Djna.library.path=${library.get().asFile}") }
	// The address of a real Server. Without one, the tests that need it are skipped.
	providers.environmentVariable("BITTERY_TEST_SERVER").orNull?.let { environment("BITTERY_TEST_SERVER", it) }
}

androidComponents.onVariants { variant ->
	variant.sources.kotlin?.addGeneratedSourceDirectory(hostCore, HostCore::kotlin)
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
	implementation(variantOf(libs.jna) { artifactType("aar") })
	testImplementation(libs.junit)
	testImplementation(libs.jna)
	testImplementation(libs.coroutines.test)
}
