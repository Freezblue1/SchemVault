stonecutter active "26.2"

// Builds every version and collects the jars into build/libs/all/.
tasks.register("buildAll") {
    group = "build"
    description = "Builds the mod for every Minecraft version and collects the jars in build/libs/all/"
    dependsOn(stonecutter.tasks.named("buildAndCollect"))
}
