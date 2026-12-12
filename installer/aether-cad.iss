; AETHER-CAD v0.1.0 — Inno Setup script (optional path).
;
; The default release shape is the portable zip produced by `tools/package/make_release.ps1`
; (no external toolchain needed). This script is for maintainers who want a classic
; double-click installer: install Inno Setup 6, run
;
;   ISCC.exe installer\aether-cad.iss /DAppVersion=0.1.0
;
; with `dist\aether-cad-<version>-win64\` already built. It is committed as-is and has NOT been
; exercised in this repository's gate (no ISCC on the build host) — do not claim it is tested.
#define AppName "AETHER-CAD"
#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#define AppPublisher "AETHER-CAD"
#define AppExe "aether-app.exe"
#define SourceDir "..\dist\aether-cad-" + AppVersion + "-win64"

[Setup]
AppId={{6C1E5B1A-6C1E-4C64-9E4B-AE7A0C0DE001}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
OutputDir=..\dist
OutputBaseFilename=aether-cad-{#AppVersion}-setup
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
; Unsigned by default: v0.1.0 ships without an Authenticode certificate, so SmartScreen will warn.
; Pass /Ssigntool=... + /Ssigncertificate=... to ISCC (or sign the exe first via make_release.ps1
; -SignPfx) instead of pretending the file is signed.

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "{#SourceDir}\aether-app.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\aether.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\aether-workbench.bat"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\CLI.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\VERSION"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\AETHER-CAD Workbench"; Filename: "{app}\aether-workbench.bat"; WorkingDir: "{app}"
Name: "{autodesktop}\AETHER-CAD Workbench"; Filename: "{app}\aether-workbench.bat"; WorkingDir: "{app}"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"

[Run]
; The Workbench must be served on 127.0.0.1:7878: that base URL is compiled into the UI bundle.
Filename: "{app}\aether-workbench.bat"; Description: "Open the Workbench"; Flags: postinstall nowait skipifsilent
