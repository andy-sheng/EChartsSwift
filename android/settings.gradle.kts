// Apache ECharts for Android, over the Rust core. See ../docs/ARCHITECTURE.md.
// Run ../scripts/build-android-core.sh first; it puts libecharts_ffi.so into echarts-android/src/main/jniLibs.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "echarts"
include(":echarts-android", ":echarts-compose", ":demo", ":gallery")
