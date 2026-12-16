[Setup]
AppId=canek565.Vido
AppName=Vido
AppVersion=1.0.0
AppPublisher=canek565
DefaultDirName={localappdata}\Programs\Vido
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=Vido-Setup
SetupIconFile=target\vido.ico
UninstallDisplayIcon={app}\Vido.exe
WizardStyle=modern
Compression=lzma2/fast
SolidCompression=yes

[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Files]
Source: "target\release\vido.exe"; DestDir: "{app}"; DestName: "Vido.exe"; Flags: ignoreversion
Source: "..\bin\yt-dlp.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\bin\ffmpeg.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#GetEnv('VIDO_NODE')}"; DestDir: "{app}"; Flags: ignoreversion
Source: "NOTICE.txt"; DestDir: "{app}"

[Icons]
Name: "{userdesktop}\Vido"; Filename: "{app}\Vido.exe"
Name: "{userprograms}\Vido"; Filename: "{app}\Vido.exe"

[Run]
Filename: "{app}\Vido.exe"; Description: "Запустить Vido"; Flags: postinstall nowait skipifsilent
