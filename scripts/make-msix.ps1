# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (c) The GeekCast Radio Network, LLC.
# This file is part of Altered Audio Editor.

# Makes the Microsoft Store package from a folder that holds the finished program (the same files
# as the portable zip). It is not signed: the Store signs it after the upload. -SelfSign makes a
# throwaway certificate and signs a copy, only to try it on this computer.
#
#   scripts/make-msix.ps1 -Program portable -Version 0.75.35 -Out out/Altered-Audio-Editor.msix
#
# The three names come from Partner Center (Product identity) once the app's name is reserved. Until
# then stand-ins are used, which the Store would refuse, so nothing can be sent in by mistake.
param(
  [Parameter(Mandatory)] [string] $Program,
  [Parameter(Mandatory)] [string] $Version,
  [Parameter(Mandatory)] [string] $Out,
  [string] $Name = $env:STORE_IDENTITY_NAME,
  [string] $Publisher = $env:STORE_PUBLISHER,
  [string] $PublisherDisplayName = $env:STORE_PUBLISHER_NAME,
  [switch] $SelfSign
)
$ErrorActionPreference = "Stop"
if (-not $Name) { $Name = "TheGCRN.AlteredAudioEditor.NotReserved" }
if (-not $Publisher) { $Publisher = "CN=Not reserved yet" }
if (-not $PublisherDisplayName) { $PublisherDisplayName = "The GCRN" }

$root = Split-Path $PSScriptRoot -Parent
$tools = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" |
  Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1
if (-not $tools) { throw "The Windows SDK (makeappx.exe) was not found." }
$tools = $tools.DirectoryName
function Run($exe, [string[]] $with) {
  & (Join-Path $tools $exe) @with | Out-Host
  if ($LASTEXITCODE -ne 0) { throw "$exe failed ($LASTEXITCODE)." }
}

$stage = Join-Path ([IO.Path]::GetTempPath()) ("msix-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $stage | Out-Null
Copy-Item (Join-Path $Program "*") $stage -Recurse
# The portable zip calls the program by its full name; in the package it has its short one.
$long = Join-Path $stage "Altered Audio Editor.exe"
if (Test-Path $long) { Move-Item $long (Join-Path $stage "altered-audio-editor.exe") }
if (-not (Test-Path (Join-Path $stage "altered-audio-editor.exe"))) { throw "No program in $Program." }
# A folder of settings beside the program is for the portable copy only.
Remove-Item (Join-Path $stage "portable") -ErrorAction Ignore
Copy-Item (Join-Path $root "packaging/msix/images") $stage -Recurse
# Tells the program that the Store keeps it up to date, so it never looks for updates itself.
"This copy came from the Microsoft Store, which keeps it up to date." | Set-Content (Join-Path $stage "store-copy.txt")

# The kinds of audio file are the installer's list, so the two never differ.
$conf = Get-Content (Join-Path $root "src-tauri/tauri.conf.json") -Raw | ConvertFrom-Json
$audio = ($conf.bundle.fileAssociations | Where-Object { $_.name -eq "Audio File" }).ext
$types = ($audio | ForEach-Object { "              <uap:FileType>.$_</uap:FileType>" }) -join "`n"
$plain = { param($s) [Security.SecurityElement]::Escape($s) }
$manifest = Get-Content (Join-Path $root "packaging/msix/AppxManifest.xml") -Raw
$manifest = $manifest.Replace("{AudioTypes}", $types).Replace("{Name}", (& $plain $Name)).
  Replace("{PublisherDisplayName}", (& $plain $PublisherDisplayName)).
  Replace("{Publisher}", (& $plain $Publisher)).
  # The Store wants four numbers and keeps the last one for itself.
  Replace("{Version}", "$Version.0")
[IO.File]::WriteAllText((Join-Path $stage "AppxManifest.xml"), $manifest)

# The index of pictures, so Windows takes the one made for each size and place.
$pri = Join-Path ([IO.Path]::GetTempPath()) "priconfig.xml"
Run "makepri.exe" @("createconfig", "/cf", $pri, "/dq", "en-US", "/o")
Run "makepri.exe" @("new", "/pr", $stage, "/cf", $pri, "/mn", (Join-Path $stage "AppxManifest.xml"), "/of", (Join-Path $stage "resources.pri"), "/o")

New-Item -ItemType Directory -Force -Path (Split-Path ([IO.Path]::GetFullPath($Out)) -Parent) | Out-Null
Run "makeappx.exe" @("pack", "/d", $stage, "/p", $Out, "/o")
Remove-Item $stage -Recurse -Force

if ($SelfSign) {
  $cert = New-SelfSignedCertificate -Type Custom -Subject $Publisher -KeyUsage DigitalSignature `
    -FriendlyName "Try the package" -CertStoreLocation "Cert:\CurrentUser\My" `
    -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
  $try = [IO.Path]::ChangeExtension($Out, ".try.msix")
  Copy-Item $Out $try -Force
  Run "signtool.exe" @("sign", "/fd", "SHA256", "/sha1", $cert.Thumbprint, $try)
  Export-Certificate -Cert $cert -FilePath ([IO.Path]::ChangeExtension($Out, ".cer")) | Out-Null
}
Write-Host "Made $Out ($Name, version $Version.0)."
