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
		// The Kotlin part of rustls-platform-verifier. Its project publishes it only on GitHub, which is often too busy, so
		// it lies here. A new version comes from the branch `maven-archive` there. Nothing else may come from this folder.
		exclusiveContent {
			forRepository {
				maven(rootDir.resolve("maven"))
			}
			filter { includeGroup("org.rustls") }
		}
	}
}

rootProject.name = "bittery-android"
include(":app", ":smoke")
