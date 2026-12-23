; Instalador para Windows. GitHub lo arma con la carpeta Terminaluchi ya lista:
;   iscc /DVersion=0.5.0 herramientas\instalador.iss
#ifndef Version
  #error Falta la version: iscc /DVersion=0.5.0 herramientas\instalador.iss
#endif

[Setup]
; Este identificador no cambia nunca: con él, una versión nueva reemplaza a la anterior.
AppId={{7E3B6C52-9D0F-4A7B-8C1E-5F2A64D7B913}
AppName=Terminaluchi
AppVersion={#Version}
AppVerName=Terminaluchi {#Version}
AppPublisher=Soerig
AppPublisherURL=https://github.com/erigsml/TERMINALUCHI
AppSupportURL=https://github.com/erigsml/TERMINALUCHI/issues
AppUpdatesURL=https://github.com/erigsml/TERMINALUCHI/releases
VersionInfoVersion={#Version}
VersionInfoProductName=Terminaluchi
VersionInfoDescription=Instalador de Terminaluchi
; Solo para tu usuario, sin pedir permisos de administrador.
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Terminaluchi
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
; Con Terminaluchi abierta no sigue: cerrarla por su cuenta cortaría a los agentes que estén trabajando.
AppMutex=Terminaluchi-abierta
CloseApplications=no
WizardStyle=modern dynamic
SetupIconFile=..\assets\terminaluchi.ico
UninstallDisplayIcon={app}\terminaluchi.exe
UninstallDisplayName=Terminaluchi
Compression=lzma2/max
SolidCompression=yes
OutputDir=..
OutputBaseFilename=Terminaluchi-Instalador

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "escritorio"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\Terminaluchi\*"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Terminaluchi"; Filename: "{app}\terminaluchi.exe"; WorkingDir: "{%USERPROFILE}"
Name: "{autodesktop}\Terminaluchi"; Filename: "{app}\terminaluchi.exe"; WorkingDir: "{%USERPROFILE}"; Tasks: escritorio

[Run]
Filename: "{app}\terminaluchi.exe"; Description: "{cm:LaunchProgram,Terminaluchi}"; WorkingDir: "{%USERPROFILE}"; Flags: nowait postinstall skipifsilent
