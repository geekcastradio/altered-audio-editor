# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (c) The GeekCast Radio Network, LLC.
# This file is part of Altered Audio Editor.

# Measures a program and everything it starts (the web interface's helper processes count): how
# many processes, how much memory, and how much processor time while idle and while playing.
# Run it once for the current build and once for the native window, with the same audio file:
#
#   .\measure.ps1 -Exe "C:\Program Files\Altered Audio\Altered Audio.exe" -Arguments '"C:\audio\ep.mp3"'
#   .\measure.ps1 -Exe "C:\tools\aae-native.exe" -Arguments '--file "C:\audio\ep.mp3"'
#
# It starts the program, waits for the file to open, measures at rest, asks you to press Play, and
# measures again. It closes the program at the end. Nothing is sent anywhere.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [string]$Arguments = "",
    [int]$RestSeconds = 20,
    [int]$PlaySeconds = 30
)

function Get-Tree([int]$RootId) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
    $ids = New-Object System.Collections.Generic.List[int]
    $ids.Add($RootId)
    for ($i = 0; $i -lt $ids.Count; $i++) {
        foreach ($c in $all | Where-Object { $_.ParentProcessId -eq $ids[$i] }) { $ids.Add([int]$c.ProcessId) }
    }
    $ids | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue } | Where-Object { $_ }
}

function Snapshot([int]$RootId) {
    $p = @(Get-Tree $RootId)
    [pscustomobject]@{
        Processes   = $p.Count
        WorkingSetMB = [math]::Round((($p | Measure-Object WorkingSet64 -Sum).Sum) / 1MB)
        PrivateMB    = [math]::Round((($p | Measure-Object PrivateMemorySize64 -Sum).Sum) / 1MB)
        CpuSeconds   = [math]::Round((($p | Measure-Object { $_.TotalProcessorTime.TotalSeconds } -Sum).Sum), 2)
    }
}

$proc = Start-Process -FilePath $Exe -ArgumentList $Arguments -PassThru
Write-Host "Started $Exe (process $($proc.Id)). Waiting $RestSeconds s for it to settle with the file open..."
Start-Sleep -Seconds $RestSeconds
$rest0 = Snapshot $proc.Id
Start-Sleep -Seconds 10
$rest1 = Snapshot $proc.Id
$idleCpu = [math]::Round(($rest1.CpuSeconds - $rest0.CpuSeconds) / 10 * 100, 1)
Write-Host ""
Write-Host "AT REST: $($rest1.Processes) processes, $($rest1.WorkingSetMB) MB working set, $($rest1.PrivateMB) MB private, about $idleCpu % of one core."
Read-Host "Press Play in the program now (the file should start), then press Enter here"
$play0 = Snapshot $proc.Id
Start-Sleep -Seconds $PlaySeconds
$play1 = Snapshot $proc.Id
$playCpu = [math]::Round(($play1.CpuSeconds - $play0.CpuSeconds) / $PlaySeconds * 100, 1)
Write-Host "PLAYING: $($play1.Processes) processes, $($play1.WorkingSetMB) MB working set, $($play1.PrivateMB) MB private, about $playCpu % of one core over $PlaySeconds s."
Write-Host ""
Write-Host "Copy these two lines back. Closing the program."
Get-Tree $proc.Id | Sort-Object Id -Descending | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }
