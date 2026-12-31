cmake_minimum_required(VERSION 3.24)
project(CHORUST VERSION 0.1.0 LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)

# Build the Rust CHORAL FFI static library automatically
find_program(CARGO_EXECUTABLE cargo REQUIRED)
set(RUST_TARGET_DIR "${CMAKE_SOURCE_DIR}/target")
set(CHORUST_FFI_LIB "${RUST_TARGET_DIR}/release/libchorust_ffi.a")

add_custom_target(chorust_ffi_build ALL
    COMMAND ${CARGO_EXECUTABLE} build --release -p chorust_ffi
    WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}"
    COMMENT "Building Rust CHORAL FFI library (libchorust_ffi.a)"
    BYPRODUCTS "${CHORUST_FFI_LIB}"
)

add_library(chorust_ffi STATIC IMPORTED GLOBAL)
set_target_properties(chorust_ffi PROPERTIES
    IMPORTED_LOCATION "${CHORUST_FFI_LIB}"
    INTERFACE_INCLUDE_DIRECTORIES "${CMAKE_SOURCE_DIR}/crates/chorust_ffi/include"
)
add_dependencies(chorust_ffi chorust_ffi_build)

add_subdirectory(gui)
