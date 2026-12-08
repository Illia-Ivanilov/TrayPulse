; TrayPulse per-user installer (FR-14). Build:
;   iscc /DAppVersion=<Cargo.toml version> /DExeDir=<folder with traypulse.exe> /DAppUrl=<repository URL> installer\traypulse.iss
; Needs Inno Setup 6.6 or newer (WizardStyle "modern dynamic"). This file is UTF-8 with BOM.

#ifndef AppVersion
  #error AppVersion is not defined: pass /DAppVersion=<version from Cargo.toml>
#endif
#ifndef ExeDir
  #error ExeDir is not defined: pass /DExeDir=<folder with traypulse.exe>
#endif

#ifndef AppUrl
  #error AppUrl is not defined: pass /DAppUrl=<repository from Cargo.toml>
#endif

; Must match WINDOW_CLASS and SINGLE_INSTANCE_NAME in src/main.rs (tested).
#define WindowClass "traypulse-window"

[Setup]
AppId={{3529C5E9-3D43-45A8-A541-C56DF372C0BA}
AppName=TrayPulse
AppVersion={#AppVersion}
AppPublisherURL={#AppUrl}
VersionInfoVersion={#AppVersion}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DefaultDirName={localappdata}\Programs\TrayPulse
; Folder page on the first install only; an upgrade reuses the previous folder (UsePreviousAppDir, default yes).
DisableDirPage=auto
DisableProgramGroupPage=yes
UninstallDisplayName=TrayPulse
UninstallDisplayIcon={app}\traypulse.exe
SetupIconFile=..\assets\app.ico
OutputBaseFilename=TrayPulse-Setup-{#AppVersion}
ShowLanguageDialog=auto
LanguageDetectionMethod=uilanguage
WizardStyle=modern dynamic
WizardImageFile=..\assets\brand\wizard-large-100.png,..\assets\brand\wizard-large-150.png,..\assets\brand\wizard-large-200.png
WizardSmallImageFile=..\assets\brand\wizard-small-100.png,..\assets\brand\wizard-small-150.png,..\assets\brand\wizard-small-200.png
WizardImageBackColor=$202020
; No AppMutex: Setup checks it before PrepareToInstall, which would stop the wizard before the
; [Code] section can close the app. The app is closed in PrepareToInstall / usAppMutexCheck.
; The Restart Manager cannot close the app (its window ignores WM_QUERYENDSESSION).
CloseApplications=no

[Languages]
; russian first: the fallback when no language matches and the dialog is off.
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "ukrainian"; MessagesFile: "compiler:Languages\Ukrainian.isl"

[CustomMessages]
; The menu item name «Выход» stays Russian in every language: the app UI is Russian only.
russian.AutostartTask=Запускать TrayPulse автоматически при входе в Windows
english.AutostartTask=Start TrayPulse automatically when you sign in to Windows
ukrainian.AutostartTask=Запускати TrayPulse автоматично під час входу в Windows
russian.StillRunning=Закройте TrayPulse (значок в области уведомлений, пункт меню «Выход») и повторите.
english.StillRunning=Close TrayPulse (notification area icon, menu item "Выход") and try again.
ukrainian.StillRunning=Закрийте TrayPulse (значок в області сповіщень, пункт меню «Выход») і спробуйте ще раз.
russian.RemoveSettings=Удалить настройки TrayPulse (конфигурацию и журнал)?
english.RemoveSettings=Remove TrayPulse settings (configuration and log)?
ukrainian.RemoveSettings=Видалити налаштування TrayPulse (конфігурацію та журнал)?
; Same text as the .isl; the Ukrainian .isl says «Відкрити» (open), the others say launch.
russian.LaunchProgram=Запустить %1
english.LaunchProgram=Launch %1
ukrainian.LaunchProgram=Запустити %1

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
// Returns True when TrayPulse is not running (any more).
function CloseTrayPulse: Boolean;
var
  Wnd: HWND;
  I: Integer;
begin
  Wnd := FindWindowByClassName('{#WindowClass}');
  if Wnd <> 0 then
    PostMessage(Wnd, WmClose, 0, 0);
  for I := 1 to WaitSteps do
  begin
    if not CheckForMutexes(MutexName) then
      Break;
    Sleep(WaitStepMs);
  end;
  Result := not CheckForMutexes(MutexName);
end;

// Not in InitializeSetup (runs before the wizard): cancelling the wizard must leave TrayPulse running.
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  if CloseTrayPulse then
    Result := ''
  else
    Result := CustomMessage('StillRunning');
end;

// Same rule as points_to in src/autostart.rs: unquoted value equals the exe, case-insensitive.
function RunValuePointsToApp: Boolean;
var
  Value: String;
  N: Integer;
begin
  Result := False;
  if not RegQueryStringValue(HKCU, RunKey, RunValueName, Value) then
    Exit;
  Value := Trim(Value);
  N := Length(Value);
  if (N >= 2) and (Value[1] = '"') and (Value[N] = '"') then
    Value := Copy(Value, 2, N - 2);
  Result := (Value <> '') and
    (AnsiLowercase(Value) = AnsiLowercase(ExpandConstant('{app}\traypulse.exe')));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usAppMutexCheck then
  begin
    // After the user confirmed the uninstall; the app is closed here, not earlier.
    while not CloseTrayPulse do
      if MsgBox(CustomMessage('StillRunning'), mbError, MB_OKCANCEL) <> IDOK then
        Abort;
  end
  else if CurUninstallStep = usUninstall then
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
