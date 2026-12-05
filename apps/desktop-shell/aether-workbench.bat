@echo off
rem ============================================================================
rem AETHER-CAD Workbench — offline double-click launcher (WP-I5, desktop shell)
rem ----------------------------------------------------------------------------
rem Starts ONE self-contained executable that serves the compiled-in Workbench UI
rem and opens it in a chromeless browser window (Edge/Chrome --app= mode).
rem
rem No Node, no Vite, no npm, no internet connection is used at any point.
rem
rem Usage:  aether-workbench.bat [port]        (default port: 7878)
rem ============================================================================
setlocal EnableExtensions
set "PORT=%~1"
if "%PORT%"=="" set "PORT=7878"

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
    echo   The server exited with an error. If port %PORT% is busy, run:
    echo       aether-workbench.bat 7879
    echo.
    pause
)
endlocal
