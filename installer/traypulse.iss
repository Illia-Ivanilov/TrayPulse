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
RemoveSettings=Удалить настройки TrayPulse (конфигурацию и журнал)?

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

[Code]
const
  // Same names as src/main.rs and src/autostart.rs (tested).
  MutexName = 'Local\traypulse-single-instance';
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  RunValueName = 'traypulse';
  WmClose = 16;
  WaitStepMs = 100;
  WaitSteps = 50; // 5 s in total

// Asks a running TrayPulse to close: WM_CLOSE takes the same path as the menu item "Выход"
// (icons removed, config already saved). Waits until its single-instance mutex is gone.
procedure CloseTrayPulse;
var
  Wnd: HWND;
  I: Integer;
begin
  Wnd := FindWindowByClassName('{#WindowClass}');
  if Wnd = 0 then
    Exit;
  PostMessage(Wnd, WmClose, 0, 0);
  for I := 1 to WaitSteps do
  begin
    if not CheckForMutexes(MutexName) then
      Exit;
    Sleep(WaitStepMs);
  end;
  // Still running: AppMutex (setup) or the uninstaller's own check asks the user.
end;

function InitializeSetup: Boolean;
begin
  CloseTrayPulse;
  Result := True;
end;

function InitializeUninstall: Boolean;
begin
  CloseTrayPulse;
  Result := True;
end;

// Same rule as points_to in src/autostart.rs: unquoted value equals the exe, case-insensitive.
function RunValuePointsToApp: Boolean;
var
  Value: String;
begin
  Result := RegQueryStringValue(HKCU, RunKey, RunValueName, Value) and
    (CompareText(RemoveQuotes(Trim(Value)), ExpandConstant('{app}\traypulse.exe')) = 0);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    // Also removes the value written by the app menu (the installer did not log it);
    // a value that points to a portable copy elsewhere stays.
    if RunValuePointsToApp then
      RegDeleteValue(HKCU, RunKey, RunValueName);
  end
  else if (CurUninstallStep = usPostUninstall) and not UninstallSilent then
  begin
    if MsgBox(CustomMessage('RemoveSettings'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    begin
      DelTree(ExpandConstant('{userappdata}\traypulse'), True, True, True);
      DelTree(ExpandConstant('{localappdata}\traypulse'), True, True, True);
    end;
  end;
end;
