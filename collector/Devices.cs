// PrimaPorts — liste native des périphériques présents (SetupAPI), en un seul passage.
// Remplace Win32_PnPEntity + GetDeviceProperties : ~10× plus rapide que CIM.
// Compilé à la volée par collect.ps1 (Add-Type, C# 5 : compatible Windows PowerShell 5.1).
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Net.NetworkInformation;
using System.Runtime.InteropServices;
using System.Text;

namespace PrimaPorts
{
    public class DeviceNode
    {
        public string InstanceId, Name, Class, Service, Manufacturer, BusDesc, Parent;
        public int Problem;
        public long Address = -1;
        public bool InLocalMachine;
        public bool LocalKnown;   // Windows a dit si le périphérique fait partie du PC
        public bool BtConnected;
        public long BtClassOfDevice;
        public int BtBattery = -1;
    }

    public class EjectResult
    {
        public int Code;          // CONFIGRET : 0 = réussi
        public int Veto;          // PNP_VETO_TYPE : raison du refus
        public string VetoName;   // programme, service ou appareil qui bloque
    }

    public static class Devices
    {
        [StructLayout(LayoutKind.Sequential)]
        struct SP_DEVINFO_DATA { public int cbSize; public Guid ClassGuid; public int DevInst; public IntPtr Reserved; }
        [StructLayout(LayoutKind.Sequential)]
        struct DEVPROPKEY { public Guid fmtid; public uint pid; public DEVPROPKEY(string g, uint p) { fmtid = new Guid(g); pid = p; } }

        const int DIGCF_PRESENT = 0x2, DIGCF_ALLCLASSES = 0x4;
        const uint TYPE_UINT32 = 0x7, TYPE_BYTE = 0x3, TYPE_BOOL = 0x11, TYPE_STRING = 0x12;

        static readonly DEVPROPKEY DeviceDesc = new DEVPROPKEY("a45c254e-df1c-4efd-8020-67d146a850e0", 2);
        static readonly DEVPROPKEY Service = new DEVPROPKEY("a45c254e-df1c-4efd-8020-67d146a850e0", 6);
        static readonly DEVPROPKEY ClassName = new DEVPROPKEY("a45c254e-df1c-4efd-8020-67d146a850e0", 9);
        static readonly DEVPROPKEY Manufacturer = new DEVPROPKEY("a45c254e-df1c-4efd-8020-67d146a850e0", 13);
        static readonly DEVPROPKEY FriendlyName = new DEVPROPKEY("a45c254e-df1c-4efd-8020-67d146a850e0", 14);
        static readonly DEVPROPKEY Address = new DEVPROPKEY("a45c254e-df1c-4efd-8020-67d146a850e0", 30);
        static readonly DEVPROPKEY BusDesc = new DEVPROPKEY("540b947e-8b40-45bc-a8a2-6a0b894cbda2", 4);
        static readonly DEVPROPKEY ProblemCode = new DEVPROPKEY("4340a6c5-93fa-4706-972c-7b648008a5a7", 3);
        static readonly DEVPROPKEY Parent = new DEVPROPKEY("4340a6c5-93fa-4706-972c-7b648008a5a7", 8);
        static readonly DEVPROPKEY InLocalMachine = new DEVPROPKEY("8c7ed206-3f8a-4827-b3ab-ae9e1faefc6c", 4);
        static readonly DEVPROPKEY BtConnected = new DEVPROPKEY("83da6326-97a6-4088-9453-a1923f573b29", 15);
        static readonly DEVPROPKEY BtCod = new DEVPROPKEY("2bd67d8b-8beb-48d5-87e0-6cda3428040a", 10);
        static readonly DEVPROPKEY BtBattery = new DEVPROPKEY("104ea319-6ee2-4701-bd47-8ddbf425bbe5", 2);

        [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern IntPtr SetupDiGetClassDevs(IntPtr guid, string enumerator, IntPtr parent, int flags);
        [DllImport("setupapi.dll", SetLastError = true)]
        static extern bool SetupDiEnumDeviceInfo(IntPtr set, int index, ref SP_DEVINFO_DATA info);
        [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern bool SetupDiGetDeviceInstanceId(IntPtr set, ref SP_DEVINFO_DATA info, StringBuilder id, int size, out int required);
        [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern bool SetupDiGetDevicePropertyW(IntPtr set, ref SP_DEVINFO_DATA info, ref DEVPROPKEY key, out uint type, byte[] buf, int size, out int required, int flags);
        [DllImport("setupapi.dll")]
        static extern bool SetupDiDestroyDeviceInfoList(IntPtr set);

        public static List<DeviceNode> Read()
        {
            var list = new List<DeviceNode>();
            IntPtr set = SetupDiGetClassDevs(IntPtr.Zero, null, IntPtr.Zero, DIGCF_PRESENT | DIGCF_ALLCLASSES);
            if (set == new IntPtr(-1)) return list;
            var buf = new byte[2048];
            var sb = new StringBuilder(512);
            try
            {
                for (int i = 0; ; i++)
                {
                    var info = new SP_DEVINFO_DATA(); info.cbSize = Marshal.SizeOf(info);
                    if (!SetupDiEnumDeviceInfo(set, i, ref info)) break;
                    int req;
                    sb.Length = 0;
                    if (!SetupDiGetDeviceInstanceId(set, ref info, sb, sb.Capacity, out req)) continue;
                    var d = new DeviceNode { InstanceId = sb.ToString() };
                    d.Name = Str(set, ref info, FriendlyName, buf) ?? Str(set, ref info, DeviceDesc, buf);
                    d.Class = Str(set, ref info, ClassName, buf);
                    d.Service = Str(set, ref info, Service, buf);
                    d.Manufacturer = Str(set, ref info, Manufacturer, buf);
                    d.BusDesc = Str(set, ref info, BusDesc, buf);
                    d.Parent = Str(set, ref info, Parent, buf);
                    d.Problem = (int)Num(set, ref info, ProblemCode, buf, 0);
                    d.Address = Num(set, ref info, Address, buf, -1);
                    long local = Num(set, ref info, InLocalMachine, buf, -1);
                    d.LocalKnown = local != -1;
                    d.InLocalMachine = local > 0;
                    if (d.InstanceId.StartsWith("BTH", StringComparison.OrdinalIgnoreCase))
                    {
                        d.BtConnected = Num(set, ref info, BtConnected, buf, 0) != 0;
                        d.BtClassOfDevice = Num(set, ref info, BtCod, buf, 0);
                        d.BtBattery = (int)Num(set, ref info, BtBattery, buf, -1);
                    }
                    list.Add(d);
                }
            }
            finally { SetupDiDestroyDeviceInfoList(set); }
            return list;
        }

        // ------------------------------------------------------------ éjection (« Retirer le périphérique en toute sécurité »)
        [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)]
        static extern int CM_Locate_DevNodeW(out int devInst, string instanceId, int flags);
        [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)]
        static extern int CM_Request_Device_EjectW(int devInst, out int vetoType, StringBuilder vetoName, int nameLength, int flags);

        /// <summary>
        /// Demande à Windows d'arrêter l'appareil pour qu'il puisse être débranché. Comme un nom de veto est demandé,
        /// Windows n'affiche aucune fenêtre : en cas de refus, il dit pourquoi (programme qui utilise le disque…).
        /// Code 0 : éjecté. Code 13 (CR_NO_SUCH_DEVNODE) : appareil déjà parti.
        /// </summary>
        public static EjectResult Eject(string instanceId)
        {
            var r = new EjectResult();
            int dev;
            r.Code = CM_Locate_DevNodeW(out dev, instanceId, 0);
            if (r.Code != 0) return r;
            var name = new StringBuilder(260);
            int veto;
            r.Code = CM_Request_Device_EjectW(dev, out veto, name, name.Capacity, 0);
            r.Veto = veto;
            r.VetoName = name.ToString();
            return r;
        }

        static string Str(IntPtr set, ref SP_DEVINFO_DATA info, DEVPROPKEY key, byte[] buf)
        {
            uint type; int req;
            if (!SetupDiGetDevicePropertyW(set, ref info, ref key, out type, buf, buf.Length, out req, 0) || type != TYPE_STRING || req < 2) return null;
            return Encoding.Unicode.GetString(buf, 0, req - 2);
        }

        static long Num(IntPtr set, ref SP_DEVINFO_DATA info, DEVPROPKEY key, byte[] buf, long fallback)
        {
            uint type; int req;
            if (!SetupDiGetDevicePropertyW(set, ref info, ref key, out type, buf, buf.Length, out req, 0)) return fallback;
            if (type == TYPE_UINT32) return BitConverter.ToUInt32(buf, 0);
            if (type == TYPE_BYTE) return buf[0];
            if (type == TYPE_BOOL) return buf[0] != 0 ? 1 : 0;
            return fallback;
        }
    }

    // Connexion Wi‑Fi en cours (API Wi‑Fi de Windows, service « Configuration automatique WLAN »)
    public class WifiInfo
    {
        public string Ssid;
        public int Signal;       // qualité du signal, 0 à 100
        public int Generation;   // 4 (802.11n), 5 (ac), 6 (ax), 7 (be) ; 0 si plus ancienne
        public int Channel;
        public int Mhz;          // fréquence centrale du canal
        public double RxMbps, TxMbps;
    }

    // Réseau : détails Wi‑Fi et relevé des compteurs de toutes les connexions (débit en direct)
    // Sortie vidéo du PC qui porte chaque écran (carte graphique + connecteur) : toujours la même prise physique,
    // quel que soit l'écran branché. Empreinte courte (FNV-1a), identique à celle de la version Rust.
    public static class Displays
    {
        [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(uint flags, out uint paths, out uint modes);
        [DllImport("user32.dll")] static extern int QueryDisplayConfig(uint flags, ref uint paths, byte[] pathInfo, ref uint modes, byte[] modeInfo, IntPtr topology);
        [DllImport("user32.dll")] static extern int DisplayConfigGetDeviceInfo(byte[] packet);
        const uint QDC_ALL_PATHS = 1;
        const int PATH = 72, MODE = 64, TARGET_NAME = 420, ADAPTER_NAME = 276;

        public static string Fingerprint(string text)
        {
            ulong h = 0xcbf29ce484222325UL;
            foreach (byte b in Encoding.UTF8.GetBytes(text.ToLowerInvariant())) { h ^= b; h = unchecked(h * 0x100000001b3UL); }
            return (h & 0xFFFFFFFFFFFFUL).ToString("x12");
        }

        static string Wide(byte[] b, int offset, int chars)
        {
            string s = Encoding.Unicode.GetString(b, offset, chars * 2);
            int z = s.IndexOf('\0');
            return z >= 0 ? s.Substring(0, z) : s;
        }

        // Identifiant de l'écran (DISPLAY\DELA1B2\5&…, en majuscules) → empreinte de sa sortie vidéo
        public static Dictionary<string, string> Outputs()
        {
            var map = new Dictionary<string, string>();
            uint np, nm;
            if (GetDisplayConfigBufferSizes(QDC_ALL_PATHS, out np, out nm) != 0) return map;
            var paths = new byte[np * PATH]; var modes = new byte[nm * MODE];
            if (QueryDisplayConfig(QDC_ALL_PATHS, ref np, paths, ref nm, modes, IntPtr.Zero) != 0) return map;
            for (int i = 0; i < np; i++)
            {
                int o = i * PATH;
                if (BitConverter.ToInt32(paths, o + 60) == 0) continue;            // targetInfo.targetAvailable
                var name = new byte[TARGET_NAME];
                BitConverter.GetBytes(2).CopyTo(name, 0);                            // DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME
                BitConverter.GetBytes(TARGET_NAME).CopyTo(name, 4);
                Array.Copy(paths, o + 20, name, 8, 8);                               // targetInfo.adapterId
                Array.Copy(paths, o + 28, name, 16, 4);                              // targetInfo.id
                if (DisplayConfigGetDeviceInfo(name) != 0) continue;
                uint tech = BitConverter.ToUInt32(name, 24), connector = BitConverter.ToUInt32(name, 32);
                string path = Wide(name, 164, 128);                                  // \\?\DISPLAY#DELA1B2#5&…#{guid}
                var parts = path.Replace(@"\\?\", "").Split('#');
                if (parts.Length < 3) continue;
                string instance = (parts[0] + "\\" + parts[1] + "\\" + parts[2]).ToUpperInvariant();
                var adapter = new byte[ADAPTER_NAME];
                BitConverter.GetBytes(4).CopyTo(adapter, 0);                         // DISPLAYCONFIG_DEVICE_INFO_GET_ADAPTER_NAME
                BitConverter.GetBytes(ADAPTER_NAME).CopyTo(adapter, 4);
                Array.Copy(paths, o + 20, adapter, 8, 8);
                if (DisplayConfigGetDeviceInfo(adapter) != 0) continue;
                string adapterPath = Wide(adapter, 20, 128);
                if (adapterPath.Length == 0 || map.ContainsKey(instance)) continue;
                map[instance] = Fingerprint(adapterPath + "|" + tech.ToString(CultureInfo.InvariantCulture) + "|" + connector.ToString(CultureInfo.InvariantCulture));
            }
            return map;
        }

        [StructLayout(LayoutKind.Sequential)]
        struct SYSTEM_POWER_STATUS { public byte ACLineStatus, BatteryFlag, BatteryLifePercent, SystemStatusFlag; public int BatteryLifeTime, BatteryFullLifeTime; }
        [DllImport("kernel32.dll")] static extern bool GetSystemPowerStatus(out SYSTEM_POWER_STATUS s);
        [DllImport("powrprof.dll")] static extern int PowerDeterminePlatformRoleEx(uint version);
        [DllImport("powrprof.dll")] [return: MarshalAs(UnmanagedType.U1)] static extern bool GetPwrCapabilities([Out] byte[] caps);
        // PC portable ou tablette : type déclaré par le fabricant (2 : portable, 8 : tablette), ou écran rabattable
        // (LidPresent, troisième octet de SYSTEM_POWER_CAPABILITIES)
        public static bool IsLaptop()
        {
            int role = PowerDeterminePlatformRoleEx(2);
            if (role == 2 || role == 8) return true;
            byte[] caps = new byte[256];
            return GetPwrCapabilities(caps) && caps[2] != 0;
        }

        // [secteur, batterie présente]
        public static bool[] PowerLine()
        {
            SYSTEM_POWER_STATUS s;
            if (!GetSystemPowerStatus(out s)) return new[] { true, false };
            return new[] { s.ACLineStatus == 1, s.BatteryFlag != 255 && (s.BatteryFlag & 128) == 0 };
        }
    }

    public static class Net
    {
        [DllImport("wlanapi.dll")] static extern int WlanOpenHandle(uint version, IntPtr reserved, out uint negotiated, out IntPtr handle);
        [DllImport("wlanapi.dll")] static extern int WlanCloseHandle(IntPtr handle, IntPtr reserved);
        [DllImport("wlanapi.dll")] static extern void WlanFreeMemory(IntPtr memory);
        [DllImport("wlanapi.dll")] static extern int WlanQueryInterface(IntPtr handle, ref Guid iface, int opcode, IntPtr reserved, out int size, out IntPtr data, IntPtr valueType);
        [DllImport("wlanapi.dll")] static extern int WlanGetNetworkBssList(IntPtr handle, ref Guid iface, IntPtr ssid, int bssType, bool securityEnabled, IntPtr reserved, out IntPtr list);

        const int OPCODE_CURRENT_CONNECTION = 7, OPCODE_CHANNEL = 8, BSS_ANY = 3;
        // WLAN_CONNECTION_ATTRIBUTES : nom du profil (256 caractères) puis WLAN_ASSOCIATION_ATTRIBUTES
        const int ASSOC = 520, SSID_LEN = ASSOC, SSID = ASSOC + 4, BSSID = ASSOC + 40, PHY = ASSOC + 48, SIGNAL = ASSOC + 56, RX = ASSOC + 60, TX = ASSOC + 64;
        // WLAN_BSS_LIST : 8 octets d'en-tête puis des WLAN_BSS_ENTRY de 360 octets (BSSID à 40, fréquence à 92)
        const int BSS_HEADER = 8, BSS_SIZE = 360, BSS_BSSID = 40, BSS_FREQ = 92;

        // Depuis Windows 11 24H2, lire le réseau Wi‑Fi en cours (nom, signal, point d'accès) passe par l'autorisation de
        // localisation : le premier appel refusé fait apparaître une demande de Windows. PrimaPorts ne lit donc ces
        // détails que si l'autorisation est déjà donnée (« allowed »), ou si l'utilisateur les a demandés dans la fiche du
        // Wi‑Fi (« asked »), et seulement fenêtre ouverte (« off » sinon).
        public static string WifiMode = "allowed";
        /// <summary>Après Wifi() : null, « ask » (accord à demander) ou « denied » (refus de Windows)</summary>
        public static string Access;
        const int LOCATION_BUILD = 26100;
        const string LOCATION = @"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\location";
        // Après un refus, seule la collecte réessaie, pas le relevé de chaque seconde
        static bool readable;
        static readonly TimeSpan SignalEvery = TimeSpan.FromSeconds(10);
        static readonly Dictionary<string, KeyValuePair<DateTime, int>> signals = new Dictionary<string, KeyValuePair<DateTime, int>>();

        static string Reg(Microsoft.Win32.RegistryKey root, string path, string name)
        {
            try { using (var k = root.OpenSubKey(path)) return k == null ? null : k.GetValue(name) as string; }
            catch { return null; }
        }
        static bool NeedsLocation()
        {
            int build;
            return !int.TryParse(Reg(Microsoft.Win32.Registry.LocalMachine, @"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber"), out build) || build >= LOCATION_BUILD;
        }
        static bool Allowed(Microsoft.Win32.RegistryKey root, string path) { return string.Equals(Reg(root, path, "Value"), "Allow", StringComparison.OrdinalIgnoreCase); }
        static bool LocationAllowed()
        {
            return Allowed(Microsoft.Win32.Registry.LocalMachine, LOCATION) && Allowed(Microsoft.Win32.Registry.CurrentUser, LOCATION) && Allowed(Microsoft.Win32.Registry.CurrentUser, LOCATION + @"\NonPackaged");
        }

        static IntPtr Open()
        {
            uint v; IntPtr h;
            try { return WlanOpenHandle(2, IntPtr.Zero, out v, out h) == 0 ? h : IntPtr.Zero; }
            catch (DllNotFoundException) { return IntPtr.Zero; }   // Windows sans Wi‑Fi (serveur)
        }

        /// <summary>Connexion Wi‑Fi de l'interface {guid}, ou null. details : canal et fréquence (plus lent)</summary>
        public static WifiInfo Wifi(string guid, bool details)
        {
            Access = null; readable = false;
            if (WifiMode == "off") return null;
            bool needs = NeedsLocation();
            if (needs && WifiMode != "asked" && !LocationAllowed()) { Access = "ask"; return null; }
            WifiInfo w = null;
            IntPtr h = Open();
            if (h != IntPtr.Zero)
            {
                try { w = Query(h, new Guid(guid), details); }
                catch { }
                finally { WlanCloseHandle(h, IntPtr.Zero); }
            }
            readable = w != null;
            if (w == null && needs) Access = "denied";
            return w;
        }

        static WifiInfo Query(IntPtr h, Guid g, bool details)
        {
            int size; IntPtr data;
            if (WlanQueryInterface(h, ref g, OPCODE_CURRENT_CONNECTION, IntPtr.Zero, out size, out data, IntPtr.Zero) != 0 || data == IntPtr.Zero) return null;
            var w = new WifiInfo();
            byte[] bssid = new byte[6];
            IntPtr ssidCopy = Marshal.AllocHGlobal(36);
            try
            {
                if (size < TX + 4) return null;
                int len = Math.Min(32, Marshal.ReadInt32(data, SSID_LEN));
                byte[] raw = new byte[len];
                Marshal.Copy(new IntPtr(data.ToInt64() + SSID), raw, 0, len);
                w.Ssid = Encoding.UTF8.GetString(raw);
                byte[] ssidStruct = new byte[36];
                Marshal.Copy(new IntPtr(data.ToInt64() + SSID_LEN), ssidStruct, 0, 36);
                Marshal.Copy(ssidStruct, 0, ssidCopy, 36);
                Marshal.Copy(new IntPtr(data.ToInt64() + BSSID), bssid, 0, 6);
                switch (Marshal.ReadInt32(data, PHY)) { case 7: w.Generation = 4; break; case 8: w.Generation = 5; break; case 10: w.Generation = 6; break; case 11: w.Generation = 7; break; }
                w.Signal = Math.Min(100, Marshal.ReadInt32(data, SIGNAL));
                w.RxMbps = Math.Round((uint)Marshal.ReadInt32(data, RX) / 1000.0);
                w.TxMbps = Math.Round((uint)Marshal.ReadInt32(data, TX) / 1000.0);
                WlanFreeMemory(data); data = IntPtr.Zero;
                if (!details) return w;
                if (WlanQueryInterface(h, ref g, OPCODE_CHANNEL, IntPtr.Zero, out size, out data, IntPtr.Zero) == 0 && data != IntPtr.Zero)
                {
                    if (size >= 4) w.Channel = Marshal.ReadInt32(data);
                    WlanFreeMemory(data); data = IntPtr.Zero;
                }
                // Fréquence du point d'accès auquel le PC est associé : seule façon de distinguer 5 et 6 GHz
                IntPtr list;
                if (WlanGetNetworkBssList(h, ref g, ssidCopy, BSS_ANY, false, IntPtr.Zero, out list) == 0 && list != IntPtr.Zero)
                {
                    int n = Marshal.ReadInt32(list, 4);
                    for (int i = 0; i < n; i++)
                    {
                        IntPtr e = new IntPtr(list.ToInt64() + BSS_HEADER + (long)i * BSS_SIZE);
                        byte[] b = new byte[6];
                        Marshal.Copy(new IntPtr(e.ToInt64() + BSS_BSSID), b, 0, 6);
                        bool same = true;
                        for (int k = 0; k < 6; k++) if (b[k] != bssid[k]) same = false;
                        if (same) { w.Mhz = Marshal.ReadInt32(e, BSS_FREQ) / 1000; break; }
                    }
                    WlanFreeMemory(list);
                }
                return w;
            }
            finally
            {
                if (data != IntPtr.Zero) WlanFreeMemory(data);
                Marshal.FreeHGlobal(ssidCopy);
            }
        }

        /// <summary>
        /// Relevé de toutes les connexions actives, en JSON : [{ id, rx, tx, linkMbps, signal? }] (octets depuis
        /// l'activation). L'interface en déduit le débit d'une seconde à l'autre.
        /// </summary>
        public static string Samples()
        {
            var sb = new StringBuilder("[");
            IntPtr h = IntPtr.Zero; bool opened = false;
            try
            {
                foreach (var ni in NetworkInterface.GetAllNetworkInterfaces())
                {
                    if (ni.OperationalStatus != OperationalStatus.Up || ni.NetworkInterfaceType == NetworkInterfaceType.Loopback || ni.NetworkInterfaceType == NetworkInterfaceType.Tunnel) continue;
                    IPInterfaceStatistics st;
                    try { st = ni.GetIPStatistics(); } catch { continue; }
                    string signal = "";
                    if (ni.NetworkInterfaceType == NetworkInterfaceType.Wireless80211 && readable)
                    {
                        // Signal relu toutes les 10 s : il varie lentement, et chaque lecture compte comme un accès à la localisation
                        KeyValuePair<DateTime, int> last;
                        if (!signals.TryGetValue(ni.Id, out last) || DateTime.UtcNow - last.Key >= SignalEvery || DateTime.UtcNow < last.Key)
                        {
                            if (!opened) { h = Open(); opened = true; }
                            WifiInfo w = null;
                            if (h != IntPtr.Zero) { try { w = Query(h, new Guid(ni.Id), false); } catch { } }
                            last = new KeyValuePair<DateTime, int>(DateTime.UtcNow, w == null ? -1 : w.Signal);
                            signals[ni.Id] = last;
                        }
                        if (last.Value >= 0) signal = ",\"signal\":" + last.Value.ToString(CultureInfo.InvariantCulture);
                    }
                    if (sb.Length > 1) sb.Append(',');
                    sb.Append("{\"id\":\"NET:").Append(ni.Id.ToUpperInvariant().Replace("\\", "").Replace("\"", ""))
                      .Append("\",\"rx\":").Append(st.BytesReceived.ToString(CultureInfo.InvariantCulture))
                      .Append(",\"tx\":").Append(st.BytesSent.ToString(CultureInfo.InvariantCulture))
                      .Append(",\"linkMbps\":").Append(Math.Round(ni.Speed / 1e6).ToString(CultureInfo.InvariantCulture))
                      .Append(signal).Append('}');
                }
            }
            finally { if (h != IntPtr.Zero) WlanCloseHandle(h, IntPtr.Zero); }
            return sb.Append(']').ToString();
        }
    }
}
