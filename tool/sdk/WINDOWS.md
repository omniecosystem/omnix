# Omnix Core C SDK for Windows x64

This developer preview contains the Windows x64 DLL, MSVC import library,
C header, dependency notices and an external C++ example. It uses the
LiteRT-LM CPU configuration. Use the x64 Visual C++ Redistributable or
a machine with Visual Studio C++ tools.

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

Provide a compatible, trusted `.litertlm` model separately. Your application
can include `include/omnix_core.h`, link `lib/omnix_core_c.dll.lib` and deploy
`bin/omnix_core_c.dll` alongside the selected LiteRT-LM libraries.
The [Core API guide](https://github.com/omniecosystem/omnix/tree/main/modules/omnix_core/c-api)
covers session ownership, streaming and cancellation.
