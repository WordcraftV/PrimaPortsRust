<#
  Vérifie les fichiers à télécharger tels qu'un utilisateur les lance (intégration continue, sous Windows).
  - Premier lancement : données de la version Electron (PrimaPorts 1.x) reprises, notifications déclarées.
  - Faux fichiers système à côté du programme, comme dans un dossier Téléchargements piégé : ni la version portable ni
    l'installeur n'en chargent un seul, et tout fonctionne. Un programme témoin, sans protection, doit s'y laisser
    prendre : sinon ce contrôle ne prouverait rien.
  - Relance juste après un arrêt brutal, quand le moteur web du lancement précédent tourne peut-être encore.
  - Journal technique : ni le nom de l'utilisateur, ni celui du PC.
  - Hors ligne : RustPorts ne cherche ni ne joint aucun serveur, et WebView2 non plus.
  - Ancien nom : jusqu'à la 2.5.1, cette version s'appelait PrimaPorts. Réglages, apparence et démarrage avec Windows sont
    repris, une fois l'ancienne version quittée.
  - Mise à jour : rien n'est perdu et la fenêtre s'ouvre, même si le moteur web de la version précédente, aux options parfois
    différentes, tourne encore.
  Toutes les étapes sont menées, même si l'une d'elles échoue ; le contrôle échoue à la fin.
    pwsh tools/check-portable.ps1 -Exe RustPorts-2.6.0-portable.exe -Setup RustPorts-Setup-2.6.0.exe -Control rustports-collect.exe
#>
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Control, [string[]]$Previous)
if (-not $env:CI) { throw 'Contrôle réservé à la CI : il efface les données de RustPorts de ce PC.' }
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path; $Setup = (Resolve-Path $Setup).Path; $Control = (Resolve-Path $Control).Path
$system = "$env:SystemRoot\System32"
# Données : les nôtres, celles de cette version sous son ancien nom, celles de la version Electron. Puis les dossiers de WebView2.
$new = "$env:APPDATA\RustPorts"; $former = "$env:APPDATA\PrimaPorts 2"; $old = "$env:APPDATA\PrimaPorts"
$id = 'io.github.wordcraftv.rustports'; $formerId = 'fr.primatoria.primaports'
$web = "$env:LOCALAPPDATA\$id"; $formerWeb = "$env:LOCALAPPDATA\$formerId"
function New-Folder([string]$Name) { (New-Item -ItemType Directory -Force (Join-Path $env:RUNNER_TEMP $Name)).FullName }

$failed = @(); $normal = @()
function Test-Step([string]$Name, [scriptblock]$Body) {
    try { $detail = & $Body; "OK     $Name$(if ($detail) { " : $detail" })" }
    catch { $script:failed += $Name; "ÉCHEC  $Name : $($_.Exception.Message)" }
}

# ---------------------------------------------------------------- lancer et arrêter RustPorts
# Processus du moteur web de RustPorts (d'autres programmes utilisent WebView2)
function Get-WebView { Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -like "*$id*" -or $_.CommandLine -like "*$formerId*" } }

# Arrêt brutal, comme depuis le Gestionnaire des tâches. Sauf avec -Now, attend aussi la fin du moteur web.
function Stop-App([switch]$Now) {
    foreach ($q in @(Get-Process RustPorts*, PrimaPorts* -ErrorAction SilentlyContinue)) { $q | Stop-Process -Force; [void]$q.WaitForExit(20000) }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not $Now -and (Get-WebView)) {
        if ($clock.Elapsed.TotalSeconds -gt 40) {
            Write-Host 'Moteur web toujours là 40 s après RustPorts : arrêté de force'
            Get-WebView | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
        }
        Start-Sleep 1
    }
}

# Lance RustPorts fenêtre ouverte et attend que l'interface soit chargée : une fois ses données reçues, elle fait
# enregistrer ses couleurs dans window.json. Donne les bibliothèques chargées par RustPorts et par son moteur web.
function Start-App([string]$Path) {
    $p = Start-Process $Path -WorkingDirectory (Split-Path $Path) -PassThru
    $null = $p.Handle   # sans cela, le code de sortie n'est pas gardé
    $p
}
function Get-Loaded([string]$Path, [string]$Data = $new, $Process) {
    $layout = "$Data\window.json"
    if (Test-Path $layout) { Remove-Item $layout }
    $p = if ($Process) { $Process } else { Start-App $Path }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not ((Get-Content $layout -Raw -ErrorAction SilentlyContinue) -match '"bg":"#')) {
        if ($p.HasExited) { throw ("RustPorts s'arrête au démarrage (code 0x{0:X8})" -f $p.ExitCode) }
        if ($clock.Elapsed.TotalSeconds -gt 45) { Show-State $p; throw "l'interface ne se charge pas" }
        Start-Sleep -Milliseconds 200
    }
    $p.Refresh()
    Write-Host ('       interface chargée en {0:N1} s, fenêtre « {1} »' -f $clock.Elapsed.TotalSeconds, $p.MainWindowTitle)
    Start-Sleep 5   # débit en direct, Wi-Fi… : des bibliothèques sont chargées après coup
    if ($p.HasExited) { throw ("RustPorts s'est arrêté (code 0x{0:X8})" -f $p.ExitCode) }
    $web = @(Get-WebView)
    if (-not $web) { Show-State $p; throw 'moteur web introuvable' }
    foreach ($id in @($p.Id) + $web.ProcessId) { try { (Get-Process -Id $id).Modules.FileName } catch { "illisible : $id" } }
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

# ---------------------------------------------------------------- dans un dossier normal
Stop-App
Remove-Item $new, $former, $old -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $old | Out-Null
'{"chargerW": 65}' | Set-Content "$old\settings.json"
Test-Step 'Premier lancement, fenêtre cachée' {
    $p = Start-Process $Exe -ArgumentList '--hidden' -PassThru
    $null = $p.Handle
    Start-Sleep 12
    if ($p.HasExited) { throw "RustPorts s'est arrêté (code $($p.ExitCode))" }
    Stop-App
    if (-not ((Get-Content "$new\diagnostic.log" -Encoding utf8) -match 'collecte :')) { throw 'aucune collecte au journal' }
    if ((Get-Content "$new\settings.json" -Raw | ConvertFrom-Json).chargerW -ne 65) { throw 'réglages de la version 1.x non repris' }
    if (-not (Test-Path "HKCU:\Software\Classes\AppUserModelId\$id")) { throw 'notifications non déclarées' }
}
Test-Step 'Fenêtre ouverte' { $script:normal = @(Get-Loaded $Exe | Sort-Object -Unique) }
Stop-App

# ---------------------------------------------------------------- au milieu de faux fichiers système
# Avant la première ligne du programme, Windows ne protège que ses bibliothèques les plus courantes (« KnownDLLs ») et les
# noms « api-ms-win-… ». Une autre, même prise dans son dossier, peut en demander une nouvelle, cherchée d'abord à côté du
# programme : elle doit être chargée au premier usage (voir src-tauri/build.rs).
function Get-StartupImports([string]$Path) {
    $bytes = [IO.File]::ReadAllBytes($Path)
    $head = [Reflection.PortableExecutable.PEReader]::new([IO.MemoryStream]::new($bytes)).PEHeaders
    function Get-Offset([int]$Address) { $s = $head.SectionHeaders[$head.GetContainingSectionIndex($Address)]; $Address - $s.VirtualAddress + $s.PointerToRawData }
    # Table d'importation : cinq nombres par bibliothèque, le quatrième donne l'adresse de son nom ; zéro à la fin
    for ($i = Get-Offset $head.PEHeader.ImportTableDirectory.RelativeVirtualAddress; $name = [BitConverter]::ToInt32($bytes, $i + 12); $i += 20) {
        $from = Get-Offset $name
        [Text.Encoding]::ASCII.GetString($bytes, $from, [Array]::IndexOf($bytes, [byte]0, $from) - $from)
    }
}
Test-Step 'Bibliothèques demandées au démarrage' {
    $known = @((Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\KnownDLLs').PSObject.Properties.Value) + 'ntdll.dll'
    $all = @(Get-StartupImports $Exe)
    $bad = @($all | Where-Object { $_ -notin $known -and $_ -notmatch '^(api|ext)-ms-' })
    if ($bad) { throw "non protégées par Windows, à charger au premier usage : $($bad -join ', ')" }
    "$($all.Count), toutes protégées par Windows"
}

# Un faux pour chaque bibliothèque de Windows : une vraie, sans rapport, sous le nom d'une autre. Si Windows la prend pour
# la bonne, elle ne contient pas ce qui est demandé et le programme ne fonctionne pas.
$trap = New-Folder 'Telechargements'
$names = (Get-ChildItem "$system\*.dll").Name
foreach ($n in $names) { [IO.File]::Copy("$system\mpr.dll", "$trap\$n") }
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
Test-Step 'Témoin sans protection : piégé' {
    if (-not (Test-Control (New-Folder 'Dossier sain'))) { throw 'il ne fonctionne pas, même dans un dossier sain' }
    if (Test-Control $trap) { throw 'il ne se laisse pas prendre : ce contrôle ne prouve rien' }
}

# Lance un exemplaire de RustPorts et vérifie qu'aucun faux n'est chargé ; sinon, dit quelle bibliothèque l'a demandé
function Test-Trapped([string]$Path) {
    $loaded = @(Get-Loaded $Path | Where-Object { $_ -like "$trap\*.dll" } | Split-Path -Leaf | Sort-Object -Unique)
    if (-not $loaded) { return }
    $files = @($normal -like "$system\*.dll")
    throw 'faux fichiers chargés : ' + (($loaded | ForEach-Object {
        $by = if ($files) { (Select-String -Path $files -Pattern $_ -SimpleMatch -Encoding ascii -List).Filename }
        "$_ (demandé par $($by -join ', '))"
    }) -join ' ; ')
}
Test-Step 'Version portable, au milieu des faux fichiers' {
    $copy = Join-Path $trap 'RustPorts.exe'; Copy-Item $Exe $copy
    Test-Trapped $copy
}
Stop-App
Test-Step 'Installeur, au milieu des faux fichiers' {
    $copy = Join-Path $trap 'RustPorts-Setup.exe'; Copy-Item $Setup $copy
    $i = Start-Process $copy -ArgumentList '/S' -WorkingDirectory $trap -PassThru
    $null = $i.Handle
    if (-not $i.WaitForExit(90000)) { $i.Kill(); throw 'il ne se termine pas' }
    if ($i.ExitCode) { throw ('code 0x{0:X8}' -f $i.ExitCode) }
    Test-Trapped "$env:LOCALAPPDATA\RustPorts\RustPorts.exe"
}

# ---------------------------------------------------------------- relance et journal
Test-Step 'Relance juste après un arrêt brutal' {
    Stop-App -Now
    $left = @(Get-WebView).Count
    [void](Get-Loaded $Exe)
    "$left processus du moteur web encore là"
}
Stop-App
Test-Step 'Journal anonyme' {
    $log = Get-Content "$new\diagnostic.log" -Encoding utf8
    $log | Out-Host
    if ($log -match [regex]::Escape($env:USERNAME) -or $log -match [regex]::Escape($env:COMPUTERNAME)) { throw "nom de l'utilisateur ou du PC" }
}
# ---------------------------------------------------------------- Internet
# De lui-même, WebView2 contacte Microsoft : RustPorts le lui interdit (voir src-tauri/src/window.rs). Son journal réseau dit
# ce qu'il a cherché, joint et envoyé : un événement par ligne, dont les types sont définis sur la première.
function Read-NetLog([string]$File) {
    if (-not (Test-Path $File)) { throw 'journal réseau absent' }
    $lines = [IO.File]::ReadAllLines($File)
    $types = ($lines[0].TrimEnd(',') + '}' | ConvertFrom-Json -AsHashtable).constants.logEventTypes
    $r = [ordered]@{ URL_REQUEST_START_JOB = @(); HOST_RESOLVER_SYSTEM_TASK = @(); HOST_RESOLVER_DNS_TASK = @(); TCP_CONNECT_ATTEMPT = @(); SOCKET_BYTES_SENT = @(); UDP_BYTES_SENT = @() }
    $names = @{}; foreach ($k in $r.Keys) { if ($null -eq $types[$k]) { throw "journal réseau illisible : « $k » absent" }; $names[[int]$types[$k]] = $k }
    foreach ($line in $lines | Select-Object -Skip 2) {
        if ($line -match '"type":(\d+)\}[,\]]*$' -and ($name = $names[[int]$Matches[1]])) {
            $p = ($line.TrimEnd(',', ']') | ConvertFrom-Json -AsHashtable).params
            $r[$name] += "$($p.url)$($p.address)"   # vide pour une fin d'événement, ou un envoi
        }
    }
    $r
}

# Le journal est demandé par le registre de la machine : la variable d'environnement prévue pour cela est ignorée ici
$policy = 'HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
$net = Join-Path $env:RUNNER_TEMP 'reseau.json'
Remove-Item $web -Recurse -Force   # moteur web comme au premier jour : il demande alors le plus
[Microsoft.Win32.Registry]::SetValue($policy, '*', "--log-net-log=$net")
Test-Step 'Moteur web surveillé pendant une minute' {
    [void](Get-Loaded $Exe)
    if (-not ((Get-WebView).CommandLine -like '*--log-net-log=*')) { throw 'option non transmise à WebView2' }
    Start-Sleep 60
}
Stop-App
Remove-Item "Registry::$policy" -Recurse -Force
Test-Step 'Hors ligne' {
    $r = Read-NetLog $net
    $asked = @($r.URL_REQUEST_START_JOB | Where-Object { $_ })
    $out = @($r.Keys | Where-Object { $_ -ne 'URL_REQUEST_START_JOB' -and $r[$_].Count })
    if ($out) { throw "$($out -join ', ') · serveurs : $(($r.TCP_CONNECT_ATTEMPT | Where-Object { $_ } | Sort-Object -Unique) -join ', ') · demandes : $(($asked | Sort-Object -Unique) -join ', ')" }
    "$($asked.Count) demandes de WebView2, aucune n'a quitté le PC"
}

# ---------------------------------------------------------------- ancien nom et mise à jour
# Ce que l'utilisateur doit retrouver : un surnom d'appareil, et le dossier où WebView2 range l'apparence et le schéma du PC
function Set-Mark([string]$Data, [string]$Look) {
    $file = "$Data\settings.json"; $s = @{}
    if (Test-Path $file) { $s = Get-Content $file -Raw | ConvertFrom-Json -AsHashtable }
    $s.names = @{ X = 'Disque photos' }
    $s | ConvertTo-Json -Depth 9 | Set-Content $file
    'marque' | Set-Content "$Look\marque.txt"
}
function Test-Mark {
    if ((Get-Content "$new\settings.json" -Raw | ConvertFrom-Json).names.X -ne 'Disque photos') { throw 'réglages perdus' }
    if (-not (Test-Path "$web\marque.txt")) { throw 'apparence et schéma perdus' }
    if ((Test-Path $former) -or (Test-Path $formerWeb)) { throw 'un ancien dossier reste' }
}
function Clear-Data { Stop-App; Remove-Item $new, $former, $old, $web, $formerWeb -Recurse -Force -ErrorAction SilentlyContinue }

Add-Type -Namespace Win -Name Box -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindow(string cls, string title);
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr window, uint message, System.IntPtr w, System.IntPtr l);
'@
# Attend un message de RustPorts, autre que le précédent
function Wait-Box([IntPtr]$Previous) {
    for ($i = 0; $i -lt 100; $i++) {
        $box = [Win.Box]::FindWindow('#32770', 'RustPorts')
        if ($box -ne 0 -and $box -ne $Previous) { return $box }
        Start-Sleep -Milliseconds 100
    }
    throw 'RustPorts ne demande pas de quitter PrimaPorts'
}
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
Test-Step 'Ancien nom : PrimaPorts 2.x encore ouvert' {
    Clear-Data
    New-Item -ItemType Directory -Force $former, $formerWeb | Out-Null
    Set-Mark $former $formerWeb
    if (-not (Test-Path $run)) { New-Item $run -Force | Out-Null }
    Set-ItemProperty $run PrimaPorts '"C:\ancien\PrimaPorts.exe" --hidden'
    $lock = [Threading.Mutex]::new($true, "$formerId-sim")   # son verrou d'instance unique, comme s'il tournait
    $p = Start-App $Exe
    $box = Wait-Box 0
    [void][Win.Box]::PostMessage($box, 0x111, 1, 0)          # OK, sans l'avoir quitté : la question revient
    $box = Wait-Box $box
    if (Test-Path $new) { throw 'données reprises sans attendre' }
    $lock.Dispose()
    [void][Win.Box]::PostMessage($box, 0x111, 1, 0)
    [void](Get-Loaded $Exe $new $p)
    Test-Mark
    $values = Get-ItemProperty $run
    Remove-ItemProperty $run RustPorts, PrimaPorts -ErrorAction SilentlyContinue
    if ($values.PrimaPorts -or $values.RustPorts -ne "`"$Exe`" --hidden") { throw "démarrage avec Windows : « $($values.PrimaPorts) », « $($values.RustPorts) »" }
}
if (-not $Previous) { 'Aucune version précédente à essayer' }
foreach ($before in $Previous) {
    Test-Step "Mise à jour depuis $(Split-Path $before -Leaf)" {
        Clear-Data
        $data, $look = if ((Split-Path $before -Leaf) -like 'PrimaPorts*') { $former, $formerWeb } else { $new, $web }
        [void](Get-Loaded (Resolve-Path $before).Path $data)
        Stop-App -Now
        Set-Mark $data $look
        Remove-Item "$data\window.json"   # repris avec le reste, il ferait croire que la nouvelle version a déjà affiché l'interface
        $left = @(Get-WebView).Count
        [void](Get-Loaded $Exe)
        Test-Mark
        $log = @(Get-Content "$new\diagnostic.log" -Encoding utf8 -Tail 8 | Where-Object { $_ -match "fenêtre .*essai|PrimaPorts" } | ForEach-Object { $_ -replace '^\S+ ' })
        "$left processus du moteur web encore là$(if ($log) { " ; $($log -join ' ; ')" })"
    }
}
Stop-App
if ($failed) { throw "En échec : $($failed -join ' ; ')" }
