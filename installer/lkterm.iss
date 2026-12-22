; Installer of lkterm for Windows, for Inno Setup 6.7 or later 6.x. The dark
; pages need that version.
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
; src\data\system\install.rs reads the registry key of this id. Never change it:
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

; The look: the colors of src\theme.rs, and the pictures that
; scripts/icon.sh draws from wizard.svg and assets\icon.svg.
WizardStyle=modern dark hidebevels
WizardBackColor=#130b1e
WizardImageFile=wizard-*.png
WizardSmallImageFile=small-*.png
WizardImageBackColor=#130b1e
WizardSmallImageBackColor=none
; Use the language of Windows. Ask only when it is neither of the two.
ShowLanguageDialog=auto
; The first page has the big picture. Inno Setup hides it if nobody asks.
DisableWelcomePage=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Messages]
; The standard text asks the user to close all programs. lkterm does not
; need that.
en.WelcomeLabel1=Welcome to lkterm
en.WelcomeLabel2=This installs [name/ver] for your user. It needs no administrator.%n%nA window of lkterm that is open stays open, and goes on with the version it has.
en.FinishedHeadingLabel=lkterm is ready
ptbr.WelcomeLabel1=Boas-vindas ao lkterm
ptbr.WelcomeLabel2=Este programa instala o [name/ver] para o seu usuário. Não precisa de administrador.%n%nUma janela do lkterm que está aberta continua aberta, com a versão que ela já tem.
ptbr.FinishedHeadingLabel=O lkterm está pronto

[CustomMessages]
en.CloseWindows=Close all windows of lkterm, then choose OK.
ptbr.CloseWindows=Feche todas as janelas do lkterm e escolha OK.
en.RemoveTitle=Uninstall lkterm
ptbr.RemoveTitle=Desinstalar o lkterm
en.RemoveText=This removes lkterm from your user.%n%nIt also deletes your preferences, the accounts file and the saved workspaces. This cannot be undone.
ptbr.RemoveText=Isto remove o lkterm do seu usuário.%n%nTambém apaga as preferências, o arquivo de contas e os workspaces salvos. Não é possível desfazer.
en.RemoveButton=&Uninstall
ptbr.RemoveButton=&Desinstalar
en.RemoveCancel=Cancel
ptbr.RemoveCancel=Cancelar
en.RemoveOpen=A window of lkterm is open. Close all of them, then choose Uninstall again.
ptbr.RemoveOpen=Há uma janela do lkterm aberta. Feche todas e escolha Desinstalar de novo.
en.RemovedTitle=lkterm was removed
ptbr.RemovedTitle=O lkterm foi removido
en.RemovedText=The program is no longer on this computer. Thank you for using lkterm.
ptbr.RemovedText=O programa não está mais neste computador. Obrigado por usar o lkterm.
en.RemovedPartTitle=Some files stayed
ptbr.RemovedPartTitle=Alguns arquivos ficaram
en.RemovedPartText=Windows did not let the uninstaller delete all files. You can delete this folder:%n%n%1
ptbr.RemovedPartText=O Windows não deixou apagar todos os arquivos. Você pode apagar esta pasta:%n%n%1
en.RemovedButton=&Close
ptbr.RemovedButton=&Fechar

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\lkterm.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\lk.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
; The pictures of the pages of the uninstaller.
Source: "wizard-534.png"; DestDir: "{app}"; DestName: "uninstall-banner.png"; Flags: ignoreversion
Source: "small-159.png"; DestDir: "{app}"; DestName: "uninstall-icon.png"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\lkterm"; Filename: "{app}\lkterm.exe"
Name: "{autodesktop}\lkterm"; Filename: "{app}\lkterm.exe"; Tasks: desktopicon

[Registry]
; lkterm writes this key for its notifications. See src\app\claude\notify.rs.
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
  { A window of an installed lkterm holds this mutex. src\data\system\install.rs
    creates it. }
  RunningMutex = 'lkterm-running';
  { The key where Windows keeps the data of this program. }
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#emit SetupSetting("AppId")}_is1';

var
  { The page of the uninstaller that is on screen, and its warning. }
  RemovePage: TSetupForm;
  RemoveWarning: TNewStaticText;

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

  { The standard uninstaller asks with message boxes. /SILENT turns them
    off, and /PAGES turns on the pages below. Windows runs this command.
    src\data\system\install.rs reads the path in it. }
  if CurStep = ssPostInstall then
    RegWriteStringValue(HKCU, ExpandConstant(UninstallKey), 'UninstallString',
      '"' + ExpandConstant('{uninstallexe}') + '" /SILENT /PAGES=all');
end;

{ The pages of the uninstaller:
    /PAGES=all   ask first, and tell the end
    /PAGES=end   only tell the end. The window of lkterm asked already.
  Without it, the uninstaller asks and tells nothing of its own. }
function Pages(): String;
begin
  Result := ExpandConstant('{param:PAGES|}');
end;

{ The pictures are deleted with the program, so the pages use a copy. }
procedure KeepPicture(const Name: String);
begin
  CopyFile(ExpandConstant('{app}\') + Name, ExpandConstant('{tmp}\') + Name, False);
end;

procedure LoadPicture(const Image: TBitmapImage; const Name: String);
var
  Path: String;
begin
  Path := ExpandConstant('{tmp}\') + Name;
  if FileExists(Path) then
  begin
    Image.Stretch := True;
    Image.PngImage.LoadFromFile(Path);
  end;
end;

{ A line of text at the right of the picture. It gives the text back. }
function AddText(const Text: String; const Top, Size: Integer): TNewStaticText;
begin
  Result := TNewStaticText.Create(RemovePage);
  Result.Parent := RemovePage;
  Result.AutoSize := False;
  Result.WordWrap := True;
  Result.Left := ScaleX(216);
  Result.Top := Top;
  Result.Width := RemovePage.ClientWidth - Result.Left - ScaleX(20);
  if Size > 0 then
  begin
    Result.Font.Size := Size;
    Result.Font.Style := [fsBold];
  end;
  Result.Caption := Text;
  Result.AdjustHeight();
end;

{ Makes a page with the look of the first page of the installer. }
procedure CreateRemovePage(const Title, Text: String);
var
  Image: TBitmapImage;
  Line: TNewStaticText;
begin
  { This function scales the size for the screen by itself. }
  RemovePage := CreateCustomForm(596, 432, True, True);
  RemovePage.Caption := 'lkterm';

  Image := TBitmapImage.Create(RemovePage);
  Image.Parent := RemovePage;
  Image.SetBounds(0, 0, ScaleX(202), ScaleY(386));
  LoadPicture(Image, 'uninstall-banner.png');

  Line := AddText(Title, ScaleY(20), 14);
  Line := AddText(Text, Line.Top + Line.Height + ScaleY(20), 0);
  RemoveWarning := AddText(CustomMessage('RemoveOpen'), Line.Top + Line.Height + ScaleY(24), 0);
  RemoveWarning.Font.Style := [fsBold];
  RemoveWarning.AdjustHeight();
  RemoveWarning.Visible := False;
end;

{ Adds a button. Place 0 is the one at the right. }
function AddButton(const Text: String; const Place: Integer): TNewButton;
begin
  Result := TNewButton.Create(RemovePage);
  Result.Parent := RemovePage;
  Result.Caption := Text;
  Result.Width := ScaleX(80);
  Result.Height := ScaleY(23);
  Result.Left := RemovePage.ClientWidth - ScaleX(10) - Result.Width -
    Place * (Result.Width + ScaleX(10));
  Result.Top := RemovePage.ClientHeight - ScaleY(10) - Result.Height;
end;

{ Windows cannot delete a program that runs. The page comes back until all
  windows are closed. }
function AskRemove(): Boolean;
var
  Button: TNewButton;
begin
  CreateRemovePage(CustomMessage('RemoveTitle'), CustomMessage('RemoveText'));
  try
    Button := AddButton(CustomMessage('RemoveButton'), 1);
    Button.ModalResult := mrOk;
    Button := AddButton(CustomMessage('RemoveCancel'), 0);
    Button.ModalResult := mrCancel;
    Button.Cancel := True;
    Button.Default := True;
    RemovePage.ActiveControl := Button;
    Result := RemovePage.ShowModal() = mrOk;
    while Result and CheckForMutexes(RunningMutex) do
    begin
      RemoveWarning.Visible := True;
      Result := RemovePage.ShowModal() = mrOk;
    end;
  finally
    RemovePage.Free();
  end;
end;

procedure TellRemoved();
var
  Button: TNewButton;
begin
  if FileExists(ExpandConstant('{app}\lkterm.exe')) or FileExists(ExpandConstant('{app}\lk.exe')) then
    CreateRemovePage(CustomMessage('RemovedPartTitle'),
      FmtMessage(CustomMessage('RemovedPartText'), [ExpandConstant('{app}')]))
  else
    CreateRemovePage(CustomMessage('RemovedTitle'), CustomMessage('RemovedText'));
  try
    Button := AddButton(CustomMessage('RemovedButton'), 0);
    Button.ModalResult := mrOk;
    Button.Cancel := True;
    Button.Default := True;
    RemovePage.ActiveControl := Button;
    RemovePage.ShowModal();
  finally
    RemovePage.Free();
  end;
end;

{ The page with the progress bar. }
procedure InitializeUninstallProgressForm();
begin
  LoadPicture(UninstallProgressForm.WizardSmallBitmapImage, 'uninstall-icon.png');
  { Nobody can stop an uninstall: the button is always off. }
  UninstallProgressForm.CancelButton.Visible := False;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if (CurUninstallStep = usDone) and (Pages() <> '') then
    TellRemoved();
end;

{ The uninstaller cannot delete a program that runs, so all windows must
  be closed first. }
function InitializeUninstall(): Boolean;
var
  Waited: Integer;
begin
  Result := True;
  KeepPicture('uninstall-banner.png');
  KeepPicture('uninstall-icon.png');

  if Pages() = 'all' then
  begin
    Result := AskRemove();
    Exit;
  end;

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
