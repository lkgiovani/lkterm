; Installer of lkterm for Windows, for Inno Setup 6.
;
; Build it after `cargo build --release`:
;   iscc /DAppVersion=0.1.0 installer\lkterm.iss
; The result is dist\lkterm-0.1.0-setup.exe. The workflow
; .github\workflows\package.yml does this for each release.
;
; The installer needs no administrator: it installs for the current user.
; It does not close a window of lkterm that is open. See [Code].

#ifndef AppVersion
  #error Give the version: iscc /DAppVersion=1.2.3 installer\lkterm.iss
#endif
; The directory that has lkterm.exe and lk.exe.
#ifndef SourceDir
  #define SourceDir "..\target\release"
#endif

[Setup]
; src\data\install.rs reads the registry key of this id. Never change it:
; a new id is a new program for Windows, and the old one stays installed.
AppId={{AB3AC631-8506-403B-A614-C6A0C32C82B7}
AppName=lkterm
AppVersion={#AppVersion}
AppVerName=lkterm {#AppVersion}
AppPublisher=lkgiovani
AppPublisherURL=https://github.com/lkgiovani/lkterm
AppSupportURL=https://github.com/lkgiovani/lkterm/issues
AppUpdatesURL=https://github.com/lkgiovani/lkterm/releases
VersionInfoVersion={#AppVersion}
LicenseFile=..\LICENSE

PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\lkterm
DisableProgramGroupPage=yes
UninstallDisplayName=lkterm
UninstallDisplayIcon={app}\lkterm.exe
; The icon of the installer itself. The shortcuts take the icon of lkterm.exe.
SetupIconFile=..\assets\icon.ico

; ConPTY, the terminal of Windows that lkterm uses, exists from Windows 10
; version 1809.
MinVersion=10.0.17763
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

; A window of lkterm has shells with work of the user in them. The
; installer must not close it. [Code] moves the program in use out of the
; way.
CloseApplications=no
RestartApplications=no

OutputDir=..\dist
OutputBaseFilename=lkterm-{#AppVersion}-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[CustomMessages]
en.CloseWindows=Close all windows of lkterm, then choose OK.
ptbr.CloseWindows=Feche todas as janelas do lkterm e escolha OK.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\lkterm.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\lk.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\lkterm"; Filename: "{app}\lkterm.exe"
Name: "{autodesktop}\lkterm"; Filename: "{app}\lkterm.exe"; Tasks: desktopicon

[Registry]
; lkterm writes this key for its notifications. See src\app\notify.rs.
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\lkgiovani.lkterm"; Flags: dontcreatekey uninsdeletekey

[Run]
Filename: "{app}\lkterm.exe"; Description: "{cm:LaunchProgram,lkterm}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; The programs that an update moved out of the way.
Type: files; Name: "{app}\*.old-*.exe"
; The preferences: zoom and width of the tab tree.
Type: filesandordirs; Name: "{userappdata}\lkterm"

[Code]
const
  { A window of an installed lkterm holds this mutex. src\data\install.rs
    creates it. }
  RunningMutex = 'lkterm-running';

{ Deletes the programs that an older update moved out of the way. Windows
  refuses to delete one that still runs: that one stays. }
procedure DeleteOldCopies();
var
  Found: TFindRec;
begin
  if FindFirst(ExpandConstant('{app}\*.old-*.exe'), Found) then
  begin
    try
      repeat
        DeleteFile(ExpandConstant('{app}\') + Found.Name);
      until not FindNext(Found);
    finally
      FindClose(Found);
    end;
  end;
end;

{ Windows cannot write over a program that runs, but it can rename it. A
  program in use gets another name, and the window that runs it goes on
  with the old version. A new window gets the new version. }
procedure MoveAside(const Name: String);
var
  Current, Old: String;
begin
  Current := ExpandConstant('{app}\') + Name + '.exe';
  if FileExists(Current) and not DeleteFile(Current) then
  begin
    Old := ExpandConstant('{app}\') + Name + '.old-' +
      GetDateTimeString('yyyymmddhhnnss', #0, #0) + '.exe';
    RenameFile(Current, Old);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
  begin
    DeleteOldCopies();
    MoveAside('lkterm');
    MoveAside('lk');
  end;
end;

{ The uninstaller cannot delete a program that runs, so all windows must
  be closed first. }
function InitializeUninstall(): Boolean;
var
  Waited: Integer;
begin
  Result := True;

  { The window that started the uninstaller closes itself. Give it time. }
  Waited := 0;
  while CheckForMutexes(RunningMutex) and (Waited < 5000) do
  begin
    Sleep(200);
    Waited := Waited + 200;
  end;

  while CheckForMutexes(RunningMutex) do
  begin
    if SuppressibleMsgBox(CustomMessage('CloseWindows'), mbError, MB_OKCANCEL, IDCANCEL) = IDCANCEL then
    begin
      Result := False;
      Exit;
    end;
  end;
end;
