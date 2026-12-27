param([Parameter(Mandatory)][string]$Notes, [string]$LinuxNotes=$Notes)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$sha=git rev-parse HEAD
if((git status --porcelain) -or $sha -ne ((git ls-remote origin refs/heads/main) -split '\s+')[0]){throw 'Push clean main first'}
$v=(Select-String -Path Cargo.toml -Pattern '^version = "([\d.]+)"').Matches[0].Groups[1].Value
$ErrorActionPreference='Stop'; $c=("protocol=https`nhost=github.com`nusername=canek565`n`n" | git credential fill) | ConvertFrom-StringData; $h=@{Authorization="Bearer $($c.password)";'User-Agent'='Vido-release'}; $api='https://api.github.com/repos/canek565/vido'; if((Invoke-RestMethod https://api.github.com/user -Headers $h).login -ne 'canek565'){throw 'account'};
$drafts=@()
foreach($os in 'Linux','Windows'){
  $linuxBuild=$os -eq 'Linux'
  $dir=if($linuxBuild){'target/linux-dist'}else{'../dist'}
  $tag=if($linuxBuild){"linux-v$v"}else{"v$v"}
  $m=Get-Content "$dir/update.json" -Raw | ConvertFrom-Json
  if($m.version -ne $v){throw "Version mismatch $os"}
  $files=@('update.json','update.json.sig',$m.full.file)
  if($linuxBuild){Copy-Item Vido.flatpakref "$dir/Vido.flatpakref"; $files+='Vido.flatpakref'; $files+=@("vido_${v}_amd64.deb",'Vido.flatpak','SHA256SUMS-linux.txt','Vido-x86_64.AppImage','Vido-x86_64.AppImage.sha256')}
  else{$files+='Vido-Chrome.zip'; foreach($p in $m.patches){$files+=$p.file}}
  foreach($asset in @($m.full)+@($m.patches)){
    if($asset -and (Get-FileHash "$dir/$($asset.file)").Hash -ne $asset.sha256){throw 'Manifest mismatch'}
  }
  $r=(Invoke-RestMethod "$api/releases" -Headers $h) | Where-Object tag_name -eq $tag
  if(!$r){
    $text=if($linuxBuild){$LinuxNotes}else{$Notes}
    $body=@{tag_name=$tag;target_commitish=$sha;name="Vido $v - $os x86-64";body=$text;draft=$true}|ConvertTo-Json
    $r=Invoke-RestMethod "$api/releases" -Headers $h -Method Post -ContentType 'application/json; charset=utf-8' -Body ([Text.Encoding]::UTF8.GetBytes($body))
  }
  if($r.target_commitish -ne $sha){throw "Unexpected existing release $tag"}
  foreach($f in $files){
    $a=$r.assets | Where-Object name -eq $f
    if(!$a -and !$r.draft){throw "Missing published file $f"}
    if(!$a){
      $a=Invoke-RestMethod ($r.upload_url.Split('{')[0]+'?name='+$f) -Headers $h -Method Post -ContentType application/octet-stream -InFile "$dir/$f" -TimeoutSec 420
    }
    if($a.digest -ne "sha256:$((Get-FileHash "$dir/$f").Hash)"){throw $f}
    "$os $f OK"
  }
  if($r.draft){$drafts+=$r}else{$r.html_url}
}
foreach($r in $drafts){
  $latest=if($r.tag_name -like 'linux-*'){'false'}else{'true'}
  $body=@{draft=$false;make_latest=$latest}|ConvertTo-Json
  (Invoke-RestMethod $r.url -Method Patch -Headers $h -ContentType application/json -Body $body).html_url
}
