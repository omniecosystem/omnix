# Omnix Core C SDK for Windows x64

This SDK contains the Windows x64 DLL, MSVC import library,
C header, dependency notices and an external C++ example. It uses the
LiteRT-LM CPU configuration. Use the x64 Visual C++ Redistributable or
a machine with Visual Studio C++ tools.

Build with Visual Studio's Desktop development with C++ workload,
including CMake, and PowerShell 7. If CMake is missing from PATH, open
Developer PowerShell for Visual Studio.

From the directory where you unpacked the SDK:

```powershell
cmake -S example -B build -A x64 "-DOMNIX_SDK=$PWD"
cmake --build build --config Release
.\build\Release\omnix-chat.exe --check
```

To run a model, enable the sample's build-time runtime setup:

```powershell
cmake -S example -B build -A x64 "-DOMNIX_SDK=$PWD" -DOMNIX_STAGE_LITERTLM=ON
cmake --build build --config Release
.\build\Release\omnix-chat.exe C:\models\model.litertlm
```

The build fetches the pinned third-party archive, verifies its SHA-256 and
stages the selected DLLs beside the executable. It caches the verified archive
under the build directory. Pass `-DOMNIX_LITERTLM_ARCHIVE=C:/path/to/archive.tar.gz`
to use an existing copy offline. To stage the runtime independently of CMake,
run `pwsh -File .\stage-runtime.ps1 -Platform windows-x64 -Destination build/Release`.

The tested model is
[`gemma-4-E2B-it.litertlm`](https://github.com/omniecosystem/omnix/blob/main/tool/sdk/MODEL.md)
(2.59 GB). A successful run streams one sentence about compilers. Your application
can include `include/omnix_core.h`, link `lib/omnix_core_c.dll.lib` and deploy
`bin/omnix_core_c.dll` alongside the selected LiteRT-LM libraries.
The [Core API guide](https://github.com/omniecosystem/omnix/tree/main/modules/omnix_core/c-api)
covers session ownership, streaming and cancellation.

## Add Core to an existing CMake app

SDK archives built from the current source include a CMake package. Set
`CMAKE_PREFIX_PATH` to the unpacked SDK directory, then link the imported target:

```cmake
find_package(OmnixCore CONFIG REQUIRED)
target_link_libraries(my_app PRIVATE Omnix::Core)
add_custom_command(TARGET my_app POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "$<TARGET_FILE:Omnix::Core>" "$<TARGET_FILE_DIR:my_app>"
    VERBATIM)
```

Stage LiteRT-LM separately in your app's output directory as described above.
Use the matching SDK's bundled example when downloading an older archive.
