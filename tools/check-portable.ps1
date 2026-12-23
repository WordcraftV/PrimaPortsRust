<#
  Vérifie la version portable telle qu'un utilisateur la télécharge (intégration continue, sous Windows).
  1. Premier lancement : données de la version 1.x reprises, journal technique anonyme, notifications déclarées.
  2. Faux fichiers système posés à côté du programme, comme dans un dossier Téléchargements piégé : aucun ne doit être
     chargé. Un programme témoin, sans protection, doit s'y laisser prendre : sinon ce contrôle ne prouverait rien.
    pwsh tools/check-portable.ps1 -Exe PrimaPorts-2.4.1-portable.exe -Control primaports-collect.exe
#>
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Control)
if (-not $env:CI) { throw 'Contrôle réservé à la CI : il efface les données de PrimaPorts de ce PC.' }
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path; $Control = (Resolve-Path $Control).Path
$system = "$env:SystemRoot\System32"; $old = "$env:APPDATA\PrimaPorts"; $new = "$env:APPDATA\PrimaPorts 2"
function Stop-App { Get-Process PrimaPorts* -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2 }
function New-Folder([string]$Name) { (New-Item -ItemType Directory -Force (Join-Path $env:RUNNER_TEMP $Name)).FullName }

# ---------------------------------------------------------------- 1. premier lancement
Stop-App
Remove-Item $new, $old -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $old | Out-Null
'{"chargerW": 65}' | Set-Content "$old\settings.json"
$p = Start-Process $Exe -ArgumentList '--hidden' -PassThru
Start-Sleep 12
if ($p.HasExited) { throw "PrimaPorts s'est arrêté (code $($p.ExitCode))" }
Stop-App
$log = Get-Content "$new\diagnostic.log" -Encoding utf8
$log
if (-not ($log -match 'collecte :')) { throw 'Aucune collecte au journal' }
if ($log -match [regex]::Escape($env:USERNAME) -or $log -match [regex]::Escape($env:COMPUTERNAME)) { throw "Nom de l'utilisateur ou du PC dans le journal" }
if ((Get-Content "$new\settings.json" -Raw | ConvertFrom-Json).chargerW -ne 65) { throw 'Réglages de la version 1.x non repris' }
if (-not (Test-Path 'HKCU:\Software\Classes\AppUserModelId\fr.primatoria.primaports')) { throw 'Notifications non déclarées' }
'Premier lancement : correct'

# ---------------------------------------------------------------- 2. faux fichiers système à côté du programme
# Lance PrimaPorts fenêtre ouverte et donne les bibliothèques chargées
function Get-Loaded([string]$Path) {
    $p = Start-Process $Path -WorkingDirectory (Split-Path $Path) -PassThru
    Start-Sleep 15
    if ($p.HasExited) { throw "PrimaPorts ne démarre pas (code 0x{0:X8})" -f $p.ExitCode }
    if (-not (Get-CimInstance Win32_Process -Filter "ParentProcessId=$($p.Id) AND Name='msedgewebview2.exe'")) { throw "La fenêtre ne s'ouvre pas" }
    (Get-Process -Id $p.Id).Modules.FileName
    Stop-App
}
# Une vraie bibliothèque de Windows, sans rapport, sous le nom de chacune de celles que PrimaPorts charge : si Windows la
# prend pour la bonne, elle ne contient pas ce qui est demandé et le programme ne démarre pas
$names = @(Get-Loaded $Exe | Where-Object { $_ -like "$system\*.dll" } | Split-Path -Leaf | Sort-Object -Unique)
$trap = New-Folder 'Telechargements'
foreach ($n in $names) { Copy-Item "$system\mpr.dll" (Join-Path $trap $n) }
"$($names.Count) faux fichiers système posés à côté du programme"

# Témoin : pas de fenêtre d'erreur qui attendrait un clic (réglage transmis aux programmes lancés d'ici)
Add-Type -Namespace Win -Name Err -MemberDefinition '[DllImport("kernel32.dll")] public static extern uint SetErrorMode(uint mode);'
[void][Win.Err]::SetErrorMode(0x8003)
function Test-Control([string]$Folder) {
    $copy = Join-Path $Folder 'temoin.exe'; Copy-Item $Control $copy
    $c = Start-Process $copy -WorkingDirectory $Folder -NoNewWindow -PassThru -RedirectStandardOutput (Join-Path $Folder 'temoin.txt')
    $null = $c.Handle   # sans cela, le code de sortie n'est pas gardé
    if (-not $c.WaitForExit(20000)) { $c.Kill(); return $false }
    $c.ExitCode -eq 0
}
if (-not (Test-Control (New-Folder 'Dossier sain'))) { throw 'Le témoin ne fonctionne pas, même dans un dossier sain' }
if (Test-Control $trap) { throw 'Le témoin ne se laisse pas prendre : ce contrôle ne prouve rien' }
'Témoin sans protection : piégé, comme prévu'

$copy = Join-Path $trap 'PrimaPorts.exe'; Copy-Item $Exe $copy
$loaded = @(Get-Loaded $copy | Where-Object { $_ -like "$trap\*.dll" })
if ($loaded) { throw "Faux fichiers chargés par PrimaPorts : $($loaded -join ', ')" }
"PrimaPorts : les $($names.Count) faux fichiers sont ignorés, et la fenêtre s'ouvre"
