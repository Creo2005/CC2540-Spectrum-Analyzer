$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
$out=Join-Path $root 'build\combined402'
New-Item -ItemType Directory -Force $out | Out-Null
Push-Location $out
try {
$usb="$root\cc254x_sdcc_fork"
$flags=@('-mmcs51','--model-medium','--iram-size','0x100','--xram-loc','0x0000','--xram-size','0x2000','--code-size','0x8000',"-I$usb","-I$PSScriptRoot")
$objects=@()
foreach ($name in 'combined_main combined_mode combined_protocol combined_router combined_dispatch combined_control combined_rf combined_spectrum combined_radio combined_usb rfpm combined_rx ble_radio_v08 ble_rfpm clock_usb ble_queue protocol util time usb usb_cdc_acm'.Split(' ')) {
    $dir=if ($name -in 'util','time','usb','usb_cdc_acm') {$usb} else {$PSScriptRoot}
    if ($name -eq 'usb_cdc_acm') {
        # Original Wixel serial pointer is not valid in the combined image.
        $src=Get-Content "$dir\$name.c" -Raw
        $src=$src -replace '3,( +// Index of Serial Number)', '0,$1'
        $src=$src.Replace('usbStringDescriptorCount = 4','usbStringDescriptorCount = 3').Replace(', 0x03E6','')
        if ($src -notmatch '0, +// Index of Serial Number' -or $src -match '0x03E6' -or $src -notmatch 'usbStringDescriptorCount = 3') {throw 'CDC descriptor mismatch'}
        $src | Set-Content "$out\$name.c" -Encoding ascii
        $dir=$out
    }
    sdcc @flags -c "$dir\$name.c" -o "$name.rel"
    if ($LASTEXITCODE) {throw $name}
    $objects+="$name.rel"
}
Copy-Item "$usb\delay.s" .
sdas8051 -glos -p delay.s
if ($LASTEXITCODE) {throw 'delay'}
sdcc @flags @objects delay.rel -o combined402.ihx
if ($LASTEXITCODE) {throw 'link'}
Get-Content combined402.mem -Tail 10
$hex=packihx combined402.ihx
if ($LASTEXITCODE) {throw 'packihx'}
$hex | Set-Content -Encoding ascii combined402.hex
} finally {Pop-Location}
