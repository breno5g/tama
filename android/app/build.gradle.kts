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
        versionCode = 11
        versionName = "0.11"
    }
}

dependencies {
    testImplementation("junit:junit:4.13.2")
    // The android.jar used by unit tests has no working org.json.
    testImplementation("org.json:json:20240303")
}
