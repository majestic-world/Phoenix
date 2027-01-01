; Values for this application.
#define MyAppName "Example"
#define MyAppPublisher "Example Publisher"
#define MyAppURL "https://github.com/owner/example"
#define MyAppExeName "example.exe"
; Permanent identity of the application, as a GUID without braces. Never change it after the first release.
#define MyAppId ""
; Paths relative to this script.
#define MyAppBinary "target\release\example.exe"
#define MyAppIcon "assets\example.ico"

#if MyAppId == ""
  #error MyAppId is empty. Generate a GUID for this application.
#endif
#ifndef MyAppVersion
  #error MyAppVersion is not defined. Build the installer with `make dist`.
#endif
; Windows numeric versions exclude SemVer prerelease and build labels.
#define Before(str Value, str Sep) Copy(Value, 1, Pos(Sep, Value + Sep) - 1)

[Setup]
AppId={{{#MyAppId}}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
VersionInfoVersion={#Before(Before(MyAppVersion, "-"), "+")}
VersionInfoProductTextVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}
; 64-bit only, including Windows 11 on Arm.
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Per-user install, without a UAC prompt.
PrivilegesRequired=lowest
OutputDir={#SourcePath}dist
OutputBaseFilename={#MyAppName} Installer
SetupIconFile={#SourcePath}{#MyAppIcon}
SolidCompression=yes
WizardStyle=modern windows11
; Short flow: options with the Install button, progress, finish.
ShowLanguageDialog=no
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes

[Languages]
; The Windows language is used when listed; otherwise the first entry.
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourcePath}{#MyAppBinary}"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[Code]
{ The options page starts the installation, so its button and text must say so. }
procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectTasks then
  begin
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
    WizardForm.SelectTasksLabel.Caption := SetupMessage(msgReadyLabel2b);
  end;
end;
