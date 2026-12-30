// The gallery app: the examples of the ECharts website on one page, each with its source, which can be edited. It is the twin
// of Sources/EChartsDemoGalleryiOS. scripts/build-echarts-gallery-android.sh gets what it needs and builds it.
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "io.github.andy_sheng.echarts.gallery"
    compileSdk = 36

    defaultConfig {
        applicationId = "io.github.andy_sheng.echarts.gallery"
        minSdk = 28
        targetSdk = 36
        versionCode = 1
        versionName = "1.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        ndk {
            // Those of scripts/build-android-core.sh
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    ndkVersion = "25.1.8937393"
    externalNativeBuild {
        cmake {
            path = file("src/main/cpp/CMakeLists.txt")
            version = "3.22.1"
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    buildFeatures {
        compose = true
    }

    androidResources {
        // (It is a PNG in the package already.)
        noCompress += "png"
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // To try it and to pass it on, not for a store
            signingConfig = signingConfigs.getByName("debug")
        }
    }
}

/** The files of the repository that the app reads, see GalleryFiles */
abstract class CollectAssets : Sync() {
    @get:OutputDirectory
    abstract val output: DirectoryProperty
}

val repository = rootDir.resolve("..")
androidComponents {
    onVariants { variant ->
        val name = variant.name.replaceFirstChar(Char::uppercase)
        val collect = tasks.register<CollectAssets>("collect${name}Assets") {
            from(repository.resolve("assets"))
            from(repository.resolve("upstream/echarts/dist/echarts.js"))
            from(repository.resolve("NOTICE"))
            from(repository.resolve("licenses")) { into("licenses") }
            // Without them the cards show a symbol.
            from(repository.resolve("build/gallery-pictures")) {
                include("*.png")
                into("thumbnails")
            }
            into(output)
        }
        variant.sources.assets?.addGeneratedSourceDirectory(collect, CollectAssets::output)
    }
}

dependencies {
    implementation(project(":echarts-android"))
    implementation(platform("androidx.compose:compose-bom:2024.12.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.animation:animation")
    implementation("androidx.compose.material3:material3")
    // (R8 keeps the few that are used.)
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.activity:activity-compose:1.9.3")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
    androidTestImplementation("androidx.test:runner:1.6.2")
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
}
