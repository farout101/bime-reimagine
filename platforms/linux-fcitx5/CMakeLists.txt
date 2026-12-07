# Fcitx 5 add-on for the Burmese phonetic IME. Build with packaging/linux/build-fcitx5.sh
# (it builds the Rust engine as a static library first), or:
#   cargo rustc --release -p burmese-ime-ffi --crate-type staticlib
#   cmake -B build -DBIME_STATICLIB=$PWD/target/release/libburmese_ime.a platforms/linux-fcitx5
cmake_minimum_required(VERSION 3.16)
project(fcitx5-burmese-phonetic VERSION 0.1.0 LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)  # newer Fcitx 5 headers use std::span
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Fcitx5Core REQUIRED)
include(GNUInstallDirs)

set(BIME_STATICLIB "" CACHE FILEPATH "libburmese_ime.a built from the ffi crate")
set(BIME_VERSION "${PROJECT_VERSION}" CACHE STRING "version written to the add-on file")
if(NOT BIME_STATICLIB)
  message(FATAL_ERROR "set -DBIME_STATICLIB=/path/to/libburmese_ime.a")
endif()

add_library(burmese-phonetic MODULE burmese.cpp)
target_include_directories(burmese-phonetic PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/../../ffi/include)
target_link_libraries(burmese-phonetic PRIVATE Fcitx5::Core ${BIME_STATICLIB} pthread dl m)
# Keep the Rust engine's symbols private to this add-on.
target_link_options(burmese-phonetic PRIVATE -Wl,--exclude-libs,ALL -Wl,--as-needed)
set_target_properties(burmese-phonetic PROPERTIES PREFIX "lib" OUTPUT_NAME "burmese-phonetic")

configure_file(burmese-phonetic-addon.conf.in burmese-phonetic-addon.conf @ONLY)
install(TARGETS burmese-phonetic DESTINATION "${CMAKE_INSTALL_LIBDIR}/fcitx5")
install(FILES "${CMAKE_CURRENT_BINARY_DIR}/burmese-phonetic-addon.conf"
        RENAME burmese-phonetic.conf DESTINATION "${CMAKE_INSTALL_DATADIR}/fcitx5/addon")
install(FILES burmese-phonetic-im.conf
        RENAME burmese-phonetic.conf DESTINATION "${CMAKE_INSTALL_DATADIR}/fcitx5/inputmethod")
