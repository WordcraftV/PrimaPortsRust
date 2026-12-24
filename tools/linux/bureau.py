#!/usr/bin/env python3
"""Faux bureau pour les contrôles automatiques : il reçoit les notifications et affiche les icônes près de l'horloge.

    bureau.py servir [--sans-icones]   tient les deux services du bureau, et note tout dans $BUREAU (une ligne JSON par fait)
    bureau.py icone                    ce que montre l'icône de RustPorts : titre, infobulle, menu
    bureau.py clic                     clic gauche sur l'icône
    bureau.py menu TEXTE               clic sur l'entrée du menu qui contient TEXTE
"""
import json, os, sys, time
import dbus, dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

JOURNAL = os.environ.get('BUREAU', '/tmp/bureau.jsonl')
WATCHER, ITEM, MENU = 'org.kde.StatusNotifierWatcher', 'org.kde.StatusNotifierItem', 'com.canonical.dbusmenu'
PROPS = 'org.freedesktop.DBus.Properties'


def noter(quoi, **detail):
    with open(JOURNAL, 'a', encoding='utf-8') as f:
        f.write(json.dumps({'quoi': quoi, 't': round(time.time(), 1), **detail}, ensure_ascii=False) + '\n')


class Notifications(dbus.service.Object):
    n = 0

    @dbus.service.method('org.freedesktop.Notifications', in_signature='susssasa{sv}i', out_signature='u')
    def Notify(self, app, remplace, icone, titre, texte, actions, indices, duree):
        Notifications.n += 1
        noter('notification', app=str(app), icone=str(icone), titre=str(titre), texte=str(texte))
        return dbus.UInt32(Notifications.n)

    @dbus.service.method('org.freedesktop.Notifications', out_signature='as')
    def GetCapabilities(self):
        return ['body', 'body-markup', 'actions']   # comme GNOME, KDE ou XFCE : les balises y sont lues

    @dbus.service.method('org.freedesktop.Notifications', out_signature='ssss')
    def GetServerInformation(self):
        return ('bureau', 'essai', '1', '1.2')

    @dbus.service.method('org.freedesktop.Notifications', in_signature='u')
    def CloseNotification(self, n):
        pass


class Watcher(dbus.service.Object):
    items = []

    @dbus.service.method(WATCHER, in_signature='s', sender_keyword='qui')
    def RegisterStatusNotifierItem(self, service, qui=None):
        Watcher.items.append(str(service) if not str(service).startswith('/') else str(qui))
        noter('icone', service=Watcher.items[-1])
        self.StatusNotifierItemRegistered(service)

    @dbus.service.method(WATCHER, in_signature='s')
    def RegisterStatusNotifierHost(self, service):
        pass

    @dbus.service.signal(WATCHER, signature='s')
    def StatusNotifierItemRegistered(self, service):
        pass

    @dbus.service.method(PROPS, in_signature='ss', out_signature='v')
    def Get(self, interface, nom):
        return self.GetAll(interface)[nom]

    @dbus.service.method(PROPS, in_signature='s', out_signature='a{sv}')
    def GetAll(self, interface):
        return {'IsStatusNotifierHostRegistered': dbus.Boolean(True), 'ProtocolVersion': dbus.Int32(0), 'RegisteredStatusNotifierItems': dbus.Array(Watcher.items, signature='s')}


def servir(icones):
    DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus()
    noms = [dbus.service.BusName('org.freedesktop.Notifications', bus)]
    Notifications(bus, '/org/freedesktop/Notifications')
    if icones:
        noms.append(dbus.service.BusName(WATCHER, bus))
        Watcher(bus, '/StatusNotifierWatcher')
    noter('pret')
    GLib.MainLoop().run()


def objet(bus):
    """Service de l'icône de RustPorts, et chemin de son menu"""
    items = dbus.Interface(bus.get_object(WATCHER, '/StatusNotifierWatcher'), PROPS).Get(WATCHER, 'RegisteredStatusNotifierItems')
    if not items:
        raise SystemExit('aucune icône')
    o = bus.get_object(items[-1], '/StatusNotifierItem')
    return items[-1], o, dbus.Interface(o, PROPS).GetAll(ITEM)


def entrees(bus):
    service, _, p = objet(bus)
    m = dbus.Interface(bus.get_object(service, p['Menu']), MENU)
    m.AboutToShow(0)
    _, racine = m.GetLayout(0, -1, dbus.Array([], signature='s'))
    return m, [(int(i), {str(k): v for k, v in props.items()}) for i, props, _ in racine[2]]


def main():
    ordre = sys.argv[1] if len(sys.argv) > 1 else ''
    if ordre == 'servir':
        return servir('--sans-icones' not in sys.argv)
    bus = dbus.SessionBus()
    if ordre == 'icone':
        _, _, p = objet(bus)
        _, menu = entrees(bus)
        lignes = ['—' if e.get('type') == 'separator' else ('☑ ' if e.get('toggle-state') == 1 else '') + str(e.get('label', '')) for _, e in menu]
        tailles = [f'{int(l)}x{int(h)}' for l, h, _ in p.get('IconPixmap', [])]
        print(json.dumps({'titre': str(p.get('Title', '')), 'infobulle': ' '.join(filter(None, map(str, (p.get('ToolTip') or ('', '', '', ''))[2:4]))), 'images': tailles, 'menu': lignes}, ensure_ascii=False))
    elif ordre == 'clic':
        dbus.Interface(objet(bus)[1], ITEM).Activate(0, 0)
    elif ordre == 'menu':
        m, menu = entrees(bus)
        voulu = next((i for i, e in menu if sys.argv[2] in str(e.get('label', ''))), None)
        if voulu is None:
            raise SystemExit(f'« {sys.argv[2]} » absent du menu')
        m.Event(voulu, 'clicked', dbus.Int32(0), dbus.UInt32(0))
    else:
        raise SystemExit(__doc__)


main()
