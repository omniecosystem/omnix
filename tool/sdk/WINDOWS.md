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

To run a model, stage the pinned third-party runtime beside the executable.
The helper verifies the upstream archive before extraction. Provide an
existing copy with `-Archive` to work offline.

```powershell
pwsh -File .\stage-runtime.ps1 -Platform windows-x64 -Destination build/Release
.\build\Release\omnix-chat.exe C:\models\model.litertlm
```

Provide a compatible, trusted `.litertlm` model separately. Your application
can include `include/omnix_core.h`, link `lib/omnix_core_c.dll.lib` and deploy
`bin/omnix_core_c.dll` alongside the selected LiteRT-LM libraries.
The [Core API guide](https://github.com/omniecosystem/omnix/tree/main/modules/omnix_core/c-api)
covers session ownership, streaming and cancellation.
