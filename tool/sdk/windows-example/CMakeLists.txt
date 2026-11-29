cmake_minimum_required(VERSION 3.24)
project(OmnixSdkExample LANGUAGES CXX)

set(OMNIX_SDK "" CACHE PATH "Path to the unpacked Omnix Windows x64 Core SDK")
if(NOT EXISTS "${OMNIX_SDK}/include/omnix_core.h")
    message(FATAL_ERROR "Set OMNIX_SDK to the unpacked Core SDK.")
endif()

add_executable(omnix-chat main.cpp)
target_compile_features(omnix-chat PRIVATE cxx_std_20)
target_include_directories(omnix-chat PRIVATE "${OMNIX_SDK}/include")
target_link_libraries(omnix-chat PRIVATE "${OMNIX_SDK}/lib/omnix_core_c.dll.lib")
add_custom_command(TARGET omnix-chat POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${OMNIX_SDK}/bin/omnix_core_c.dll" "$<TARGET_FILE_DIR:omnix-chat>")
