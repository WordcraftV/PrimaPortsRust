<#
  Vérifie la version portable telle qu'un utilisateur la télécharge (intégration continue, sous Windows).
  1. Premier lancement : journal technique anonyme, notifications déclarées.
  2. Faux fichiers système posés à côté du programme, comme dans un dossier Téléchargements piégé : aucun ne doit être
     chargé, et la fenêtre s'ouvre normalement.
  3. Hors ligne : pendant un premier lancement, le moteur web ne contacte aucun serveur et n'en cherche aucun.
    pwsh tools/check-portable.ps1 -Exe PrimaPorts-1.8.0-portable.exe
#>
param([Parameter(Mandatory)][string]$Exe)
if (-not $env:CI) { throw 'Contrôle réservé à la CI : il efface les données de PrimaPorts de ce PC.' }
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path
$system = "$env:SystemRoot\System32"; $data = "$env:APPDATA\PrimaPorts"
function Stop-App { Get-Process PrimaPorts* -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 3 }

# Lance PrimaPorts, attend sa première collecte et l'interface : une fois ses données reçues, elle fait enregistrer ses
# couleurs dans window.json. Donne les bibliothèques chargées (lanceur et application).
function Get-Loaded([string]$Path, [hashtable]$Options = @{}) {
    Stop-App
    Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
    Start-Process $Path -WorkingDirectory (Split-Path $Path) @Options
    $log = "$data\diagnostic.log"; $layout = "$data\window.json"
    function Test-Text([string]$File, [string]$Pattern) { [bool]((Get-Content $File -Raw -Encoding utf8 -ErrorAction SilentlyContinue) -match $Pattern) }
    for ($i = 0; $i -lt 90 -and -not ((Test-Text $log 'collecte :') -and (Test-Text $layout '"bg":"#')); $i++) { Start-Sleep 1 }
    if (-not (Test-Path $log)) { throw 'PrimaPorts ne démarre pas' }
    if ($i -eq 90) { Get-Content $log -Encoding utf8 | Out-Host; throw $(if (Test-Text $log 'collecte :') { "L'interface ne se charge pas" } else { 'Aucune collecte au journal' }) }
    foreach ($q in Get-Process PrimaPorts*) { try { $q.Modules.FileName } catch { "illisible : $($q.ProcessName)" } }
}
$first = @(Get-Loaded $Exe)
$log = Get-Content "$data\diagnostic.log" -Encoding utf8
$log
if ($log -match [regex]::Escape($env:USERNAME) -or $log -match [regex]::Escape($env:COMPUTERNAME)) { throw "Nom de l'utilisateur ou du PC dans le journal" }
if (-not (Test-Path 'HKCU:\Software\Classes\AppUserModelId\fr.primatoria.primaports')) { throw 'Notifications non déclarées' }
'Premier lancement : correct'

# Une vraie bibliothèque de Windows, sans rapport, sous le nom de chacune de celles que PrimaPorts charge
$names = @($first | Where-Object { $_ -like "$system\*.dll" } | Split-Path -Leaf | Sort-Object -Unique)
$trap = (New-Item -ItemType Directory -Force (Join-Path $env:RUNNER_TEMP 'Telechargements')).FullName
foreach ($n in $names) { Copy-Item "$system\mpr.dll" (Join-Path $trap $n) }
"$($names.Count) faux fichiers système posés à côté du programme"
$copy = Join-Path $trap (Split-Path $Exe -Leaf); Copy-Item $Exe $copy
$loaded = @(Get-Loaded $copy | Where-Object { $_ -like "$trap\*.dll" })
Stop-App
if ($loaded) { throw "Faux fichiers chargés par PrimaPorts : $($loaded -join ', ')" }
"PrimaPorts : les $($names.Count) faux fichiers sont ignorés, et la fenêtre s'ouvre"

# Journal réseau du moteur web (Chromium) : chaque ligne porte le numéro de son type, défini en tête de fichier
$net = Join-Path $env:RUNNER_TEMP 'reseau.json'
[void](Get-Loaded $Exe @{ ArgumentList = "--log-net-log=$net" })
Start-Sleep 5
Stop-App
$text = [IO.File]::ReadAllText($net)
foreach ($name in 'TCP_CONNECT_ATTEMPT', 'UDP_BYTES_SENT', 'HOST_RESOLVER_SYSTEM_TASK', 'HOST_RESOLVER_DNS_TASK') {
    $id = [regex]::Match($text, "`"$name`":(\d+)").Groups[1].Value
    if (-not $id) { throw "Journal réseau illisible : « $name » absent" }
    if ($text -match "`"time`":`"\d+`",`"type`":$id\}") { throw "Connexion ou recherche de serveur : $name — $(([regex]::Matches($text, 'https?://[^/"\\]+').Value | Sort-Object -Unique) -join ', ')" }
}
'Hors ligne : aucune connexion, aucune recherche de serveur'
