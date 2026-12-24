#!/usr/bin/env python3
"""PC virtuel pour essayer RustPorts avec de vrais branchements : un noyau Linux d'Ubuntu, le système de fichiers de la machine
hôte (lu seulement : ce que le PC virtuel écrit disparaît avec lui), et des appareils USB que QEMU branche et débranche.

    from pc import PC
    pc = PC(noyau='…/racine-du-noyau')     dossier où sont extraits linux-image et linux-modules
    pc.dedans('uname -r')                  commande dans le PC virtuel (en administrateur)
    pc.session('RustPorts')                commande dans la session de l'utilisateur
    pc.brancher('usb-kbd', 'clavier')      puis pc.debrancher('clavier')
"""
import glob, os, shutil, socket, subprocess, tempfile, time

ICI = os.path.dirname(os.path.abspath(__file__))
PROJET = os.path.dirname(os.path.dirname(ICI))
# De quoi atteindre le système de fichiers de l'hôte ; le reste se charge ensuite
MODULES = ['virtio_pci', '9pnet_virtio', '9p', 'overlay']


class PC:
    def __init__(self, noyau, options=(), memoire=2048, delai=300):
        self.noyau = os.path.abspath(noyau)
        self.version = os.path.basename(glob.glob(f'{self.noyau}/lib/modules/*')[0])
        self.d = tempfile.mkdtemp(prefix='pc-virtuel-')
        self.delai, self.reste = delai, b''
        self.kvm = kvm = os.access('/dev/kvm', os.W_OK)
        self.p = subprocess.Popen(
            ['qemu-system-x86_64', '-accel', 'kvm' if kvm else 'tcg,thread=multi', '-cpu', 'host' if kvm else 'max', '-smp', str(min(4, os.cpu_count() or 2)), '-m', str(memoire),
             '-kernel', f'{self.noyau}/boot/vmlinuz-{self.version}', '-initrd', self._depart(), '-append', f'console=ttyS0 quiet loglevel=4 rdinit=/init projet={PROJET} noyau={self.noyau}',
             '-nodefaults', '-display', 'none', '-vga', 'none', '-no-reboot', '-nic', 'none', '-virtfs', 'local,path=/,mount_tag=hote,security_model=none,readonly=on,multidevs=remap',
             '-monitor', f'unix:{self.d}/moniteur,server=on,wait=off', '-serial', f'file:{self.d}/console', '-serial', f'unix:{self.d}/commandes,server=on,wait=off',
             '-device', 'qemu-xhci,id=xhci,p2=8,p3=8', *options],
            stdout=open(f'{self.d}/qemu', 'w'), stderr=subprocess.STDOUT)
        self.moniteur, self.commandes = self._relier('moniteur'), self._relier('commandes')
        self.moniteur.settimeout(0.3)
        self._jusqu_a(b'PRET')
        self._moniteur('')

    def _depart(self):
        """Mini-système de départ : busybox et quelques modules, puis tout vient de l'hôte"""
        r = f'{self.d}/depart'
        os.makedirs(f'{r}/m')
        shutil.copy('/bin/busybox', r)
        if not os.path.exists(f'{self.noyau}/lib/modules/{self.version}/modules.dep.bin'):
            subprocess.run(['depmod', '-b', self.noyau, self.version], check=True)
        ordre = []
        for m in MODULES:
            sortie = subprocess.run(['modprobe', '-d', self.noyau, '-S', self.version, '--show-depends', m], capture_output=True, text=True).stdout
            ordre += [l.split()[1] for l in sortie.splitlines() if l.startswith('insmod ') and l.split()[1] not in ordre]
        for i, f in enumerate(ordre):
            subprocess.run(['zstd', '-dqf', f, '-o', f'{r}/m/{i:02}.ko'], check=True) if f.endswith('.zst') else shutil.copy(f, f'{r}/m/{i:02}.ko')
        with open(f'{r}/init', 'w') as f:
            f.write('''#!/busybox sh
/busybox mkdir -p /bin /proc /sys /dev /hote /neuf /ram; /busybox --install -s /bin
mount -t proc proc /proc; mount -t sysfs sys /sys; mount -t devtmpfs dev /dev
for m in /m/*.ko; do insmod $m; done
for c in $(cat /proc/cmdline); do case $c in projet=*) projet=${c#*=};; noyau=*) noyau=${c#*=};; esac; done
mount -t 9p -o trans=virtio,version=9p2000.L,ro,cache=loose,msize=512000 hote /hote || exec sh
mount -t tmpfs -o size=70% ram /ram; mkdir /ram/haut /ram/travail
mount -t overlay -o lowerdir=/hote,upperdir=/ram/haut,workdir=/ram/travail neuf /neuf
for d in proc sys dev; do mount --move /$d /neuf/$d; done
mkdir -p /neuf/dev/pts /neuf/dev/shm; mount -t devpts pts /neuf/dev/pts; mount -t tmpfs shm /neuf/dev/shm; mount -t tmpfs run /neuf/run
hostname pc-virtuel
exec chroot /neuf /bin/bash $projet/tools/linux/invite.sh $projet $noyau
''')
        os.chmod(f'{r}/init', 0o755)
        subprocess.run(f'cd {r} && find . | cpio -o -H newc --quiet | gzip -1 > ../depart.gz', shell=True, check=True)
        return f'{self.d}/depart.gz'

    def _relier(self, nom):
        for _ in range(200):
            try:
                s = socket.socket(socket.AF_UNIX)
                s.connect(f'{self.d}/{nom}')
                return s
            except OSError:
                time.sleep(0.05)
        raise RuntimeError(open(f'{self.d}/qemu').read())

    def _jusqu_a(self, marque, delai=None):
        fin = time.time() + (delai or self.delai)
        while marque not in self.reste:
            self.commandes.settimeout(max(0.1, fin - time.time()))
            try:
                morceau = self.commandes.recv(1 << 16)
            except OSError:
                morceau = b''
            if not morceau:
                raise RuntimeError(f'PC virtuel muet. Console :\n{self.console()[-3000:]}\n{self.reste[-2000:].decode(errors="replace")}')
            self.reste += morceau
        avant, self.reste = self.reste.split(marque, 1)
        return avant.decode(errors='replace').replace('\r', '')

    def console(self):
        return open(f'{self.d}/console', errors='replace').read()

    def dedans(self, commande, delai=None):
        """Sortie d'une commande, sur une ligne, dans le PC virtuel"""
        self.commandes.sendall(commande.replace('\n', '; ').encode() + b'\n')
        sortie = self._jusqu_a(b'=FIN=', delai)
        self._jusqu_a(b'=')   # code de sortie
        return sortie.strip()

    def session(self, commande, delai=None):
        return self.dedans("session '" + commande.replace("'", "'\\''") + "'", delai)

    def bureau(self, ordre):
        return self.session(f'$PYTHON /usr/local/bin/bureau.py {ordre}')

    def _moniteur(self, ordre):
        self.moniteur.sendall(ordre.encode() + b'\n')
        sortie = b''
        try:
            while True:
                sortie += self.moniteur.recv(1 << 16)
        except OSError:
            pass
        sortie = sortie.decode(errors='replace')
        if 'Error' in sortie:
            raise RuntimeError(sortie)
        return sortie

    def brancher(self, appareil, nom, bus='xhci.0'):
        self._moniteur(f'device_add {appareil},bus={bus},id={nom}')

    def debrancher(self, nom):
        self._moniteur(f'device_del {nom}')

    def arreter(self):
        self.p.kill()
        self.p.wait()
        shutil.rmtree(self.d, ignore_errors=True)
