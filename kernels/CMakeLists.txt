cmake_minimum_required(VERSION 3.20)
project(chorust_gpu LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

# cuda:sm_61 = GTX 1050 Ti (ahead-of-time PTX).
# generic    = AdaptiveCpp SSCP: one binary, JIT to PTX / SPIR-V (Level Zero, e.g. Arc B580).
set(ACPP_TARGETS "cuda:sm_61" CACHE STRING "AdaptiveCpp targets")
find_package(AdaptiveCpp REQUIRED)

find_package(Threads REQUIRED)
add_library(chorust_gpu SHARED src/chorust_gpu.cpp src/chorust_cpu.cpp)
target_link_libraries(chorust_gpu PRIVATE Threads::Threads)
target_include_directories(chorust_gpu PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/include)
target_compile_options(chorust_gpu PRIVATE -Wall -Wextra -O3)
add_sycl_to_target(TARGET chorust_gpu SOURCES src/chorust_gpu.cpp)

install(TARGETS chorust_gpu LIBRARY DESTINATION lib)
install(FILES include/chorust.h DESTINATION include)
