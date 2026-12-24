plugins {
    id("com.android.application")
}

android {
    namespace = "dev.breno5g.tama"
    compileSdk = 36

    defaultConfig {
        applicationId = "dev.breno5g.tama"
        minSdk = 31
        targetSdk = 36
        versionCode = 19
        versionName = "0.17.2"
    }

    // Only the release action has the key; without it, assembleRelease leaves the APK unsigned.
    val keystore = System.getenv("TAMA_KEYSTORE")
    if (keystore != null) {
        val password = System.getenv("TAMA_KEYSTORE_PASSWORD")
        val release = signingConfigs.create("release") {
            storeFile = file(keystore)
            storePassword = password
            keyAlias = "tama"
            keyPassword = password
        }
        buildTypes.getByName("release").signingConfig = release
    }
}

dependencies {
    // Reads the QR code without the camera permission.
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
    testImplementation("junit:junit:4.13.2")
    // The android.jar used by unit tests has no working org.json.
    testImplementation("org.json:json:20240303")
}
