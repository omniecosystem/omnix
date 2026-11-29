cmake_minimum_required(VERSION 3.24)
project(OmnixSdkExample LANGUAGES CXX)

set(OMNIX_SDK "" CACHE PATH "Path to the unpacked Omnix Windows x64 Core SDK")
find_package(OmnixCore CONFIG REQUIRED PATHS "${OMNIX_SDK}" NO_DEFAULT_PATH)

add_executable(omnix-chat main.cpp)
target_compile_features(omnix-chat PRIVATE cxx_std_20)
target_link_libraries(omnix-chat PRIVATE Omnix::Core)
add_custom_command(TARGET omnix-chat POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "$<TARGET_FILE:Omnix::Core>" "$<TARGET_FILE_DIR:omnix-chat>"
    VERBATIM)

option(OMNIX_STAGE_LITERTLM "Stage the pinned LiteRT-LM CPU runtime at build time" OFF)
set(OMNIX_LITERTLM_ARCHIVE "" CACHE FILEPATH "Use a local copy of the pinned runtime archive")
if(OMNIX_STAGE_LITERTLM)
    find_program(OMNIX_PWSH pwsh REQUIRED)
    set(runtime_dir "${CMAKE_CURRENT_BINARY_DIR}/litertlm")
    set(runtime_libraries
        "${runtime_dir}/LiteRtLm.dll"
        "${runtime_dir}/libLiteRt.dll"
        "${runtime_dir}/libGemmaModelConstraintProvider.dll")
    set(runtime_script "${OMNIX_SDK}/stage-runtime.ps1")
    set(runtime_args -CacheDirectory "${CMAKE_CURRENT_BINARY_DIR}/runtime-cache")
    set(runtime_inputs "${runtime_script}")
    if(OMNIX_LITERTLM_ARCHIVE)
        list(APPEND runtime_args -Archive "${OMNIX_LITERTLM_ARCHIVE}")
        list(APPEND runtime_inputs "${OMNIX_LITERTLM_ARCHIVE}")
    endif()
    add_custom_command(OUTPUT ${runtime_libraries}
        COMMAND "${OMNIX_PWSH}" -NoProfile -File "${runtime_script}"
            -Platform windows-x64 -Destination "${runtime_dir}" ${runtime_args}
        COMMAND ${CMAKE_COMMAND} -E touch ${runtime_libraries}
        DEPENDS ${runtime_inputs}
        VERBATIM)
    add_custom_target(omnix-runtime ALL
        COMMAND ${CMAKE_COMMAND} -E make_directory "$<TARGET_FILE_DIR:omnix-chat>"
        COMMAND ${CMAKE_COMMAND} -E copy_if_different
            ${runtime_libraries} "$<TARGET_FILE_DIR:omnix-chat>"
        DEPENDS ${runtime_libraries}
        VERBATIM)
    add_dependencies(omnix-chat omnix-runtime)
endif()
