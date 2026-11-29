# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0

if(NOT WIN32 OR NOT CMAKE_SIZEOF_VOID_P EQUAL 8 OR
   CMAKE_GENERATOR_PLATFORM MATCHES "[Aa][Rr][Mm]" OR
   CMAKE_C_COMPILER_ARCHITECTURE_ID MATCHES "[Aa][Rr][Mm]" OR
   CMAKE_CXX_COMPILER_ARCHITECTURE_ID MATCHES "[Aa][Rr][Mm]")
    set(OmnixCore_FOUND FALSE)
    set(OmnixCore_NOT_FOUND_MESSAGE "This SDK package targets Windows x64.")
    return()
endif()

if(TARGET Omnix::Core)
    return()
endif()

get_filename_component(_omnix_sdk "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
foreach(_omnix_file include/omnix_core.h lib/omnix_core_c.dll.lib bin/omnix_core_c.dll)
    if(NOT EXISTS "${_omnix_sdk}/${_omnix_file}")
        set(OmnixCore_FOUND FALSE)
        set(OmnixCore_NOT_FOUND_MESSAGE "The Omnix Core SDK is missing ${_omnix_file}.")
        break()
    endif()
endforeach()
unset(_omnix_file)

if(NOT DEFINED OmnixCore_FOUND OR OmnixCore_FOUND)
    add_library(Omnix::Core SHARED IMPORTED)
    set_target_properties(Omnix::Core PROPERTIES
        IMPORTED_LOCATION "${_omnix_sdk}/bin/omnix_core_c.dll"
        IMPORTED_IMPLIB "${_omnix_sdk}/lib/omnix_core_c.dll.lib"
        INTERFACE_INCLUDE_DIRECTORIES "${_omnix_sdk}/include")
endif()
unset(_omnix_sdk)
