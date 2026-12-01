pluginManagement {
    repositories {
        mavenCentral()
        gradlePluginPortal() // Stonecutter
        maven("https://maven.fabricmc.net/") // Loom
    }
    plugins {
        // Both ids come from the same artifact (net.fabricmc:fabric-loom). The plain one is for
        // unobfuscated Minecraft (26.1+), the remap one for obfuscated versions (<= 1.21.11).
        id("net.fabricmc.fabric-loom") version "1.19.6"
        id("net.fabricmc.fabric-loom-remap") version "1.19.6"
    }
}

plugins {
    // One codebase, one jar per Minecraft version (https://stonecutter.kikugie.dev)
    id("dev.kikugie.stonecutter") version "0.10"
    // Lets Gradle fetch the JDK 25 needed for the 26.x builds
    id("org.gradle.toolchains.foojay-resolver-convention") version "1.0.0"
}

stonecutter {
    create(rootProject) {
        // The last release of each version line, as chosen for this project.
        versions("1.16.5", "1.17.1", "1.18.2", "1.19.4", "1.20.6", "1.21.11", "26.1.2", "26.2", "26.3")
        vcsVersion = "26.2"
    }
}

rootProject.name = "schematic-vault-mod"
