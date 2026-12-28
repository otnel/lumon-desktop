; Personal install. Windows Installer owns the separate managed edition.
[Setup]
AppId=LumonDesktop
AppName=LUMON Desktop
AppVersion={#Version}
AppPublisher=LUMON
AppPublisherURL=https://github.com/otnel/lumon-desktop
DefaultDirName={localappdata}\Lumon
UsePreviousAppDir=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0
OutputDir={#Output}
OutputBaseFilename=Lumon-Setup-x64
SetupIconFile={#Repo}\assets\icons\icon.ico
UninstallDisplayIcon={app}\lumon-desktop.exe
UninstallDisplayName=LUMON Desktop
VersionInfoVersion={#Version}.0
VersionInfoCompany=LUMON
VersionInfoProductName=LUMON Desktop
WizardStyle=modern dynamic
WizardSmallImageFile={#Repo}\assets\icons\lumon-app-icon-64.png
WizardImageFile={#Repo}\assets\icons\lumon-app-icon-192.png
WizardImageStretch=no
Compression=lzma2/normal
SolidCompression=yes
ChangesAssociations=yes
RestartApplications=no

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Messages]
SetupWindowTitle=Instalar %1
WizardSelectTasks=Instalar LUMON Desktop
SelectTasksDesc=Versión {#Version} para tu cuenta de Windows
SelectTasksLabel2=Podrás abrir LUMON desde el menú Inicio. Tus preferencias y datos se conservarán al actualizar.
FinishedHeadingLabel=LUMON Desktop está listo
FinishedLabel=Abre LUMON desde el menú Inicio cuando quieras.

[Tasks]
Name: "desktopicon"; Description: "Crear un acceso directo en el &escritorio"; Flags: unchecked

[Files]
Source: "{#BinDir}\lumon-desktop.exe"; DestDir: "{app}"
Source: "{#BinDir}\lumon-shell.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BinDir}\lumon-runtime.exe"; DestDir: "{app}\runtimes\versions\{#Version}"; Flags: ignoreversion
Source: "{#BinDir}\fleet-node.exe"; DestDir: "{app}\runtimes\versions\{#Version}"; Flags: ignoreversion
Source: "{#WorkDir}\runtime-state.json"; DestDir: "{app}\runtimes"; Flags: ignoreversion
Source: "{#WorkDir}\setup.json"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Repo}\LICENSE"; DestDir: "{app}\legal"; Flags: ignoreversion
Source: "{#Repo}\NOTICE.md"; DestDir: "{app}\legal"; Flags: ignoreversion
Source: "{#Repo}\ACKNOWLEDGEMENTS.md"; DestDir: "{app}\legal"; Flags: ignoreversion
Source: "{#Repo}\THIRD_PARTY_NOTICES.md"; DestDir: "{app}\legal"; Flags: ignoreversion
Source: "{#Repo}\PRIVACY.md"; DestDir: "{app}\legal"; Flags: ignoreversion
Source: "{#Repo}\SECURITY.md"; DestDir: "{app}\legal"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\LUMON Desktop"; Filename: "{app}\lumon-desktop.exe"; AppUserModelID: "lat.pymeshub.desktop"
Name: "{userdesktop}\LUMON Desktop"; Filename: "{app}\lumon-desktop.exe"; Tasks: desktopicon; AppUserModelID: "lat.pymeshub.desktop"

[Registry]
Root: HKCU; Subkey: "Software\Classes\pymeshub"; ValueType: string; ValueData: "URL:LUMON Desktop"
Root: HKCU; Subkey: "Software\Classes\pymeshub"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\pymeshub\DefaultIcon"; ValueType: string; ValueData: """{app}\lumon-desktop.exe"",0"
Root: HKCU; Subkey: "Software\Classes\pymeshub\shell\open\command"; ValueType: string; ValueData: """{app}\lumon-desktop.exe"" ""%1"""

[Run]
Filename: "{app}\lumon-desktop.exe"; Description: "Abrir &LUMON Desktop"; Flags: nowait postinstall skipifsilent runasoriginaluser

[InstallDelete]
Type: files; Name: "{app}\runtime-state.json"

[UninstallDelete]
Type: files; Name: "{app}\update-state.json"
Type: files; Name: "{app}\update.log"
Type: files; Name: "{app}\runtime-state.json"
Type: files; Name: "{app}\runtimes\runtime-state.json"
Type: files; Name: "{app}\shell-instance.lock"
Type: filesandordirs; Name: "{app}\shell-pending"
Type: filesandordirs; Name: "{app}\runtimes"

[Code]
function GetFileAttributes(const Path: String): LongWord;
  external 'GetFileAttributesW@kernel32.dll stdcall';

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Existing, PackageVersion: Int64;
begin
  Result := '';
  if CompareText(ExpandConstant('{app}'), ExpandConstant('{localappdata}\Lumon')) <> 0 then
    Result := 'La edición personal se instala en la carpeta local de tu cuenta.'
  else if FileExists(ExpandConstant('{commonpf64}\Lumon\managed.install')) then
    Result := 'Tu organización ya administra LUMON Desktop en este equipo.'
  else if GetPackedVersion(ExpandConstant('{app}\lumon-desktop.exe'), Existing) and
          StrToVersion('{#Version}.0', PackageVersion) and (Existing > PackageVersion) then
    Result := 'Ya tienes una versión más reciente de LUMON Desktop.';
end;

// The updater creates additional version folders outside Inno's file log.
// Leave unrecognized files, nested directories and junctions alone.
procedure RemoveUpdaterFiles(const Parent: String);
var
  Entry: TFindRec;
  Dir: String;
begin
  if (GetFileAttributes(Parent) and $400) <> 0 then Exit;
  if FindFirst(Parent + '\*', Entry) then
  try
    repeat
      if ((Entry.Attributes and FILE_ATTRIBUTE_DIRECTORY) <> 0) and
         ((Entry.Attributes and $400) = 0) and
         (Pos('.', Entry.Name) > 1) and (Entry.Name[1] >= '0') and (Entry.Name[1] <= '9') then
      begin
        Dir := Parent + '\' + Entry.Name;
        DeleteFile(Dir + '\lumon-desktop.exe');
        DeleteFile(Dir + '\lumon-runtime.exe');
        DeleteFile(Dir + '\fleet-node.exe');
        RemoveDir(Dir);
      end;
    until not FindNext(Entry);
  finally
    FindClose(Entry);
  end;
  RemoveDir(Parent);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Command: String;
begin
  if Step <> usPostUninstall then Exit;
  if RegQueryStringValue(HKCU, 'Software\Classes\pymeshub\shell\open\command', '', Command) and
     (CompareText(Command, ExpandConstant('"{app}\lumon-desktop.exe" "%1"')) = 0) then
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\pymeshub');
  RemoveUpdaterFiles(ExpandConstant('{app}\versions'));
  RemoveUpdaterFiles(ExpandConstant('{app}\staging'));
  RemoveUpdaterFiles(ExpandConstant('{app}\runtimes\versions'));
  RemoveDir(ExpandConstant('{app}\runtimes'));
  RemoveDir(ExpandConstant('{app}'));
end;
