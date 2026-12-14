$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:RUNNER_TEMP 'sdcc460'
$installer = "$dir.exe"
$hash = '0A165E155A052FCF7C29EA703EE77D5A8EB578EBA58279E79E885618DC4B2E1A'
foreach ($mirror in 'downloads','netix','phoenixnap','pilotfiber') {
    curl.exe -fsSL --connect-timeout 12 --max-time 70 "https://$mirror.sourceforge.net/project/sdcc/sdcc-win64/4.6.0/sdcc-4.6.0-x64-setup.exe" -o $installer
    if (!$LASTEXITCODE -and (Get-FileHash $installer).Hash -eq $hash) {break}
}
if ((Get-FileHash $installer).Hash -ne $hash) {throw 'SDCC checksum mismatch'}
7z x -y "-o$dir" $installer | Out-Null
if ($LASTEXITCODE) {throw 'SDCC extraction failed'}
foreach ($tool in 'sdcc','sdas8051','packihx','s51') {
    if (!(Test-Path "$dir\bin\$tool.exe")) {throw "Missing $tool"}
}
"$dir\bin" >> $env:GITHUB_PATH
& "$dir\bin\sdcc.exe" -v
& "$dir\bin\s51.exe" -v
$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (!$vs) {throw 'The Windows runner lacks the MSVC x64 build tools'}
Write-Host "MSVC installation $vs"
rustup toolchain install 1.100.1-x86_64-pc-windows-msvc --profile minimal
if ($LASTEXITCODE) {throw 'rustup failed'}
"RUSTUP_TOOLCHAIN=1.100.1-x86_64-pc-windows-msvc" >> $env:GITHUB_ENV
