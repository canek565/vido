$ErrorActionPreference='Stop'
$fw=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319'
& "$fw\csc.exe" /nologo /target:winexe /platform:x64 /optimize+ /codepage:65001 /win32icon:target\vido.ico /out:target\VidoPlayer.exe /resource:src\player.xaml,player.xaml "/reference:$fw\WPF\PresentationCore.dll" "/reference:$fw\WPF\PresentationFramework.dll" "/reference:$fw\WPF\WindowsBase.dll" "/reference:$fw\System.Xaml.dll" src\Player.cs
if($LASTEXITCODE){throw 'Player build failed'}
