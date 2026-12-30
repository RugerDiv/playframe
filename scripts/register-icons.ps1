<#
.SYNOPSIS
  Registers PlayFrame's Windows icon for playframe.exe and all supported media extensions (HKCU, no admin needed).
.PARAMETER SetDefault
  Also sets PlayFrame.MediaFile as the default ProgID for these extensions in HKCU so Explorer shows PlayFrame's icon.
  (Windows 10/11 UserChoice overrides may still apply for extensions already locked by the user in Settings.)
#>
param(
  [switch]$SetDefault
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$ExePath  = Join-Path $RepoRoot "target\release\playframe.exe"
$IconPath = Join-Path $RepoRoot "assets\icon.ico"

if (-not (Test-Path $IconPath)) {
  throw "Missing icon file: $IconPath"
}

$IconRef = if (Test-Path $ExePath) { "`"$ExePath`",0" } else { "`"$IconPath`",0" }
$OpenCmd = if (Test-Path $ExePath) { "`"$ExePath`" `"%1`"" } else { "`"$IconPath`"" }

$Extensions = @(
  # Video
  ".mp4", ".webm", ".mov", ".mkv", ".avi", ".m4v", ".flv", ".wmv", ".mpg", ".mpeg", ".ts", ".3gp", ".ogv",
  # Audio
  ".mp3", ".wav", ".flac", ".ogg", ".m4a", ".aac", ".opus", ".wma", ".aiff", ".alac",
  # Photo
  ".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp", ".svg", ".avif", ".ico", ".tiff", ".tif"
)

$Classes = "HKCU:\Software\Classes"
$ProgId  = "PlayFrame.MediaFile"

# ProgID registration
New-Item -Path "$Classes\$ProgId\DefaultIcon" -Force | Out-Null
New-Item -Path "$Classes\$ProgId\shell\open\command" -Force | Out-Null
Set-ItemProperty -Path "$Classes\$ProgId" -Name "(Default)" -Value "PlayFrame Media File"
Set-ItemProperty -Path "$Classes\$ProgId" -Name "FriendlyTypeName" -Value "PlayFrame Media File"
Set-ItemProperty -Path "$Classes\$ProgId\DefaultIcon" -Name "(Default)" -Value $IconRef
Set-ItemProperty -Path "$Classes\$ProgId\shell\open\command" -Name "(Default)" -Value $OpenCmd

# Application registration
New-Item -Path "$Classes\Applications\playframe.exe\DefaultIcon" -Force | Out-Null
New-Item -Path "$Classes\Applications\playframe.exe\shell\open\command" -Force | Out-Null
Set-ItemProperty -Path "$Classes\Applications\playframe.exe" -Name "FriendlyAppName" -Value "PlayFrame"
Set-ItemProperty -Path "$Classes\Applications\playframe.exe\DefaultIcon" -Name "(Default)" -Value $IconRef
Set-ItemProperty -Path "$Classes\Applications\playframe.exe\shell\open\command" -Name "(Default)" -Value $OpenCmd

foreach ($ext in $Extensions) {
  $extKey = "$Classes\$ext"
  New-Item -Path "$extKey\OpenWithProgids" -Force | Out-Null
  New-ItemProperty -Path "$extKey\OpenWithProgids" -Name $ProgId -Value ([byte[]]@()) -PropertyType None -Force | Out-Null
  if ($SetDefault) {
    Set-ItemProperty -Path $extKey -Name "(Default)" -Value $ProgId
    New-Item -Path "$extKey\DefaultIcon" -Force | Out-Null
    Set-ItemProperty -Path "$extKey\DefaultIcon" -Name "(Default)" -Value $IconRef
  }
}

# Notify Windows Explorer to refresh icons
try {
  Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class PfShell {
  [DllImport("shell32.dll")]
  public static extern void SHChangeNotify(int wEventId, uint uFlags, IntPtr dwItem1, IntPtr dwItem2);
}
"@ -ErrorAction Stop
  [PfShell]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
} catch {}

Write-Host "Registered PlayFrame icon for $($Extensions.Count) extensions (SetDefault=$SetDefault)."
Write-Host "Icon source: $IconRef"
