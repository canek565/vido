[Setup]
AppId=canek565.Vido
AppName=Vido
AppVersion={#GetEnv('VIDO_VERSION')}
AppPublisher=canek565
DefaultDirName={localappdata}\Programs\Vido
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
DisableProgramGroupPage=yes
OutputDir=..\dist
#ifdef UpdateFrom
OutputBaseFilename=Vido-Update-from-{#UpdateFrom}
DisableStartupPrompt=yes
#else
OutputBaseFilename=Vido-Setup
#endif
SetupIconFile=target\vido.ico
UninstallDisplayIcon={app}\Vido.exe
WizardStyle=modern
Compression=lzma2/fast
SolidCompression=yes

[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Files]
Source: "target\VidoPlayer.exe"; DestDir: "{app}"; Flags: ignoreversion
#ifdef UpdateFrom
#include "target\patch.iss"
#else
Source: "target\release\vido.exe"; DestDir: "{app}"; DestName: "Vido.exe"; Flags: ignoreversion
Source: "..\bin\yt-dlp.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\bin\ffmpeg.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#GetEnv('VIDO_NODE')}"; DestDir: "{app}"; Flags: ignoreversion
Source: "NOTICE.txt"; DestDir: "{app}"

[Icons]
Name: "{userdesktop}\Vido"; Filename: "{app}\Vido.exe"
Name: "{userprograms}\Vido"; Filename: "{app}\Vido.exe"

#endif
[Registry]
Root: HKCU; Subkey: "Software\Classes\vido"; ValueType: string; ValueData: "URL:Vido"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\vido"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\vido\shell\open\command"; ValueType: string; ValueData: """{app}\Vido.exe"" ""%1"""

[Run]
Filename: "{app}\Vido.exe"; Flags: nowait; Check: ReopenVido
Filename: "{app}\Vido.exe"; Description: "Запустить Vido"; Flags: postinstall nowait skipifsilent


[Code]
function ReopenVido(): Boolean;
begin
  Result := ExpandConstant('{param:VIDOREOPEN|0}') = '1';
end;
