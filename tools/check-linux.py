#!/usr/bin/env python3
"""Essaie RustPorts comme un utilisateur, dans un PC virtuel où l'on branche et débranche de vrais appareils (simulés par QEMU).

  - Lancement : la fenêtre s'affiche, l'icône et son menu apparaissent près de l'horloge.
  - Branchements à chaud : clavier inconnu, clé USB, chargeur ; chacun donne sa notification, sans rien relancer.
  - Éjection depuis l'icône : refusée tant qu'un programme se sert de la clé (il est nommé), puis acceptée.
  - Démarrage avec la session, relance, fermeture, bureau sans icônes.
  - Hors ligne : pas un paquet n'est envoyé sur le réseau. Mémoire et calcul, fenêtre fermée.
  - Journal technique : ni le nom de l'utilisateur, ni celui du PC.
  - Wi‑Fi (nom du réseau, signal, canal) et écran (définition, fréquence), avec des cartes simulées par le noyau.
  Toutes les étapes sont menées, même si l'une d'elles échoue ; le contrôle échoue à la fin.

    python3 tools/check-linux.py --noyau DOSSIER [--programme /usr/bin/RustPorts] [--collecteur rustports-collect] [--images DOSSIER]
"""
import argparse, base64, html, json, os, re, subprocess, sys, time
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'linux'))
from pc import PC

a = argparse.ArgumentParser()
a.add_argument('--noyau', required=True)
a.add_argument('--programme', default='/usr/bin/RustPorts')
a.add_argument('--collecteur')
a.add_argument('--images')
a = a.parse_args()
DONNEES = '/home/jean/.config/RustPorts'
rates = []


def etape(nom, corps):
    try:
        detail = corps()
        print(f'OK     {nom}{f" : {detail}" if detail else ""}', flush=True)
    except Exception as e:
        rates.append(nom)
        print(f'ÉCHEC  {nom} : {e}', flush=True)


def attendre(quoi, fini, delai=60):
    """Attend que `fini()` donne quelque chose, et le renvoie"""
    fin = time.time() + delai
    while time.time() < fin:
        r = fini()
        if r:
            return r
        time.sleep(0.5)
    raise RuntimeError(f'{quoi} : rien après {delai} s')


def exiger(vrai, message):
    if not vrai:
        raise RuntimeError(message)


# Clé USB de l'essai : une image de disque au nom de volume connu
image = os.path.join(os.environ.get('RUNNER_TEMP', '/tmp'), f'cle-{os.getpid()}.img')
subprocess.run(['truncate', '-s', '64M', image], check=True)
subprocess.run(['mkfs.vfat', '-n', 'PHOTOS', image], check=True, stdout=subprocess.DEVNULL)
debut = time.time()
pc = PC(a.noyau, ['-drive', f'if=none,id=cle,file={image},format=raw'])
print(f'PC virtuel : Linux {pc.dedans("uname -r")}, prêt en {time.time() - debut:.0f} s{"" if pc.kvm else " (sans KVM : lent)"}', flush=True)


def faits(quoi='notification'):
    return [f for f in map(json.loads, pc.dedans('cat /tmp/bureau.jsonl 2>/dev/null').splitlines()) if f['quoi'] == quoi]


def notification(motif, depuis, delai=60):
    """Première notification dont le titre ou le texte correspond, parmi celles arrivées après les `depuis` premières"""
    return attendre(f'notification « {motif} »', lambda: next((f for f in faits()[depuis:] if re.search(motif, f'{f["titre"]} | {f["texte"]}')), None), delai)


def journal():
    return pc.dedans(f'cat {DONNEES}/diagnostic.log 2>/dev/null')


def icone():
    return json.loads(pc.bureau('icone'))


def dessinee():
    """La fenêtre montre l'interface : un moteur web en panne ne laisserait qu'un fond uni"""
    return int(pc.session('import -window root png:- | identify -format %k png:- 2>/dev/null') or 0) > 60


def photo(nom):
    attendre('interface dessinée', dessinee)
    if a.images:
        brut = pc.session('import -window root png:- | base64 -w0')
        os.makedirs(a.images, exist_ok=True)
        open(os.path.join(a.images, nom + '.png'), 'wb').write(base64.b64decode(brut))


def lancer(options=''):
    # Couleurs enregistrées par l'interface dès qu'elle a reçu ses données : la preuve qu'elle est chargée
    pc.dedans(f'rm -f {DONNEES}/window.json')
    pc.session(f'cd; setsid {a.programme} {options} >/tmp/rustports.txt 2>&1 </dev/null &')


def visible():
    return pc.session('xdotool search --onlyvisible --name "^RustPorts$" 2>/dev/null')


try:
    # Programmes de l'essai rangés où l'utilisateur ordinaire peut les lire
    for nom in ('programme', 'collecteur'):
        chemin = getattr(a, nom)
        if chemin and not chemin.startswith('/usr/'):
            pc.dedans(f'install -m 755 {os.path.abspath(chemin)} /usr/local/bin/')
            setattr(a, nom, '/usr/local/bin/' + os.path.basename(chemin))
    # Seul réseau : une carte factice par où sortirait tout paquet. Rien ne doit y passer
    pc.dedans('charger dummy; sysctl -qw net.ipv6.conf.default.disable_ipv6=1; ip link add sortie type dummy; ip addr add 10.9.9.1/24 dev sortie; ip link set sortie up; ip route add default via 10.9.9.254; ip neigh add 10.9.9.254 lladdr 02:00:00:00:00:01 dev sortie; rm -f /etc/resolv.conf; echo nameserver 10.9.9.253 > /etc/resolv.conf')
    paquets = int(pc.dedans('cat /sys/class/net/sortie/statistics/tx_packets'))
    pc.dedans('charger test_power; echo off > /sys/module/test_power/parameters/ac_online; echo off > /sys/module/test_power/parameters/usb_online; echo discharging > /sys/module/test_power/parameters/battery_status')
    pc.session('setsid $PYTHON /usr/local/bin/bureau.py servir >/tmp/bureau.txt 2>&1 </dev/null &')
    attendre('faux bureau', lambda: faits('pret'))
    lancer()

    def lancement():
        t = time.time()
        attendre('interface chargée', lambda: 'bg' in pc.dedans(f'cat {DONNEES}/window.json 2>/dev/null'), 180)
        attendre('fenêtre visible', visible)
        photo('1-fenetre')
        return f'{time.time() - t:.0f} s · {next((l.split("Z ", 1)[1] for l in journal().splitlines() if "démarrage" in l), "?")}'
    etape('Lancement, fenêtre affichée', lancement)

    def menu():
        i = icone()
        exiger(i['titre'] or i['infobulle'], f'icône sans nom : {i}')
        exiger(any('Ouvrir RustPorts' in m for m in i['menu']) and any('Quitter' in m for m in i['menu']), f'menu : {i["menu"]}')
        exiger(i['images'], 'icône sans image')
        return f'{i["infobulle"]} · {" / ".join(i["menu"])}'
    etape('Icône près de l’horloge et son menu', menu)

    def cacher():
        pc.bureau('clic')
        attendre('fenêtre cachée', lambda: not visible())
        n = notification('reste actif', 0)
        return n['texte']
    etape('Clic sur l’icône : fenêtre cachée', cacher)

    def clavier():
        n = len(faits())
        pc.brancher('usb-kbd', 'clavier')
        r = notification('clavier', n)
        return f'{r["titre"]} · {r["texte"][:60]}…'
    etape('Clavier inconnu branché : prévenu', clavier)

    def cle():
        n = len(faits())
        pc.brancher('usb-storage,drive=cle,serial=4C53000123', 'cle')
        r = notification('Branché', n)
        exiger('QEMU' in r['titre'], r)
        return f'{r["titre"]} · {r["texte"]}'
    etape('Clé USB branchée : notification', cle)

    def ouverte():
        # Ce que fait le bureau quand on clique sur la clé
        attendre('volume ouvert', lambda: 'Mounted' in pc.session('udisksctl mount -b /dev/sda 2>&1'))
        return attendre('« Éjecter … (PHOTOS) » dans le menu', lambda: next((m for m in icone()['menu'] if 'jecter' in m and 'PHOTOS' in m), None))
    etape('Clé ouverte : proposée à l’éjection, avec son nom', ouverte)

    def occupee():
        n = len(faits())
        # Programme au nom piégé : le bureau y lirait une balise
        pc.session('D=$(findmnt -no TARGET /dev/sda); echo bonjour > $D/note.txt; cp /usr/bin/tail "/tmp/<b>tail&co"; setsid "/tmp/<b>tail&co" -f $D/note.txt >/dev/null 2>&1 </dev/null &')
        time.sleep(1)
        pc.bureau('menu jecter')
        r = notification('impossible', n)
        exiger('&lt;b&gt;tail&amp;co' in r['texte'], r)
        return html.unescape(r['texte'])
    etape('Éjection refusée tant qu’un programme s’en sert', occupee)

    def ejectee():
        n = len(faits())
        pc.dedans('pkill "b>tail"')
        pc.bureau('menu jecter')
        r = notification('Peut être débranché', n)
        attendre('clé arrêtée', lambda: pc.dedans('ls /sys/block') .find('sda') < 0)
        time.sleep(3)
        apres = [f for f in faits()[n + 1:] if 'QEMU' in f['titre'] and 'ébranché' in f['texte']]
        exiger(not apres, f'annoncée deux fois : {apres}')
        exiger(not any('jecter' in m for m in icone()['menu']), 'toujours dans le menu')
        return r['texte']
    etape('Éjection acceptée, tout est écrit sur la clé', ejectee)

    def secteur():
        n = len(faits())
        pc.dedans('echo on > /sys/module/test_power/parameters/ac_online; echo charging > /sys/module/test_power/parameters/battery_status')
        r = notification('Chargeur', n)
        return f'{r["titre"]} · {r["texte"]}'
    etape('Chargeur branché : notification', secteur)

    def demarrage():
        pc.bureau('menu "démarrage du PC"')
        f = '/home/jean/.config/autostart/rustports.desktop'
        texte = attendre('fichier de démarrage', lambda: pc.dedans(f'cat {f} 2>/dev/null'))
        exiger('--hidden' in texte, texte)
        exiger(not pc.dedans(f'desktop-file-validate {f}'), pc.dedans(f'desktop-file-validate {f}'))
        exiger(any(m.startswith('☑') for m in icone()['menu']), 'case non cochée')
        pc.bureau('menu "démarrage du PC"')
        attendre('fichier retiré', lambda: not pc.dedans(f'ls {f} 2>/dev/null'))
        return next(l for l in texte.splitlines() if l.startswith('Exec'))
    etape('Lancer au démarrage du PC', demarrage)

    def consommation():
        attendre('fenêtre détruite', lambda: not pc.dedans('pgrep -u jean WebKitWebProces'), 60)
        temps = lambda: sum(map(int, pc.dedans('for p in $(pgrep -u jean "RustPorts|WebKit"); do cut -d" " -f14,15 /proc/$p/stat; done').split()))
        t0 = temps()
        time.sleep(15)
        ms = (temps() - t0) * 10
        ko = {l.split()[0]: int(l.split()[1]) for l in pc.dedans('for p in $(pgrep -u jean "RustPorts|WebKit"); do echo $(cat /proc/$p/comm) $(awk "/^Private_Dirty/{print \\$2}" /proc/$p/smaps_rollup); done').splitlines()}
        return f'{ms} ms de calcul en 15 s · mémoire propre : ' + ', '.join(f'{k} {v // 1024} Mo' for k, v in ko.items())
    etape('Fenêtre fermée : mémoire et calcul', consommation)

    def relance():
        pc.dedans(f'rm -f {DONNEES}/window.json')
        sortie = pc.session(f'timeout 30 {a.programme}; echo code $?')
        exiger('code 0' in sortie, sortie)
        attendre('fenêtre rouverte', visible, 90)
        exiger(len(pc.dedans('pgrep -u jean -x RustPorts').split()) == 1, 'deux programmes à la fois')
        photo('2-rouverte')
    etape('Relancé : la fenêtre existante se rouvre', relance)

    def horsligne():
        n = int(pc.dedans('cat /sys/class/net/sortie/statistics/tx_packets')) - paquets
        exiger(n == 0, f'{n} paquets envoyés')
        # Le contrôle verrait bien un paquet : en voici un
        pc.dedans('timeout 1 bash -c "echo x > /dev/udp/10.9.9.253/53"')
        exiger(int(pc.dedans('cat /sys/class/net/sortie/statistics/tx_packets')) > paquets, 'ce contrôle ne mesure rien')
        return 'aucun paquet envoyé'
    etape('Hors ligne', horsligne)

    def quitter():
        pc.bureau('menu Quitter')
        attendre('programme arrêté', lambda: not pc.dedans('pgrep -u jean -x RustPorts'), 30)
        texte = journal()
        exiger(texte.rstrip().endswith('arrêt normal'), texte[-300:])
        exiger('PLANTAGE' not in texte, texte)
        exiger('jean' not in texte.lower() and 'pc-virtuel' not in texte, 'nom de l’utilisateur ou du PC dans le journal')
        droits = pc.dedans(f'stat -c %a {DONNEES}')
        exiger(droits == '700', f'dossier lisible par d’autres : {droits}')
        return f'{len(texte.splitlines())} lignes au journal, rien de personnel'
    etape('Quitter depuis le menu, journal anonyme', quitter)

    def sans_icones():
        pc.dedans('pkill -f "[b]ureau.py"; rm -f /tmp/bureau.jsonl')   # crochets : la commande ne se vise pas elle-même
        pc.session('setsid $PYTHON /usr/local/bin/bureau.py servir --sans-icones >/tmp/bureau.txt 2>&1 </dev/null &')
        attendre('faux bureau', lambda: faits('pret'))
        lancer()
        attendre('fenêtre visible', visible, 180)
        attendre('interface dessinée', dessinee)
        # Clic sur la croix, en haut à droite de la fenêtre
        pc.session('eval $(xdotool search --onlyvisible --name "^RustPorts$" getwindowgeometry --shell); xdotool mousemove $((X + WIDTH - 23)) $((Y + 30)) click 1')
        r = notification('reste actif', 0)
        exiger('menu des applications' in r['texte'], r)
        return r['texte']
    etape('Bureau sans icônes (GNOME) : on sait comment rouvrir la fenêtre', sans_icones)

    if a.collecteur:
        def brut():
            s = json.loads(pc.session(f'{a.collecteur}'))
            return f'{len(s["devices"])} appareils, {len(s["ports"])} prises, batterie {s["power"]["batteryPercent"]} % · {pc.session(a.collecteur + " --bench 20")}'
        etape('Collecteur seul, et sa vitesse', brut)

        def simules():
            # Deux cartes Wi‑Fi simulées par le noyau, l'une point d'accès de l'autre, et un écran virtuel
            pc.dedans('charger mac80211_hwsim vkms')
            # Un vrai système donne la carte graphique à la personne assise devant le PC (logind)
            attendre('carte graphique', lambda: pc.dedans('chmod a+rw /dev/dri/card* && ls /dev/dri 2>/dev/null'))
            pc.dedans(r"""printf 'interface=wlan0\ndriver=nl80211\nssid=Réseau d essai\nhw_mode=g\nchannel=6\nieee80211n=1\nwmm_enabled=1\n' > /tmp/ap.conf; printf 'network={\nssid="Réseau d essai"\nkey_mgmt=NONE\n}\n' > /tmp/sta.conf""")
            pc.dedans('hostapd -B /tmp/ap.conf; wpa_supplicant -B -i wlan1 -c /tmp/sta.conf')
            lire = lambda: json.loads(pc.session(f'{a.collecteur} --raw'))
            wifi = lambda s: next((d for d in s['devices'] if d['connection'] == 'wifi' and ['iface', 'wlan1'] in d['info']), None)
            infos = dict(attendre('Wi‑Fi connecté', lambda: wifi(lire()))['info'])
            exiger((infos.get('ssid'), infos.get('band'), infos.get('channel')) == ('Réseau d essai', '2.4', 6) and infos.get('signal', 0) > 50, infos)
            ecran = next((e['mode'] for e in lire()['diagnostic']['displays'] if e['connector'].startswith('Virtual')), None)
            exiger(ecran and ecran['w'] >= 640 and ecran['hz'] >= 50, f'écran virtuel : {ecran}')
            return f'{infos["ssid"]}, signal {infos["signal"]} %, canal {infos["channel"]} · écran {ecran["w"]} × {ecran["h"]}, {ecran["hz"]} Hz'
        etape('Wi‑Fi et écran simulés par le noyau', simules)
finally:
    if rates or sys.exc_info()[0]:
        print('--- journal\n' + journal()[-3000:] + '\n--- sortie\n' + pc.dedans('tail -c 1500 /tmp/rustports.txt; tail -c 600 /tmp/bureau.txt; tail -c 600 /tmp/udisks.log') + '\n--- console\n' + pc.console()[-1500:])
    pc.arreter()
    os.unlink(image)
print(f'{time.time() - debut:.0f} s')
if rates:
    sys.exit('Contrôle raté : ' + ', '.join(rates))
