pluginManagement {
	repositories {
		google()
		mavenCentral()
		gradlePluginPortal()
	}
}

dependencyResolutionManagement {
	repositoriesMode = RepositoriesMode.FAIL_ON_PROJECT_REPOS
	repositories {
		google()
		mavenCentral()
		// The Kotlin part of rustls-platform-verifier. Nothing else may come from here.
		exclusiveContent {
			forRepository {
				maven("https://raw.githubusercontent.com/rustls/rustls-platform-verifier/maven-archive/android-release-support/maven")
			}
			filter { includeGroup("org.rustls") }
		}
	}
}

rootProject.name = "bittery-android"
include(":app", ":smoke")
