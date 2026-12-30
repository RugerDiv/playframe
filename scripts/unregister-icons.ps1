<#
.SYNOPSIS
  Removes PlayFrame's per-user HKCU icon & OpenWithProgids registrations.
#>
$ErrorActionPreference = "Stop"
$Classes = "HKCU:\Software\Classes"
$ProgId  = "PlayFrame.MediaFile"

$Extensions = @(
  ".mp4", ".webm", ".mov", ".mkv", ".avi", ".m4v", ".flv", ".wmv", ".mpg", ".mpeg", ".ts", ".3gp", ".ogv",
  ".mp3", ".wav", ".flac", ".ogg", ".m4a", ".aac", ".opus", ".wma", ".aiff", ".alac",
  ".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp", ".svg", ".avif", ".ico", ".tiff", ".tif"
)

foreach ($ext in $Extensions) {
  $owKey = "$Classes\$ext\OpenWithProgids"
  if (Test-Path $owKey) {
    Remove-ItemProperty -Path $owKey -Name $ProgId -ErrorAction SilentlyContinue
  }
  $extKey = "$Classes\$ext"
  if ((Test-Path $extKey) -and ((Get-ItemProperty -Path $extKey -Name "(Default)" -ErrorAction SilentlyContinue).'(Default)' -eq $ProgId)) {
    Remove-ItemProperty -Path $extKey -Name "(Default)" -ErrorAction SilentlyContinue
  }
  $diKey = "$extKey\DefaultIcon"
  if ((Test-Path $diKey) -and ((Get-ItemProperty -Path $diKey -Name "(Default)" -ErrorAction SilentlyContinue).'(Default)' -like "*playframe*")) {
    Remove-Item -Path $diKey -Recurse -Force -ErrorAction SilentlyContinue
  }
}

Remove-Item -Path "$Classes\$ProgId" -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item -Path "$Classes\Applications\playframe.exe" -Recurse -Force -ErrorAction SilentlyContinue

Write-Host "Removed PlayFrame icon registrations."
