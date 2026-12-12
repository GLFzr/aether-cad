@echo off
rem AETHER-CAD Workbench launcher (portable tree or installed copy).
rem
rem The bundle's API base is compiled into the UI as http://127.0.0.1:7878, so the server MUST run on
rem 7878 (a different port loads the UI but its kernel calls keep targeting 7878). If the port is
rem busy, close the process using it instead of passing another port.
setlocal
set "HERE=%~dp0"

if not exist "%HERE%aether-app.exe" (
  echo ERROR: aether-app.exe was not found next to this launcher.
  echo        Run this script from the extracted release folder.
  pause
  exit /b 1
)

"%HERE%aether-app.exe" --serve 7878 --ui --open
if errorlevel 1 (
  echo.
  echo The workbench exited with an error. If port 7878 is already in use, close that process and retry.
  pause
)
endlocal
