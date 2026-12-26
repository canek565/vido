param([switch]$Publish)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$dir='target/linux-dist'
$v=(Select-String -Path Cargo.toml -Pattern '^version = "([\d.]+)"').Matches[0].Groups[1].Value
$names='Vido-x86_64.AppImage','Vido-x86_64.AppImage.sha256','vido-canek565-bin-aur.tar.gz'
$expected=(Get-Content "$dir/Vido-x86_64.AppImage.sha256" -Raw).Split(' ')[0]
if((Get-FileHash "$dir/Vido-x86_64.AppImage").Hash -ne $expected){throw 'AppImage hash mismatch'}
if((git branch --show-current) -ne 'main' -or (git status --porcelain)){throw 'Expected clean main branch'}
if((git remote get-url --push origin) -ne 'https://canek565@github.com/canek565/vido.git'){throw 'Unexpected remote'}
$api='https://api.github.com/repos/canek565/vido'
$h=@{'User-Agent'='Vido-release'}
if($Publish){
  $c=("protocol=https`nhost=github.com`nusername=canek565`n`n" | git credential fill) | ConvertFrom-StringData
  $h.Authorization="Bearer $($c.password)"
  if((Invoke-RestMethod https://api.github.com/user -Headers $h).login -ne 'canek565'){throw 'Account mismatch'}
}
$r=Invoke-RestMethod "$api/releases/tags/linux-v$v" -Headers $h
$archive=$r.assets | Where-Object name -eq 'vido-linux-x86_64.tar.xz'
if($archive.digest -ne "sha256:$((Get-FileHash "$dir/vido-linux-x86_64.tar.xz").Hash)"){throw 'Linux release mismatch'}
foreach($name in $names){
  $hash=(Get-FileHash "$dir/$name").Hash
  $asset=$r.assets | Where-Object name -eq $name
  if(!$asset -and $Publish){
    $asset=Invoke-RestMethod ($r.upload_url.Split('{')[0]+'?name='+$name) -Headers $h -Method Post -ContentType application/octet-stream -InFile "$dir/$name" -TimeoutSec 420
  }
  if($asset -and $asset.digest -ne "sha256:$hash"){throw $name}
  if($asset){$asset.browser_download_url}else{"Ready: $name"}
}
if($Publish){
  git push origin refs/heads/main
  if($LASTEXITCODE){throw 'Push failed'}
}else{'Check only. Nothing uploaded.'}
