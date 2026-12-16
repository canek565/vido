$ErrorActionPreference='Stop'
$env:RUSTFLAGS='-C link-self-contained=yes'
cargo rustc --release --bin vido -- -C linker=rust-lld
if ($LASTEXITCODE) { throw 'Rust build failed' }
$env:VIDO_NODE=(Get-Command node.exe).Source; Copy-Item (Get-ChildItem target/release/build -Recurse -Filter vido.ico | Sort-Object LastWriteTime -Descending | Select-Object -First 1).FullName target/vido.ico; & 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe' /Qp installer.iss
if ($LASTEXITCODE) { throw 'Setup build failed' }
