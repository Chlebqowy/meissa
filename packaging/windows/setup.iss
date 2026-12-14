[Setup]
AppId=Chlebqowy.Meissa
AppName=Meissa
AppVersion={#AppVersion}
AppPublisher=Chlebqowy
AppPublisherURL=https://github.com/Chlebqowy/meissa
DefaultDirName={localappdata}\Programs\Meissa
PrivilegesRequired=lowest
ChangesEnvironment=yes
ArchitecturesAllowed={#AllowedArchitecture}
ArchitecturesInstallIn64BitMode={#AllowedArchitecture}
MinVersion=10.0
DisableProgramGroupPage=yes
SetupIconFile=meissa.ico
UninstallDisplayIcon={app}\meissa.ico
OutputBaseFilename=meissa-{#AppVersion}-windows-{#ArtifactArchitecture}-setup
Compression=lzma2
SolidCompression=yes
; The running program is renamed out of the way (below) instead of being closed.
CloseApplications=no

[Files]
Source: "{#BinaryDir}\meissa.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "meissa.ico"; DestDir: "{app}"
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"
Source: "..\..\THIRD_PARTY_NOTICES.txt"; DestDir: "{app}"

[UninstallDelete]
Type: files; Name: "{app}\*.old"

[Icons]
Name: "{userprograms}\Meissa"; Filename: "{app}\meissa.exe"; WorkingDir: "{%USERPROFILE}"; IconFilename: "{app}\meissa.ico"

[Code]
#include "user-path.iss"
