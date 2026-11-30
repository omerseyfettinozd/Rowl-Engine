plugins { id("com.android.application") version "9.1.0" }

android {
    namespace = "com.rowl.k41egui"
    compileSdk = 36
    defaultConfig {
        applicationId = "com.rowl.k41egui"
        minSdk = 28
        targetSdk = 36
        versionCode = 1
        versionName = "0.1"
        ndk { abiFilters += "arm64-v8a" }
    }
    packaging { jniLibs { useLegacyPackaging = true } }
    buildTypes { release { signingConfig = signingConfigs.getByName("debug") } }
    sourceSets["main"].jniLibs.srcDir("../../../target/android/egui/lib")
}

dependencies {
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("androidx.games:games-activity:4.4.0")
}
