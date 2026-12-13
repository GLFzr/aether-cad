@echo off
REM WP-22.1 Spike build. Standalone cl.exe against the SAME 20 static libraries cadrum links.
REM This bypasses cargo and build.rs on purpose: the Spike question is whether these seven
REM free-form capabilities fit inside the 20-library subset, and that question must be answered
REM befor a single line of Rust or build.rs is touched.
REM Recorded verbatim in docs/evidence/waves/WP-22.1/raw/spike_build.log.

setlocal
set MSVC=C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207
set SDK=C:\Program Files (x86)\Windows Kits\10
set SDKV=10.0.26100.0
set OCCT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD
set REPO=G:\newcad\.worktrees\wp-22-1
set OUT=%REPO%\docs\evidence\waves\WP-22.1\raw

set PATH=%MSVC%\bin\Hostx64\x64;%PATH%
set INCLUDE=%MSVC%\include;%SDK%\Include\%SDKV%\ucrt;%SDK%\Include\%SDKV%\um;%SDK%\Include\%SDKV%\shared;%SDK%\Include\%SDKV%\winrt;%OCCT%\inc
set LIB=%MSVC%\lib\x64;%SDK%\Lib\%SDKV%\ucrt\x64;%SDK%\Lib\%SDKV%\um\x64;%OCCT%\win64\vc14\lib

echo === compiler ===
cl 2>&1 | findstr /C:"Version"
echo === the 20 OCCT static libraries, exactly as vendor/cadrum/build.rs emits them ===
set LIBS=TKernel.lib TKMath.lib TKBRep.lib TKTopAlgo.lib TKPrim.lib TKBO.lib TKBool.lib TKShHealing.lib TKMesh.lib TKGeomBase.lib TKGeomAlgo.lib TKG3d.lib TKG2d.lib TKXSBase.lib TKDE.lib TKDECascade.lib TKOffset.lib TKFillet.lib TKFeat.lib TKDESTEP.lib
echo %LIBS%

cd /d "%OUT%"
del /q surfacing_ffi.obj spike_main.obj surfacing_spike.exe 2>nul

echo === compiling surfacing_ffi.cpp (product translation unit) ===
cl /nologo /c /std:c++17 /utf-8 /EHsc /O2 /MD /D_USE_MATH_DEFINES /DNDEBUG /D_USE_STD_VECTOR_ALGORITHMS=0 /Fo:surfacing_ffi.obj "%REPO%\crates\aether-kernel-occt\src\surfacing_ffi.cpp"
if errorlevel 1 goto :fail

echo === compiling spike_main.cpp ===
cl /nologo /c /std:c++17 /utf-8 /EHsc /O2 /MD /D_USE_MATH_DEFINES /DNDEBUG /D_USE_STD_VECTOR_ALGORITHMS=0 /Fo:spike_main.obj "spike_main.cpp"
if errorlevel 1 goto :fail

echo === linking ===
link /nologo /SUBSYSTEM:CONSOLE /OUT:surfacing_spike.exe surfacing_ffi.obj spike_main.obj %LIBS%
if errorlevel 1 goto :fail

echo === object and image sizes ===
dir /b surfacing_ffi.obj spike_main.obj surfacing_spike.exe

echo === running ===
surfacing_spike.exe
echo === exit code: %ERRORLEVEL% ===
exit /b %ERRORLEVEL%

:fail
echo *** BUILD FAILED ***
exit /b 1
