import net.fabricmc.loom.api.LoomGradleExtensionAPI

plugins {
    java
    // On the build classpath for both variants; applied below per Minecraft version.
    id("net.fabricmc.fabric-loom-remap") apply false
}

/** 26.1 and newer ship unobfuscated: no mappings, no remapping, plain dependency configurations. */
val unobfuscated = sc.current.parsed >= "26.1"
apply(plugin = if (unobfuscated) "net.fabricmc.fabric-loom" else "net.fabricmc.fabric-loom-remap")
val loom = the<LoomGradleExtensionAPI>()

version = "${sc.properties["mod.version"]}+${sc.current.version}"
base.archivesName = sc.properties["mod.id"]

/** The Java version this Minecraft version runs on; the jar targets it. */
val requiredJava: JavaVersion = when {
    sc.current.parsed >= "26.1" -> JavaVersion.VERSION_25
    sc.current.parsed >= "1.20.5" -> JavaVersion.VERSION_21
    sc.current.parsed >= "1.18" -> JavaVersion.VERSION_17
    sc.current.parsed >= "1.17" -> JavaVersion.VERSION_16
    else -> JavaVersion.VERSION_1_8
}

/**
 * The JDK that compiles it: the installed JDK 21 can target Java 8–21 with --release; only the
 * 26.x builds need JDK 25. This avoids downloading a JDK per Java version.
 */
val compilerJava: Int = if (requiredJava >= JavaVersion.VERSION_25) 25 else 21

repositories {
    exclusiveContent {
        forRepository { maven("https://api.modrinth.com/maven") { name = "Modrinth" } }
        filter { includeGroup("maven.modrinth") }
    }
}

dependencies {
    "minecraft"("com.mojang:minecraft:${sc.current.version}")
    // Mojang's official names on obfuscated versions, so the code reads the same on every version.
    if (!unobfuscated) "mappings"(loom.officialMojangMappings())

    val mod = if (unobfuscated) "implementation" else "modImplementation"
    mod("net.fabricmc:fabric-loader:${sc.properties["deps.fabric_loader"]}")
    mod("maven.modrinth:malilib:${sc.properties["deps.malilib"]}")
    mod("maven.modrinth:litematica:${sc.properties["deps.litematica"]}")

    testImplementation("org.junit.jupiter:junit-jupiter:5.11.4")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

loom.runConfigs.all {
    isIdeConfigGenerated = false
    runDir = "../../run"
    // For dev clients: point the mod at a throwaway library's connection.json.
    providers.environmentVariable("SCHEMATIC_VAULT_CONNECTION").orNull?.let { vmArg("-Dschematicvault.connection=$it") }
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(compilerJava)
    }
}

/** The finished mod jar: remapped on obfuscated versions, the plain jar on 26.x. */
val modJar = tasks.named<org.gradle.api.tasks.bundling.AbstractArchiveTask>(if (unobfuscated) "jar" else "remapJar")

tasks {
    withType<JavaCompile>().configureEach {
        options.release = requiredJava.majorVersion.toInt()
        options.encoding = "UTF-8"
    }

    test {
        useJUnitPlatform()
    }

    processResources {
        val props = mapOf(
            "id" to sc.properties["mod.id"],
            "name" to sc.properties["mod.name"],
            "version" to sc.properties["mod.version"],
            "minecraft" to sc.properties["mod.mc_compat"],
            "java" to requiredJava.majorVersion,
        )
        // Plain local values only: closures must not reach into the build script (configuration cache).
        val mixinProps = mapOf("java" to "JAVA_${requiredJava.majorVersion}")
        inputs.properties(props)
        inputs.properties(mixinProps)
        filesMatching("fabric.mod.json") { expand(props) }
        filesMatching("*.mixins.json") { expand(mixinProps) }
    }

    register<Copy>("buildAndCollect") {
        group = "build"
        description = "Builds this version's jar and copies it to build/libs/all/"
        from(modJar.flatMap { it.archiveFile })
        into(rootProject.layout.buildDirectory.dir("libs/all"))
    }
}
