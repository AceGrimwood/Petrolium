; Petrolium installer (Inno Setup 6). Built by scripts/release.ps1 and the release workflow:
;   iscc /DAppVersion=<version from Cargo.toml> installer\petrolium.iss
; Per-user install: no admin prompt (GPU sensors and FPS capture need no admin rights to install).
; The fixed AppId makes a newer installer upgrade the existing install in place.

#ifndef AppVersion
  #error Pass the version: iscc /DAppVersion=x.y.z installer\petrolium.iss
#endif

[Setup]
AppId={{43F97EC2-CF75-4383-B57B-170A359725BF}
AppName=Petrolium
AppVersion={#AppVersion}
AppVerName=Petrolium {#AppVersion}
AppPublisher=AceGrimwood
AppPublisherURL=https://github.com/AceGrimwood/Petrolium
VersionInfoVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\Petrolium
DefaultGroupName=Petrolium
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=Petrolium-Setup-{#AppVersion}
SetupIconFile=..\icon.ico
UninstallDisplayIcon={app}\petrolium.exe
UninstallDisplayName=Petrolium
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; A running Petrolium is closed before its files are replaced (the in-app updater quits itself first).
CloseApplications=force
RestartApplications=no

[Files]
Source: "..\target\release\petrolium.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; Start menu entry: also what Windows search finds.
Name: "{userprograms}\Petrolium"; Filename: "{app}\petrolium.exe"

[Run]
; Interactive install: offer to start it. Silent install (the in-app updater): start it again.
Filename: "{app}\petrolium.exe"; Description: "Start Petrolium"; Flags: nowait postinstall skipifsilent
Filename: "{app}\petrolium.exe"; Flags: nowait skipifnotsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/f /im petrolium.exe"; Flags: runhidden; RunOnceId: "StopPetrolium"
; "Start with Windows" entry written by the app.
Filename: "{sys}\reg.exe"; Parameters: "delete HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v Petrolium /f"; Flags: runhidden; RunOnceId: "RemoveAutostart"
; Left by versions before 0.1.23, which could start RivaTuner (made with admin rights; removed when allowed).
Filename: "{sys}\schtasks.exe"; Parameters: "/Delete /TN ""Petrolium\RivaTuner"" /F"; Flags: runhidden; RunOnceId: "RemoveRivaTunerTask"
