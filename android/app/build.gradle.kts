plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val releaseVersionName: String = (project.findProperty("versionName") as String?) ?: "0.1.0"
val releaseVersionCode: Int =
    (project.findProperty("versionCode") as String?)?.toIntOrNull() ?: 1

android {
    namespace = "com.onebadapp.hole"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.onebadapp.hole"
        minSdk = 29
        targetSdk = 35
        versionCode = releaseVersionCode
        versionName = releaseVersionName
        manifestPlaceholders["screenOrientation"] = "fullSensor"
    }

    buildFeatures {
        buildConfig = true
    }

    flavorDimensions += "app"

    productFlavors {
        create("hole") {
            dimension = "app"
            applicationId = "com.onebadapp.hole"
            resValue("string", "app_name", "How Deep Is This Hole?")
            buildConfigField("String", "START_PATH", "\"hole/index.html\"")
            buildConfigField("String", "BG_COLOR", "\"#111316\"")
            buildConfigField("boolean", "ENABLE_ACCEL_SENSOR", "true")
            manifestPlaceholders["screenOrientation"] = "fullSensor"
        }
        create("iscale") {
            dimension = "app"
            applicationId = "com.onebadapp.iscale"
            resValue("string", "app_name", "iScale")
            buildConfigField("String", "START_PATH", "\"iscale/index.html\"")
            buildConfigField("String", "BG_COLOR", "\"#FFFFFF\"")
            buildConfigField("boolean", "ENABLE_ACCEL_SENSOR", "false")
            manifestPlaceholders["screenOrientation"] = "sensorLandscape"
        }
        create("ibeltbuckle") {
            dimension = "app"
            applicationId = "com.onebadapp.ibeltbuckle"
            resValue("string", "app_name", "iBeltBuckle")
            buildConfigField("String", "START_PATH", "\"ibeltbuckle/index.html\"")
            buildConfigField("String", "BG_COLOR", "\"#000000\"")
            buildConfigField("boolean", "ENABLE_ACCEL_SENSOR", "false")
            manifestPlaceholders["screenOrientation"] = "sensorLandscape"
        }
        create("birthday") {
            dimension = "app"
            applicationId = "com.onebadapp.birthday"
            resValue("string", "app_name", "Is It My Birthday?")
            buildConfigField("String", "START_PATH", "\"birthday/index.html\"")
            buildConfigField("String", "BG_COLOR", "\"#C5CCD4\"")
            buildConfigField("boolean", "ENABLE_ACCEL_SENSOR", "false")
            manifestPlaceholders["screenOrientation"] = "portrait"
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // Android requires a signature to install APKs; use the ephemeral debug
            // signing config by default so no custom keystore/secrets are required.
            signingConfig = signingConfigs.getByName("debug")
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }
}

val syncWebAssets by tasks.registering(Sync::class) {
    val distDir = rootProject.file("../web/dist")
    from(distDir)
    into(layout.projectDirectory.dir("src/main/assets/www"))
    doFirst {
        if (!distDir.exists()) {
            throw GradleException("Missing web/dist/. Run ./scripts/build-web.sh first.")
        }
    }
}

tasks.named("preBuild") {
    dependsOn(syncWebAssets)
}

dependencies {
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("androidx.webkit:webkit:1.12.1")
}
