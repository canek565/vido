param([hashtable]$Baselines=@{})
$ErrorActionPreference='Stop'
$env:RUSTFLAGS='-C link-self-contained=yes'
cargo rustc --release --bin vido -- -C linker=rust-lld
if ($LASTEXITCODE) { throw 'Rust build failed' }
$env:VIDO_VERSION=(Get-Content Cargo.toml | Select-String '^version = "([\d.]+)"').Matches[0].Groups[1].Value; $env:VIDO_NODE=(Get-Command node.exe).Source; Copy-Item (Get-ChildItem target/release/build -Recurse -Filter vido.ico | Sort-Object LastWriteTime -Descending | Select-Object -First 1).FullName target/vido.ico; & ./player-build.ps1; & 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe' /Qp installer.iss
if ($LASTEXITCODE) { throw 'Setup build failed' }

foreach($from in $Baselines.Keys){
  node patch.cjs $Baselines[$from] $from
  if($LASTEXITCODE){throw 'Comparison failed'}
  & 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe' /Qp "/DUpdateFrom=$from" installer.iss
  if($LASTEXITCODE){throw 'Patch build failed'}
}
$key = Join-Path $env:LOCALAPPDATA 'VidoSigner\release.dpapi'
if(Test-Path $key){
  $secret=Get-Content $key | ConvertTo-SecureString
  [System.Net.NetworkCredential]::new('',$secret).Password | node sign.cjs @($Baselines.Keys)
  if($LASTEXITCODE){throw 'Signing failed'}
}else{Write-Warning 'Unsigned local build. Not eligible for automatic updates.'}

