#ifndef AppVersion
  #define AppVersion "0.4.0"
#endif

[Setup]
AppId={{8E92D6F4-4B7C-4A21-9D38-3B5A2C8F11D2}
AppName=diff
AppVersion={#AppVersion}
AppPublisher=diff contributors
AppPublisherURL=https://github.com/xKrysti4n/diff
AppSupportURL=https://github.com/xKrysti4n/diff/issues
DefaultDirName={localappdata}\Programs\diff
DefaultGroupName=diff
AllowNoIcons=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\dist
OutputBaseFilename=diff-{#AppVersion}-setup
SetupIconFile=..\assets\icons\icon.ico
UninstallDisplayIcon={app}\diff-desktop.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "polish"; MessagesFile: "compiler:Languages\Polish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\diff-desktop.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\diff-service.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\diff-overlay.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\diff"; Filename: "{app}\diff-desktop.exe"
Name: "{group}\{cm:UninstallProgram,diff}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\diff"; Filename: "{app}\diff-desktop.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\diff-desktop.exe"; Description: "{cm:LaunchProgram,diff}"; Flags: nowait postinstall skipifsilent

[Code]
procedure StopDiffProcessesInDir(const TargetDir: string);
var
  ResultCode: Integer;
  EscapedDir: string;
  Cmd: string;
begin
  if TargetDir = '' then
    Exit;
  EscapedDir := TargetDir;
  StringChangeEx(EscapedDir, '''', '''''', True);
  Cmd :=
    '-NoProfile -NonInteractive -WindowStyle Hidden -Command "' +
    '$dir = ''' + EscapedDir + '''; ' +
    'Get-Process -Name ''diff-desktop'',''diff-service'',''diff-overlay'' -ErrorAction SilentlyContinue | ' +
    'Where-Object { $_.Path -and ((Split-Path -Parent $_.Path) -ieq $dir) } | ' +
    'Stop-Process -Force -ErrorAction SilentlyContinue; ' +
    'Start-Sleep -Milliseconds 300"';
  Exec('powershell.exe', Cmd, '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopDiffProcessesInDir(ExpandConstant('{app}'));
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  StopDiffProcessesInDir(ExpandConstant('{app}'));
  Result := True;
end;
