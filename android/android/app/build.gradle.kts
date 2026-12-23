import com.android.build.api.variant.FilterConfiguration
import java.util.Properties

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

android {
    namespace = "dev.osmolink.app"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    buildFeatures {
        buildConfig = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "dev.osmolink.app"
        // Android 8 : canaux de notification, services au premier plan, TelecomManager.
        minSdk = 26
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    // Clé de publication : android/key.properties (jamais versionné), sinon la
    // clé de debug pour pouvoir lancer `flutter run --release`. F-Droid signe
    // lui-même ses builds et n'utilise pas ce fichier.
    val keyFile = rootProject.file("key.properties")
    val release = keyFile.exists()
    if (release) {
        val props = Properties().apply { keyFile.inputStream().use { load(it) } }
        signingConfigs.create("release") {
            storeFile = file(props.getProperty("storeFile"))
            storePassword = props.getProperty("storePassword")
            keyAlias = props.getProperty("keyAlias")
            keyPassword = props.getProperty("keyPassword")
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.getByName(if (release) "release" else "debug")
        }
    }

    // Builds reproductibles (F-Droid) : pas de bloc de dépendances signé par Google.
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}

// versionCode de chaque APK : versionCode du pubspec × 10 + n, avec n = 0 pour
// l'APK universel, 1 armeabi-v7a, 2 arm64-v8a, 3 x86_64 (--split-per-abi).
// Remplace l'ABI × 1000 + versionCode de Flutter, qui se chevaucherait avec
// notre numérotation (0.1.0 = 100, 0.11.0 = 1100…). F-Droid suit la même règle
// (VercodeOperation 10 * %c + n). Ce bloc passe après celui de Flutter.
val abiCodes = mapOf("armeabi-v7a" to 1, "arm64-v8a" to 2, "x86_64" to 3)
androidComponents {
    onVariants { variant ->
        val base = flutter.versionCode
        variant.outputs.forEach { output ->
            val abi = output.filters
                .find { it.filterType == FilterConfiguration.FilterType.ABI }
                ?.identifier
            val n = if (abi == null) 0 else abiCodes[abi] ?: return@forEach
            output.versionCode.set(base * 10 + n)
        }
    }
}
