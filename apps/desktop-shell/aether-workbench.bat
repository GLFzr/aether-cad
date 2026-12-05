@echo off
rem ============================================================================
rem AETHER-CAD Workbench - offline double-click launcher (WP-I5, desktop shell)
rem ----------------------------------------------------------------------------
rem Starts ONE self-contained executable that serves the compiled-in Workbench UI
rem and opens it in a chromeless browser window (Edge/Chrome --app= mode).
rem
rem No Node, no Vite, no npm, no internet connection is used at any point.
rem
rem The port is fixed to 7878: the UI bundle's kernel base URL is baked in at Vite
rem build time ("http://127.0.0.1:7878"). Serving the UI elsewhere would load the
rem workbench but leave it unable to reach the kernel, so this launcher always
rem uses 7878. See README.md for how to rebuild the UI for another port.
rem ============================================================================
setlocal EnableExtensions
set "PORT=7878"

set "ROOT=%~dp0..\.."
set "EXE=%ROOT%\target\release\aether-app.exe"

if not exist "%EXE%" set "EXE=%ROOT%\target\debug\aether-app.exe"
if not exist "%EXE%" (
    echo.
    echo   AETHER-CAD Workbench launcher: aether-app.exe was not found.
    echo.
    echo   Build the packaged app once, then run this script again:
    echo       cargo build -p aether-app --release
    echo.
    echo   Expected path:
    echo       %ROOT%\target\release\aether-app.exe
    echo.
    pause
    exit /b 1
)

echo   AETHER-CAD Workbench (UI embedded in the executable, offline)
echo   URL:      http://127.0.0.1:%PORT%/
echo   Binary:   %EXE%
echo   Press Ctrl+C to stop the server.
echo.

"%EXE%" --serve %PORT% --ui --open
if errorlevel 1 (
    echo.
    echo   The server exited with an error.
    echo.
    echo   The workbench must be served on 127.0.0.1:7878: the UI bundle's kernel
    echo   base URL is baked in at build time, so another port loads the UI but
    echo   cannot reach the kernel. If 127.0.0.1:%PORT% is busy, stop whatever is
    echo   using it and run this launcher again.
    echo.
    pause
)
endlocal
