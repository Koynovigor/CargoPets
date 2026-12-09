#ifndef AppVersion
  #error AppVersion is required
#endif
#define AppGuid "{53FD08E2-753D-48A4-AD1B-3940B910DE6B}"

[Setup]
AppId={{#AppGuid}
AppName=CargoPets
AppVersion={#AppVersion}
VersionInfoVersion={#AppVersion}
VersionInfoTextVersion={#AppVersion}
AppPublisher=CargoPets
DefaultDirName={localappdata}\Programs\CargoPets
DisableWelcomePage=no
DisableDirPage=auto
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.15063
LicenseFile=..\LICENSE
SetupIconFile=..\assets\brand\cargopets-amber.ico
UninstallDisplayIcon={app}\CargoPets.exe
Uninstallable=not IsPortableUpdate
CloseApplications=yes
RestartApplications=no
WizardStyle=modern
WizardImageFile=..\assets\cat\idle.png
WizardImageStretch=no
WizardImageBackColor=$E8F1FF
WizardSmallImageFile=..\assets\brand\cargopets-amber.png
WizardSmallImageBackColor=$E8F1FF
OutputBaseFilename=CargoPets-Setup-x64

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl,ru.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopShortcut}"
Name: "startmenuicon"; Description: "{cm:StartMenuShortcut}"

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\CargoPets.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion; Check: not IsPortableUpdate
Source: "..\assets\brand\cargopets-amber.ico"; DestDir: "{app}"; DestName: "CargoPets.ico"; Flags: ignoreversion; Check: not IsPortableUpdate and UseAmberIcon
Source: "..\assets\brand\cargopets-purple.ico"; DestDir: "{app}"; DestName: "CargoPets.ico"; Flags: ignoreversion; Check: not IsPortableUpdate and UsePurpleIcon

[Icons]
Name: "{userdesktop}\CargoPets"; Filename: "{app}\CargoPets.exe"; WorkingDir: "{app}"; IconFilename: "{app}\CargoPets.ico"; Tasks: desktopicon; Check: not IsPortableUpdate
Name: "{userprograms}\CargoPets"; Filename: "{app}\CargoPets.exe"; WorkingDir: "{app}"; IconFilename: "{app}\CargoPets.ico"; Tasks: startmenuicon; Check: not IsPortableUpdate

[Registry]
Root: HKCU; Subkey: "Software\CargoPets"; ValueType: dword; ValueName: "IconVariant"; ValueData: "{code:IconVariantValue}"; Check: not IsPortableUpdate

[Run]
Filename: "{app}\CargoPets.exe"; Description: "{cm:LaunchProgram,CargoPets}"; Flags: nowait postinstall skipifsilent

[Code]
var
  IconPage: TInputOptionWizardPage;
  PortableUpdate: Boolean;

function IsPortableUpdate: Boolean;
begin
  Result := PortableUpdate;
end;

procedure InitializeWizard;
var
  SavedVariant: Cardinal;
  PreviousDirectory: String;
begin
  RegQueryStringValue(HKCU64,
    'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#AppGuid}_is1',
    'InstallLocation', PreviousDirectory);
  if ExpandConstant('{param:CARGOPETSUPDATE|0}') = '1' then
    PortableUpdate := (PreviousDirectory = '') or not PathSame(
      RemoveBackslashUnlessRoot(PreviousDirectory), RemoveBackslashUnlessRoot(WizardDirValue))
  else if PreviousDirectory <> '' then
    WizardForm.DirEdit.Text := PreviousDirectory;

  IconPage := CreateInputOptionPage(wpSelectTasks, CustomMessage('IconTitle'),
    CustomMessage('IconSubtitle'), CustomMessage('IconDescription'), True, False);
  IconPage.Add(CustomMessage('IconAmber'));
  IconPage.Add(CustomMessage('IconPurple'));
  if RegQueryDWordValue(HKCU, 'Software\CargoPets', 'IconVariant', SavedVariant) and
     (SavedVariant = 1) then
    IconPage.SelectedValueIndex := 1
  else
    IconPage.SelectedValueIndex := 0;
end;

function UseAmberIcon: Boolean;
begin
  Result := IconPage.SelectedValueIndex = 0;
end;

function UsePurpleIcon: Boolean;
begin
  Result := IconPage.SelectedValueIndex = 1;
end;

function IconVariantValue(Param: String): String;
begin
  Result := IntToStr(IconPage.SelectedValueIndex);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command: String;
begin
  if (CurUninstallStep = usPostUninstall) and
     RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'CargoPets', Command) and
     (CompareText(Command, '"' + ExpandConstant('{app}\CargoPets.exe') + '"') = 0) then
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'CargoPets');
end;
