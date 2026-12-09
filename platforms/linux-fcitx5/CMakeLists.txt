# Fcitx 5 add-on for Burmify. Build with packaging/linux/build-fcitx5.sh
# (it builds the Rust engine as a static library first), or:
#   cargo rustc --release -p burmify-ffi --crate-type staticlib
#   cmake -B build -DBURMIFY_STATICLIB=$PWD/target/release/libburmify.a platforms/linux-fcitx5
cmake_minimum_required(VERSION 3.16)
project(burmify-fcitx5 LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)  # newer Fcitx 5 headers use std::span
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Fcitx5Core REQUIRED)
include(GNUInstallDirs)

set(BURMIFY_STATICLIB "" CACHE FILEPATH "libburmify.a built from the ffi crate")
set(BURMIFY_VERSION "dev" CACHE STRING "version written to the add-on file")
if(NOT BURMIFY_STATICLIB)
  message(FATAL_ERROR "set -DBURMIFY_STATICLIB=/path/to/libburmify.a")
endif()

# The input method.
add_library(burmify MODULE burmify.cpp)
target_include_directories(burmify PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/../../ffi/include)
target_link_libraries(burmify PRIVATE Fcitx5::Core ${BURMIFY_STATICLIB} pthread dl m)
# Keep the Rust engine's symbols private to this add-on.
target_link_options(burmify PRIVATE -Wl,--exclude-libs,ALL -Wl,--as-needed)
set_target_properties(burmify PROPERTIES PREFIX "lib" OUTPUT_NAME "burmify")

# Renames the input method of versions before 0.2.0 in the user's profile.
add_library(burmify-migrate MODULE migrate.cpp)
target_link_libraries(burmify-migrate PRIVATE Fcitx5::Core)
set_target_properties(burmify-migrate PROPERTIES PREFIX "lib" OUTPUT_NAME "burmify-migrate")

configure_file(burmify-addon.conf.in burmify-addon.conf @ONLY)
configure_file(burmify-migrate-addon.conf.in burmify-migrate-addon.conf @ONLY)
install(TARGETS burmify burmify-migrate DESTINATION "${CMAKE_INSTALL_LIBDIR}/fcitx5")
install(FILES "${CMAKE_CURRENT_BINARY_DIR}/burmify-addon.conf"
        RENAME burmify.conf DESTINATION "${CMAKE_INSTALL_DATADIR}/fcitx5/addon")
install(FILES "${CMAKE_CURRENT_BINARY_DIR}/burmify-migrate-addon.conf"
        RENAME burmify-migrate.conf DESTINATION "${CMAKE_INSTALL_DATADIR}/fcitx5/addon")
install(FILES burmify-im.conf
        RENAME burmify.conf DESTINATION "${CMAKE_INSTALL_DATADIR}/fcitx5/inputmethod")
