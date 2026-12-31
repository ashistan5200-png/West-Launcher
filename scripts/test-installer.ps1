# Windows kurulumunu gerçekten kurar: eski sürümün üstüne günceller, uygulamayı açar, kaldırır.
#   pwsh scripts/test-installer.ps1 -Setup dist-kurulum/West-Client-Setup.exe [-Old eski-kurulum.exe]
param([Parameter(Mandatory)][string]$Setup, [string]$Old)
$ErrorActionPreference = "Stop"
$dir = Join-Path $env:LOCALAPPDATA "West Client"
$app = Join-Path $dir "west-launcher.exe"
$lnk = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\West Client\West Client.lnk"

function Check($ok, $what) { if ($ok) { Write-Host "✓ $what" } else { throw "✗ $what" } }
function Install($exe) {
  $p = Start-Process (Resolve-Path $exe) -ArgumentList "/S" -PassThru
  Check $p.WaitForExit(180000) "$(Split-Path $exe -Leaf) 3 dakikada bitti"
  Check ($p.ExitCode -eq 0) "çıkış kodu 0 (gelen: $($p.ExitCode))"
}
function Target { (New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath }

if ($Old) {
  Install $Old
  Check (Test-Path $dir) "eski sürüm kuruldu"
  # Güncelleme sırasında eski uygulama açık olabilir
  $second = Join-Path $dir "west-client.exe"
  if (Test-Path $second) { Start-Process $second; Start-Sleep 5 }
}

Install $Setup
Check (Test-Path $app) "west-launcher.exe yerinde"
Check (-not (Test-Path (Join-Path $dir "west-client.exe"))) "eski ikinci uygulama kalmadı"
Check ((Get-ChildItem $dir -Recurse -Filter "west-companion-*.jar").Count -ge 3) "oyun içi mod dosyaları yerinde"
Check (Test-Path $lnk) "Başlat menüsü kısayolu var"
Check ((Target) -eq $app) "kısayol doğru programı açıyor ($(Target))"
$want = (Get-Content (Join-Path $PSScriptRoot "../package.json") | ConvertFrom-Json).version
Check ((Get-Item $app).VersionInfo.ProductVersion -like "$want*") "sürüm $want"

$run = Start-Process $app -PassThru
Start-Sleep 15
Check (-not $run.HasExited) "uygulama açıldı ve 15 saniye ayakta kaldı"
Stop-Process -Id $run.Id -Force
Start-Sleep 2

# _?= ile kaldırıcı kendini kopyalamadan, beklenebilir biçimde çalışır
$p = Start-Process (Join-Path $dir "uninstall.exe") -ArgumentList "/S _?=$dir" -PassThru
Check $p.WaitForExit(120000) "kaldırma bitti"
Check (-not (Test-Path $app)) "uygulama kaldırıldı"
Check (-not (Test-Path $lnk)) "kısayol kaldırıldı"
