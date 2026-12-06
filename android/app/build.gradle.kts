plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "com.livmo.app"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.livmo.app"
        minSdk = 29
        targetSdk = 37
        // Independent Android shell version (decoupled from Rust core Cargo.toml version)
        versionCode = 1
        versionName = "0.1.0"
    }

    val releaseKeystorePath = System.getenv("LIVMO_KEYSTORE_PATH")
    val hasReleaseKeystore = !releaseKeystorePath.isNullOrBlank() && file(releaseKeystorePath).exists()

    signingConfigs {
        if (hasReleaseKeystore) {
            create("release") {
                storeFile = file(releaseKeystorePath)
                storePassword = System.getenv("LIVMO_KEYSTORE_PASSWORD") ?: ""
                keyAlias = System.getenv("LIVMO_KEY_ALIAS") ?: ""
                keyPassword = System.getenv("LIVMO_KEY_PASSWORD") ?: ""
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            signingConfig = if (hasReleaseKeystore) {
                signingConfigs.getByName("release")
            } else {
                signingConfigs.getByName("debug")
            }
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

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2025.05.00")
    implementation(composeBom)

    implementation("androidx.core:core-ktx:1.16.0")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.9.0")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.9.0")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3:1.4.0-alpha14")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    implementation("net.java.dev.jna:jna:5.16.0@aar")

    testImplementation("junit:junit:4.13.2")
    debugImplementation("androidx.compose.ui:ui-tooling")
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

val repoRootDir = rootProject.projectDir.parentFile
val skipRustSync = providers.gradleProperty("skipRustSync").orNull?.toBoolean() == true ||
    System.getenv("LIVMO_SKIP_RUST_SYNC")?.toBoolean() == true

tasks.register<Exec>("syncRustFfi") {
    group = "build"
    description = "Sync precompiled Rust FFI libraries and UniFFI Kotlin bindings when Rust sources change."
    onlyIf {
        if (skipRustSync) return@onlyIf false
        val hasCargo = File(System.getProperty("user.home"), ".cargo/bin/cargo").canExecute() ||
            System.getenv("PATH")?.split(File.pathSeparator)?.any { File(it, "cargo").canExecute() } == true
        val sdkDir = System.getenv("ANDROID_HOME")
            ?: System.getenv("ANDROID_SDK_ROOT")
            ?: File(System.getProperty("user.home"), "Android/Sdk").absolutePath
        val hasNdk = !System.getenv("ANDROID_NDK_HOME").isNullOrBlank() ||
            (File(sdkDir, "ndk").listFiles()?.any { it.isDirectory } == true)
        hasCargo && hasNdk
    }
    inputs.files(
        File(repoRootDir, "Cargo.toml"),
        File(repoRootDir, "Cargo.lock"),
        File(repoRootDir, "scripts/build-android-rust.sh"),
        File(repoRootDir, "crates/livmo-ffi/Cargo.toml"),
        fileTree(File(repoRootDir, "crates/livmo-core/src")),
        fileTree(File(repoRootDir, "crates/livmo-ffi/src")),
    )
    outputs.files(
        file("src/main/jniLibs/arm64-v8a/liblivmo_ffi.so"),
        file("src/main/jniLibs/armeabi-v7a/liblivmo_ffi.so"),
        file("src/main/jniLibs/x86_64/liblivmo_ffi.so"),
        file("src/main/jniLibs/x86/liblivmo_ffi.so"),
        file("src/main/java/uniffi/livmo_ffi/livmo_ffi.kt"),
    )
    workingDir = repoRootDir
    if (gradle.startParameter.isOffline) {
        environment("CARGO_EXTRA_FLAGS", "--offline")
    }
    commandLine("bash", File(repoRootDir, "scripts/build-android-rust.sh").absolutePath)
}

tasks.named("preBuild") {
    dependsOn("syncRustFfi")
}
