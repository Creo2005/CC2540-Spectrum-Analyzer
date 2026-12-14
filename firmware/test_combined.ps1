$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot\..\build\combined402"
try {
$flags=@('-mmcs51','--model-medium','--xram-loc','0x200','--xram-size','0x1e00')
$cases=[ordered]@{
 mode='combined_mode_test_main combined_mode_test combined_mode'
 protocol='combined_protocol_test combined_protocol protocol'
 router='combined_router_test combined_router combined_mode'
 dispatch='combined_dispatch_test combined_dispatch combined_protocol protocol'
 rx='combined_rx_test'
 spectrum='combined_spectrum_test combined_spectrum combined_mode'
}
foreach ($case in $cases.Keys) {
    $objs=@()
    foreach ($n in $cases[$case].Split(' ')) {
        sdcc @flags -c "$PSScriptRoot\$n.c" -o "test_$n.rel"
        if ($LASTEXITCODE) {throw $n}
        $objs+="test_$n.rel"
    }
    sdcc @flags @objs -o "sim_$case.ihx"
    if ($LASTEXITCODE) {throw $case}
    $steps=if ($case -eq "rx") {5000000} else {500000}
    $log="step $steps`ndx 0x100 0x101`nquit" | s51 -q -c - "sim_$case.ihx"
    $log | Set-Content "sim_$case.log"
    if (-not ($log -match '0x0*100\s+00 a5')) {throw "$case failed"}
    Write-Output "$case 00 A5"
}

# Link with freshly built production objects, substituting RF transitions and USB availability.
$flags=@('-mmcs51','--model-medium',"-I$PSScriptRoot\..\cc254x_sdcc_fork")
sdcc @flags -Dmain=firmware_main -c "$PSScriptRoot\combined_main.c" -o wire_main.rel
if ($LASTEXITCODE) {throw 'wire main'}
sdcc @flags -c "$PSScriptRoot\combined_wire_test.c" -o wire_test.rel
if ($LASTEXITCODE) {throw 'wire test'}
$objs=Get-Content combined402.lk | Where-Object {$_ -match '\.rel$' -and $_ -notmatch 'combined_(main|usb|rf)\.rel'}
sdcc @flags wire_test.rel wire_main.rel @objs -o wire.ihx
if ($LASTEXITCODE) {throw 'wire link'}
$log="step 500000`ndx 0x1f00 0x1f01`ndx 0x1d00 0x1e04 8`nquit" | s51 -q -c - wire.ihx
$log | Set-Content wire.log
if (-not ($log -match '0x1f00\s+00 a5')) {throw 'wire simulation'}
[byte[]]$bytes=foreach ($line in $log) {
    if ($line -match '^0x1[de][0-9a-f]{2}\s+((?:[0-9a-f]{2} ){1,8})') {
        foreach ($b in $Matches[1].Trim().Split(' ')) {[Convert]::ToByte($b,16)}
    }
}
[IO.File]::WriteAllBytes("$PWD\wire.bin",$bytes)
cargo run --locked --manifest-path "$PSScriptRoot/../host/Cargo.toml" --example combined_wire_test
if ($LASTEXITCODE) {throw 'Rust decode'}
} finally {Pop-Location}
