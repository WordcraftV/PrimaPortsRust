#!/bin/bash
# Dans le PC virtuel (voir pc.py) : services du système, bureau d'un utilisateur ordinaire, puis les commandes du contrôle.
# $1 : dossier du projet ; $2 : dossier du noyau
export PATH=/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin LANG=C.UTF-8 PROJET=$1 NOYAU=$2 PYTHON=/usr/bin/python3
[ -x /usr/bin/python3.12 ] && PYTHON=/usr/bin/python3.12
exec 3<>/dev/ttyS1; stty -F /dev/ttyS1 raw -echo
charger() { modprobe -d "$NOYAU" -a "$@"; }; export -f charger

mkdir -p /run/dbus /run/user/1000 /var/lib/udisks2 /etc/polkit-1/rules.d; chmod 1777 /tmp; rm -rf /tmp/.X9-lock /tmp/.X11-unix/X9 /tmp/bureau.jsonl
charger usbhid hid-generic usb-storage uas usbnet rndis_host cdc_ether nls_cp437 nls_iso8859-1 nls_utf8 hid-logitech-dj 2>/dev/null
/usr/lib/systemd/systemd-udevd --daemon 2>/dev/null; udevadm trigger --action=add 2>/dev/null
id jean >/dev/null 2>&1 || useradd -m -u 1000 -s /bin/bash jean 2>/dev/null || useradd -m -s /bin/bash jean
chown jean /run/user/1000; chmod 700 /run/user/1000
# Pas de session ouverte à l'écran dans ce PC virtuel : cette règle remplace ce que le système accorde d'office à la personne
# assise devant le PC (« allow_active : yes » dans la politique d'UDisks)
echo 'polkit.addRule(function(a, s) { if (/^org\.freedesktop\.udisks2\.(filesystem-mount|eject-media|power-off-drive)$/.test(a.id) && s.user == "jean") return polkit.Result.YES; });' > /etc/polkit-1/rules.d/10-essai.rules
rm -f /run/dbus/pid; dbus-daemon --system --fork
(/usr/lib/polkit-1/polkitd --no-debug >/tmp/polkit.log 2>&1 &); (/usr/libexec/udisks2/udisksd >/tmp/udisks.log 2>&1 &)

# Le projet est parfois rangé dans un dossier que l'utilisateur ordinaire ne peut pas lire (GitHub)
install -m 755 "$PROJET/tools/linux/bureau.py" /usr/local/bin/bureau.py
# Bureau : écran virtuel, gestionnaire de fenêtres, notifications et icônes. « session COMMANDE » s'exécute dedans.
cat > /usr/local/bin/session <<'S'
#!/bin/bash
exec setpriv --reuid jean --regid jean --init-groups env -i HOME=/home/jean USER=jean PATH=/usr/local/bin:/usr/bin:/bin LANG=fr_FR.UTF-8 DISPLAY=:9 XDG_RUNTIME_DIR=/run/user/1000 XDG_CURRENT_DESKTOP=Essai XDG_SESSION_TYPE=x11 \
  DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus BUREAU=/tmp/bureau.jsonl LIBGL_ALWAYS_SOFTWARE=1 NO_AT_BRIDGE=1 PROJET="$PROJET" PYTHON="$PYTHON" bash -c "$*"
S
chmod +x /usr/local/bin/session; export PROJET PYTHON
(Xvfb :9 -screen 0 1300x900x24 -ac >/tmp/xvfb.log 2>&1 &)
session 'dbus-daemon --session --fork --address=$DBUS_SESSION_BUS_ADDRESS'
echo PRET >&3
while read -r commande <&3; do
  bash -c "$commande" >&3 2>&1 3>&-
  echo "=FIN=$?=" >&3
done
