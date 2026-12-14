; Inno Setup script for Trippin. Built by .github/workflows/release.yml, or
; locally:  iscc /DAppVersion=0.1.0 installer\trippin.iss
; Expects a release build in target\release and the shaders\ + dancers\ folders.

#ifndef AppVersion
  #define AppVersion "0.0.0-dev"
#endif

[Setup]
AppId={{6E0C6B58-3E8B-4C1B-9E4F-7A7B2C9D1E21}
AppName=Trippin
AppVersion={#AppVersion}
AppPublisher=jimmyeao
AppComments=Live music-reactive visuals and shadow dancers for DJ sets
DefaultDirName={autopf}\Trippin
DefaultGroupName=Trippin
UninstallDisplayIcon={app}\trippin.exe
SetupIconFile=..\logo.ico
OutputDir=..\dist
OutputBaseFilename=Trippin-Setup-{#AppVersion}
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
PrivilegesRequiredOverridesAllowed=dialog

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "startupagent"; Description: "Launch the now-playing agent when you sign in (pick this on the DJ machine)"; GroupDescription: "trippin-agent:"; Flags: unchecked

[InstallDelete]
; Shipped content only (user data lives in %APPDATA%\Trippin). Without this an
; upgrade keeps scenes a newer version removed: unity_orbit_foundry and
; unity_terrain lingered, and an engine without them kept the previous show.
Type: filesandordirs; Name: "{app}\shaders"
Type: filesandordirs; Name: "{app}\dancers"

[Files]
Source: "..\target\release\trippin.exe"; DestDir: "{app}"; Flags: ignoreversion
; The Visual C++ runtime, app-local (whisper.cpp needs MSVCP140 and
; VCRUNTIME140_1; a clean Windows has neither). release.yml copies them
; from the runner's Visual Studio redist folder.
Source: "..\target\release\msvcp140.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\vcruntime140.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\vcruntime140_1.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\agent\target\release\trippin-agent.exe"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\shaders\*"; DestDir: "{app}\shaders"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\dancers\*"; DestDir: "{app}\dancers"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion isreadme

[Icons]
Name: "{group}\Trippin"; Filename: "{app}\trippin.exe"; WorkingDir: "{app}"
Name: "{group}\Trippin agent"; Filename: "{app}\trippin-agent.exe"; WorkingDir: "{app}"; Check: FileExists(ExpandConstant('{app}\trippin-agent.exe'))
Name: "{group}\Uninstall Trippin"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Trippin"; Filename: "{app}\trippin.exe"; WorkingDir: "{app}"; Tasks: desktopicon
Name: "{userstartup}\Trippin agent"; Filename: "{app}\trippin-agent.exe"; Tasks: startupagent; Check: FileExists(ExpandConstant('{app}\trippin-agent.exe'))

[Run]
Filename: "{app}\trippin.exe"; Description: "{cm:LaunchProgram,Trippin}"; Flags: nowait postinstall skipifsilent
