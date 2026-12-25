import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "app.wpyar.notify"
    compileSdk = 36
    defaultConfig {
        minSdk = 24
        consumerProguardFiles("consumer-rules.pro")
        // Firebase client key is injected at build time (env or file outside the repo).
        val fcmKey = System.getenv("ZEONYAR_FCM_API_KEY") ?: System.getenv("ZEOYAR_FCM_API_KEY")
            ?: file(System.getProperty("user.home") + "/server/secrets/zeoyar-fcm-apikey").takeIf { it.exists() }?.readText()?.trim()
            ?: ""
        buildConfigField("String", "FCM_API_KEY", "\"" + fcmKey + "\"")
    }
    buildFeatures {
        buildConfig = true
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.9.0")
    implementation("androidx.work:work-runtime-ktx:2.9.1")
    implementation("androidx.lifecycle:lifecycle-process:2.8.7")
    implementation(platform("com.google.firebase:firebase-bom:33.7.0"))
    implementation("com.google.firebase:firebase-messaging")
    implementation(project(":tauri-android"))
}
