# The JavaScript engine of the gallery app: QuickJS-ng, and script_engine.c between it and Kotlin.
cmake_minimum_required(VERSION 3.22.1)
project(gallery_script C)

# scripts/build-echarts-gallery-android.sh puts the source of QuickJS-ng there.
set(QUICKJS "${CMAKE_CURRENT_LIST_DIR}/../../../../../build/quickjs")
if(NOT EXISTS "${QUICKJS}/quickjs-amalgam.c")
    message(FATAL_ERROR "QuickJS is missing. Run scripts/build-echarts-gallery-android.sh, which fetches it.")
endif()

add_library(gallery_script SHARED script_engine.c "${QUICKJS}/quickjs-amalgam.c")
target_include_directories(gallery_script PRIVATE "${QUICKJS}")
set_target_properties(gallery_script PROPERTIES C_STANDARD 11 C_VISIBILITY_PRESET hidden)
# Optimized in a debug build too: a chart calls its script for each of its items.
target_compile_options(gallery_script PRIVATE -O2)
target_compile_definitions(gallery_script PRIVATE _GNU_SOURCE)
# (Android has devices with memory pages of 16 KB.)
target_link_options(gallery_script PRIVATE -Wl,-z,max-page-size=16384 -Wl,--gc-sections)
target_link_libraries(gallery_script m)
