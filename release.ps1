param([switch]$Publish)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$v=(Select-String -Path Cargo.toml -Pattern '^version = "([\d.]+)"').Matches[0].Groups[1].Value
$plan=Get-Content -Raw -Encoding UTF8 "target/release-$v.json" | ConvertFrom-Json
if((git branch --show-current) -ne 'main' -or (git status --porcelain) -or (git rev-parse HEAD) -ne $plan.main -or (git rev-parse packages) -ne $plan.packages){throw 'Local branches or files changed. Check release before publishing.'}
foreach($asset in $plan.files){
  if((Get-FileHash -LiteralPath $asset.path).Hash -ne $asset.hash){throw "Asset changed: $($asset.path)"}
}
Write-Host "Vido $v ready: Windows, Linux, Flatpak, APT, pacman, RPM"
if(!$Publish){return}
if((git remote get-url --push origin) -ne 'https://canek565@github.com/canek565/vido.git'){throw 'Unexpected remote'}
$c=("protocol=https`nhost=github.com`nusername=canek565`n`n" | git credential fill) | ConvertFrom-StringData
$h=@{Authorization="Bearer $($c.password)";'User-Agent'='Vido-release'}
if((Invoke-RestMethod https://api.github.com/user -Headers $h).login -ne 'canek565'){throw 'Unexpected account'}
git -c pack.compression=0 -c http.version=HTTP/1.1 push --atomic origin refs/heads/main refs/heads/packages
if($LASTEXITCODE){throw 'Push failed'}
& ./publish-both.ps1 -Notes $plan.notes
