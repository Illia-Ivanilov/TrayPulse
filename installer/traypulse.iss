; TrayPulse per-user installer (FR-14). Build:
;   iscc /DAppVersion=<Cargo.toml version> /DExeDir=<folder with traypulse.exe> installer\traypulse.iss
; Needs Inno Setup 6.6 or newer (WizardStyle "modern dynamic"). This file is UTF-8 with BOM.

#ifndef AppVersion
  #error AppVersion is not defined: pass /DAppVersion=<version from Cargo.toml>
#endif
#ifndef ExeDir
  #error ExeDir is not defined: pass /DExeDir=<folder with traypulse.exe>
#endif

; Must match WINDOW_CLASS and SINGLE_INSTANCE_NAME in src/main.rs (tested).
#define WindowClass "traypulse-window"

[Setup]
AppId={{3529C5E9-3D43-45A8-A541-C56DF372C0BA}
AppName=TrayPulse
AppVersion={#AppVersion}
AppPublisherURL=https://github.com/Illia-Ivanilov/TrayPulse
VersionInfoVersion={#AppVersion}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DefaultDirName={localappdata}\Programs\TrayPulse
DisableDirPage=yes
DisableProgramGroupPage=yes
UninstallDisplayName=TrayPulse
UninstallDisplayIcon={app}\traypulse.exe
SetupIconFile=..\assets\app.ico
OutputBaseFilename=TrayPulse-Setup-{#AppVersion}
WizardStyle=modern dynamic
WizardImageFile=..\assets\brand\wizard-large-100.png,..\assets\brand\wizard-large-150.png,..\assets\brand\wizard-large-200.png
WizardSmallImageFile=..\assets\brand\wizard-small-100.png,..\assets\brand\wizard-small-150.png,..\assets\brand\wizard-small-200.png
WizardImageBackColor=$202020
; Fallback only: the app is closed first by the [Code] section; asks the user if it is still running.
AppMutex=Local\traypulse-single-instance
; The Restart Manager cannot close the app (its window ignores WM_QUERYENDSESSION).
CloseApplications=no

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[CustomMessages]
AutostartTask=Запускать при входе в Windows

[Files]
Source: "{#ExeDir}\traypulse.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\TrayPulse"; Filename: "{app}\traypulse.exe"

[Tasks]
Name: "autostart"; Description: "{cm:AutostartTask}"; Flags: unchecked

[Registry]
; Same value as the app menu writes (src/autostart.rs): the quoted exe path.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "traypulse"; ValueData: """{app}\traypulse.exe"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\traypulse.exe"; Description: "{cm:LaunchProgram,TrayPulse}"; Flags: nowait postinstall skipifsilent
