import groovy.json.JsonSlurper

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val release = (JsonSlurper().parse(file("../../package.json")) as Map<*, *>)["version"] as String

android {
    namespace = "app.lapcontrols"
    compileSdk = 35
    defaultConfig {
        applicationId = "app.lapcontrols"
        minSdk = 29
        targetSdk = 35
        versionName = release
        versionCode = release.split(".").fold(0) { sum, part -> sum * 1000 + part.toInt() }
    }
    buildTypes.getByName("release") {
        isMinifyEnabled = true
        isShrinkResources = true
        proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
        // the test key; tools/build-apk.sh puts the real signature in its place, so that Gradle never has the password
        signingConfig = signingConfigs.getByName("debug")
    }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    kotlinOptions { jvmTarget = "17" }
}

// the panel is the website's own: one copy, packed in at build time
val panel = tasks.register<Sync>("panel") { from("../../panel"); into(layout.buildDirectory.dir("assets/panel")) }
android.sourceSets.getByName("main").assets.srcDir(layout.buildDirectory.dir("assets"))
tasks.named("preBuild") { dependsOn(panel) }
