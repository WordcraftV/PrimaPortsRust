<#
  Vérifie la version portable telle qu'un utilisateur la télécharge (intégration continue, sous Windows).
  1. Premier lancement : données de la version 1.x reprises, journal technique anonyme, notifications déclarées.
  2. Faux fichiers système posés à côté du programme, comme dans un dossier Téléchargements piégé : aucun ne doit être
     chargé, et la fenêtre s'ouvre normalement. Un programme témoin, sans protection, doit s'y laisser prendre : sinon ce
     contrôle ne prouverait rien.
  3. Relance juste après un arrêt brutal, quand le moteur web du lancement précédent tourne encore.
    pwsh tools/check-portable.ps1 -Exe PrimaPorts-2.4.1-portable.exe -Control primaports-collect.exe
#>
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Control)
if (-not $env:CI) { throw 'Contrôle réservé à la CI : il efface les données de PrimaPorts de ce PC.' }
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path; $Control = (Resolve-Path $Control).Path
$system = "$env:SystemRoot\System32"; $old = "$env:APPDATA\PrimaPorts"; $new = "$env:APPDATA\PrimaPorts 2"
function New-Folder([string]$Name) { (New-Item -ItemType Directory -Force (Join-Path $env:RUNNER_TEMP $Name)).FullName }

# Processus du moteur web de PrimaPorts (d'autres programmes utilisent WebView2)
function Get-WebView { Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -like '*fr.primatoria.primaports*' } }

# Arrêt brutal, comme depuis le Gestionnaire des tâches. Le moteur web survit un moment à PrimaPorts : sauf avec -Now, on
# attend sa fin, sinon le lancement suivant s'y raccroche au lieu de démarrer le sien.
function Stop-App([switch]$Now) {
    foreach ($q in @(Get-Process PrimaPorts* -ErrorAction SilentlyContinue)) { $q | Stop-Process -Force; [void]$q.WaitForExit(20000) }
    if ($Now -or -not (Get-WebView)) { return }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (Get-WebView) {
        if ($clock.Elapsed.TotalSeconds -gt 40) {
            'Moteur web toujours là 40 s après PrimaPorts : arrêté de force'
            Get-WebView | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
        }
        Start-Sleep 1
    }
    'Moteur web arrêté {0:N0} s après PrimaPorts' -f $clock.Elapsed.TotalSeconds
}

# Ce qu'il faut pour comprendre un échec sans avoir la machine sous la main
function Show-State($Process) {
    & {
        '--- Journal'; Get-Content "$new\diagnostic.log" -Encoding utf8 -Tail 15
        $Process.Refresh(); "--- Fenêtre : $($Process.MainWindowHandle) « $($Process.MainWindowTitle) »"
        '--- Bibliothèques hors de Windows'; (Get-Process -Id $Process.Id).Modules.FileName | Where-Object { $_ -notlike "$env:SystemRoot\*" }
        '--- WebView2'; Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | ForEach-Object { '{0} lancé par {1} : {2}' -f $_.ProcessId, $_.ParentProcessId, $_.CommandLine }
    } | Out-Host
}

# Lance PrimaPorts fenêtre ouverte et attend que l'interface soit chargée : une fois ses données reçues, elle fait
# enregistrer ses couleurs dans window.json. Donne les bibliothèques chargées par PrimaPorts et par son moteur web.
function Get-Loaded([string]$Path) {
    $layout = "$new\window.json"
    if (Test-Path $layout) { Remove-Item $layout }
    $p = Start-Process $Path -WorkingDirectory (Split-Path $Path) -PassThru
    $null = $p.Handle   # sans cela, le code de sortie n'est pas gardé
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not ((Get-Content $layout -Raw -ErrorAction SilentlyContinue) -match '"bg":"#')) {
        if ($p.HasExited) { throw ('PrimaPorts ne démarre pas (code 0x{0:X8})' -f $p.ExitCode) }
        if ($clock.Elapsed.TotalSeconds -gt 45) { Show-State $p; throw "L'interface ne se charge pas" }
        Start-Sleep -Milliseconds 200
    }
    $p.Refresh()
    Write-Host ('Interface chargée en {0:N1} s, fenêtre « {1} »' -f $clock.Elapsed.TotalSeconds, $p.MainWindowTitle)
    Start-Sleep 5   # débit en direct, Wi-Fi… : des bibliothèques sont chargées après coup
    if ($p.HasExited) { throw ("PrimaPorts s'est arrêté (code 0x{0:X8})" -f $p.ExitCode) }
    $web = @(Get-WebView)
    if (-not $web) { Show-State $p; throw 'Moteur web de PrimaPorts introuvable' }
    foreach ($id in @($p.Id) + $web.ProcessId) { try { (Get-Process -Id $id).Modules.FileName } catch { "illisible : $id" } }
}

# ---------------------------------------------------------------- 1. premier lancement
Stop-App
Remove-Item $new, $old -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $old | Out-Null
'{"chargerW": 65}' | Set-Content "$old\settings.json"
$p = Start-Process $Exe -ArgumentList '--hidden' -PassThru
Start-Sleep 12
if ($p.HasExited) { throw "PrimaPorts s'est arrêté (code $($p.ExitCode))" }
Stop-App
if (-not ((Get-Content "$new\diagnostic.log" -Encoding utf8) -match 'collecte :')) { throw 'Aucune collecte au journal' }
if ((Get-Content "$new\settings.json" -Raw | ConvertFrom-Json).chargerW -ne 65) { throw 'Réglages de la version 1.x non repris' }
if (-not (Test-Path 'HKCU:\Software\Classes\AppUserModelId\fr.primatoria.primaports')) { throw 'Notifications non déclarées' }
'Premier lancement : correct'

# ---------------------------------------------------------------- 2. faux fichiers système à côté du programme
# Une vraie bibliothèque de Windows, sans rapport, sous le nom de chacune de celles que PrimaPorts charge : si Windows la
# prend pour la bonne, elle ne contient pas ce qui est demandé et le programme ne démarre pas
$names = @(Get-Loaded $Exe | Where-Object { $_ -like "$system\*.dll" } | Split-Path -Leaf | Sort-Object -Unique)
Stop-App
$trap = New-Folder 'Telechargements'
foreach ($n in $names) { Copy-Item "$system\mpr.dll" (Join-Path $trap $n) }
"$($names.Count) faux fichiers système posés à côté du programme"

# Témoin : pas de fenêtre d'erreur qui attendrait un clic (réglage transmis aux programmes lancés d'ici)
Add-Type -Namespace Win -Name Err -MemberDefinition '[DllImport("kernel32.dll")] public static extern uint SetErrorMode(uint mode);'
[void][Win.Err]::SetErrorMode(0x8003)
function Test-Control([string]$Folder) {
    $copy = Join-Path $Folder 'temoin.exe'; Copy-Item $Control $copy
    $c = Start-Process $copy -WorkingDirectory $Folder -NoNewWindow -PassThru -RedirectStandardOutput (Join-Path $Folder 'temoin.txt')
    $null = $c.Handle
    if (-not $c.WaitForExit(20000)) { $c.Kill(); return $false }
    $c.ExitCode -eq 0
}
if (-not (Test-Control (New-Folder 'Dossier sain'))) { throw 'Le témoin ne fonctionne pas, même dans un dossier sain' }
if (Test-Control $trap) { throw 'Le témoin ne se laisse pas prendre : ce contrôle ne prouve rien' }
'Témoin sans protection : piégé, comme prévu'

$copy = Join-Path $trap 'PrimaPorts.exe'; Copy-Item $Exe $copy
$loaded = @(Get-Loaded $copy | Where-Object { $_ -like "$trap\*.dll" } | Sort-Object -Unique)
if ($loaded) { throw "Faux fichiers chargés par PrimaPorts : $($loaded -join ', ')" }
"PrimaPorts : les $($names.Count) faux fichiers sont ignorés, et la fenêtre s'ouvre"

# ---------------------------------------------------------------- 3. relance juste après un arrêt brutal
Stop-App -Now
$left = @(Get-WebView).Count
[void](Get-Loaded $Exe)
"Relance immédiate ($left processus du moteur web encore là) : la fenêtre s'ouvre"
Stop-App

# Tout ce qui précède est au journal : ni le nom de l'utilisateur, ni celui du PC
$log = Get-Content "$new\diagnostic.log" -Encoding utf8
$log
if ($log -match [regex]::Escape($env:USERNAME) -or $log -match [regex]::Escape($env:COMPUTERNAME)) { throw "Nom de l'utilisateur ou du PC dans le journal" }
'Journal : anonyme'
