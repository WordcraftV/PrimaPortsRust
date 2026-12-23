// PrimaPorts — lecture de la topologie USB via les IOCTL des hubs (comme USBView), et de l'usure de la batterie.
// Compilé à la volée par collect.ps1 (Add-Type, C# 5 : compatible Windows PowerShell 5.1).
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace PrimaPorts
{
    public class UsbPort
    {
        public string HubInstanceId;
        public bool HubIsRoot;
        public int Port;
        public bool Connected;
        public int Speed;              // 0 low, 1 full, 2 high, 3 super
        public bool SuperSpeedPlus;
        public double SspMbps;         // vitesse exacte en SuperSpeedPlus (10 ou 20 Gbit/s), 0 si Windows ne la donne pas
        // L'appareil pourrait aller plus vite qu'en ce moment (Windows lit ses capacités) : 5 Gbit/s, ou 10 Gbit/s et plus
        public bool SuperSpeedCapable, SuperSpeedPlusCapable;
        public bool PortSupportsUsb3;
        public bool UserConnectable;
        public bool TypeC;
        public int CompanionPort;      // 0 = aucune
        public int Vid, Pid, BcdUsb;
        public bool IsHub;
        public int MaxPowerMa = -1;
        public bool SelfPowered;
    }

    public static class UsbTopology
    {
        static readonly Guid HubInterface = new Guid("f18a0e88-c30c-11d0-8815-00a0c906bed8");
        const int DIGCF_PRESENT = 0x2, DIGCF_DEVICEINTERFACE = 0x10;
        const uint IOCTL_NODE_INFORMATION = 0x220408;
        const uint IOCTL_DESCRIPTOR = 0x220410;
        const uint IOCTL_CONNECTION_EX = 0x220448;
        const uint IOCTL_CONNECTOR_PROPERTIES = 0x220458;
        const uint IOCTL_CONNECTION_EX_V2 = 0x22045C;
        const uint IOCTL_SUPERSPEEDPLUS = 0x220484;   // Windows 10 1809 et suivants (usbiodef.h : fonction 289)

        [StructLayout(LayoutKind.Sequential)]
        struct SP_DEVICE_INTERFACE_DATA { public int cbSize; public Guid InterfaceClassGuid; public int Flags; public IntPtr Reserved; }
        [StructLayout(LayoutKind.Sequential)]
        struct SP_DEVINFO_DATA { public int cbSize; public Guid ClassGuid; public int DevInst; public IntPtr Reserved; }

        [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern IntPtr SetupDiGetClassDevs(ref Guid g, IntPtr e, IntPtr h, int flags);
        [DllImport("setupapi.dll", SetLastError = true)]
        static extern bool SetupDiEnumDeviceInterfaces(IntPtr set, IntPtr info, ref Guid g, int i, ref SP_DEVICE_INTERFACE_DATA d);
        [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern bool SetupDiGetDeviceInterfaceDetail(IntPtr set, ref SP_DEVICE_INTERFACE_DATA d, IntPtr detail, int size, out int required, ref SP_DEVINFO_DATA info);
        [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern bool SetupDiGetDeviceInstanceId(IntPtr set, ref SP_DEVINFO_DATA info, StringBuilder id, int size, out int required);
        [DllImport("setupapi.dll")]
        static extern bool SetupDiDestroyDeviceInfoList(IntPtr set);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        internal static extern SafeFileHandle CreateFile(string name, uint access, uint share, IntPtr sa, uint disp, uint flags, IntPtr tmpl);
        [DllImport("kernel32.dll", SetLastError = true)]
        internal static extern bool DeviceIoControl(SafeFileHandle h, uint code, byte[] inBuf, int inSize, byte[] outBuf, int outSize, out int returned, IntPtr ov);

        public static List<UsbPort> Read()
        {
            var result = new List<UsbPort>();
            foreach (var hub in Interfaces(HubInterface)) try { ReadHub(hub.Key, hub.Value, result); } catch { }
            return result;
        }

        /// <summary>Chemins des interfaces d'un type (hubs USB, batteries), avec l'identifiant du périphérique</summary>
        internal static List<KeyValuePair<string, string>> Interfaces(Guid g)
        {
            var result = new List<KeyValuePair<string, string>>();
            IntPtr set = SetupDiGetClassDevs(ref g, IntPtr.Zero, IntPtr.Zero, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
            if (set == new IntPtr(-1)) return result;
            try
            {
                for (int i = 0; ; i++)
                {
                    var ifd = new SP_DEVICE_INTERFACE_DATA(); ifd.cbSize = Marshal.SizeOf(ifd);
                    if (!SetupDiEnumDeviceInterfaces(set, IntPtr.Zero, ref g, i, ref ifd)) break;
                    var info = new SP_DEVINFO_DATA(); info.cbSize = Marshal.SizeOf(info);
                    int req;
                    SetupDiGetDeviceInterfaceDetail(set, ref ifd, IntPtr.Zero, 0, out req, ref info);
                    IntPtr buf = Marshal.AllocHGlobal(req);
                    string path;
                    try
                    {
                        Marshal.WriteInt32(buf, IntPtr.Size == 8 ? 8 : 6);
                        if (!SetupDiGetDeviceInterfaceDetail(set, ref ifd, buf, req, out req, ref info)) continue;
                        path = Marshal.PtrToStringUni(new IntPtr(buf.ToInt64() + 4));
                    }
                    finally { Marshal.FreeHGlobal(buf); }
                    var sb = new StringBuilder(512);
                    SetupDiGetDeviceInstanceId(set, ref info, sb, sb.Capacity, out req);
                    result.Add(new KeyValuePair<string, string>(path, sb.ToString()));
                }
            }
            finally { SetupDiDestroyDeviceInfoList(set); }
            return result;
        }

        static void ReadHub(string path, string instanceId, List<UsbPort> result)
        {
            using (var h = CreateFile(path, 0x40000000, 0x2, IntPtr.Zero, 3, 0, IntPtr.Zero))
            {
                if (h.IsInvalid) return;
                var node = new byte[256]; int ret;
                if (!DeviceIoControl(h, IOCTL_NODE_INFORMATION, node, node.Length, node, node.Length, out ret, IntPtr.Zero)) return;
                // USB_NODE_INFORMATION : NodeType (4) puis USB_HUB_DESCRIPTOR (bLength, bDescriptorType, bNumberOfPorts…)
                int ports = node[6];
                bool isRoot = instanceId.IndexOf("ROOT_HUB", StringComparison.OrdinalIgnoreCase) >= 0;
                for (int p = 1; p <= ports; p++)
                {
                    var port = new UsbPort { HubInstanceId = instanceId, HubIsRoot = isRoot, Port = p };

                    var cp = new byte[512];
                    BitConverter.GetBytes(p).CopyTo(cp, 0);
                    if (DeviceIoControl(h, IOCTL_CONNECTOR_PROPERTIES, cp, cp.Length, cp, cp.Length, out ret, IntPtr.Zero))
                    {
                        uint props = BitConverter.ToUInt32(cp, 8);
                        port.UserConnectable = (props & 1) != 0;
                        port.TypeC = (props & 8) != 0;
                        port.CompanionPort = BitConverter.ToUInt16(cp, 14);
                    }

                    var v2 = new byte[16];
                    BitConverter.GetBytes(p).CopyTo(v2, 0);
                    BitConverter.GetBytes(16).CopyTo(v2, 4);
                    BitConverter.GetBytes(7).CopyTo(v2, 8); // USB 1.1 / 2.0 / 3.0 demandés
                    if (DeviceIoControl(h, IOCTL_CONNECTION_EX_V2, v2, v2.Length, v2, v2.Length, out ret, IntPtr.Zero))
                    {
                        uint protocols = BitConverter.ToUInt32(v2, 8), flags = BitConverter.ToUInt32(v2, 12);
                        port.PortSupportsUsb3 = (protocols & 4) != 0;
                        port.SuperSpeedPlus = (flags & 4) != 0;
                        // USB_NODE_CONNECTION_INFORMATION_EX_V2_FLAGS : capable de SuperSpeed (2) ou SuperSpeedPlus (8)
                        // mais branché moins vite
                        port.SuperSpeedCapable = (flags & 2) != 0;
                        port.SuperSpeedPlusCapable = (flags & 8) != 0;
                    }

                    var ci = new byte[512];
                    BitConverter.GetBytes(p).CopyTo(ci, 0);
                    if (DeviceIoControl(h, IOCTL_CONNECTION_EX, ci, ci.Length, ci, ci.Length, out ret, IntPtr.Zero))
                    {
                        port.Connected = BitConverter.ToUInt32(ci, 31) == 1;
                        if (port.Connected)
                        {
                            port.BcdUsb = BitConverter.ToUInt16(ci, 6);
                            port.Vid = BitConverter.ToUInt16(ci, 12);
                            port.Pid = BitConverter.ToUInt16(ci, 14);
                            port.Speed = ci[23];
                            port.IsHub = ci[24] != 0;
                            ReadPower(h, port);
                            if (port.SuperSpeedPlus)
                            {
                                // USB_NODE_CONNECTION_SUPERSPEEDPLUS_INFORMATION : prise, longueur, attribut et voies en réception, puis en envoi
                                var sp = new byte[24];
                                BitConverter.GetBytes(p).CopyTo(sp, 0);
                                BitConverter.GetBytes(24).CopyTo(sp, 4);
                                if (DeviceIoControl(h, IOCTL_SUPERSPEEDPLUS, sp, sp.Length, sp, sp.Length, out ret, IntPtr.Zero))
                                    port.SspMbps = SuperSpeedPlusMbps(BitConverter.ToUInt32(sp, 8), BitConverter.ToUInt32(sp, 12));
                            }
                        }
                    }
                    result.Add(port);
                }
            }
        }

        /// <summary>
        /// Attribut de voie de la norme USB 3.2 (exposant : bits 4-5, mantisse : bits 16-31) et nombre de voies compté à
        /// partir de zéro → Mbit/s. 10 Gbit/s sur deux voies = 20 Gbit/s. 0 si la réponse est incohérente.
        /// </summary>
        public static double SuperSpeedPlusMbps(uint attr, uint lanes)
        {
            double[] unit = { 1e-6, 1e-3, 1, 1e3 };
            double mbps = (attr >> 16) * unit[(attr >> 4) & 3] * (lanes + 1.0);
            return mbps >= 10000 && mbps <= 80000 ? mbps : 0;
        }

        static void ReadPower(SafeFileHandle h, UsbPort port)
        {
            // USB_DESCRIPTOR_REQUEST : ConnectionIndex (4) + SetupPacket (8) + données
            var rq = new byte[12 + 9];
            BitConverter.GetBytes(port.Port).CopyTo(rq, 0);
            rq[4] = 0x80; rq[5] = 6;                              // GET_DESCRIPTOR
            BitConverter.GetBytes((ushort)(2 << 8)).CopyTo(rq, 6);  // descripteur de configuration n°0
            BitConverter.GetBytes((ushort)9).CopyTo(rq, 10);
            int ret;
            if (!DeviceIoControl(h, IOCTL_DESCRIPTOR, rq, rq.Length, rq, rq.Length, out ret, IntPtr.Zero) || ret < 12 + 9) return;
            byte attributes = rq[12 + 7], maxPower = rq[12 + 8];
            port.SelfPowered = (attributes & 0x40) != 0;
            port.MaxPowerMa = maxPower * (port.Speed >= 3 ? 8 : 2);
        }
    }

    public class BatteryWear
    {
        public uint Full, Design;   // capacité pleine d'aujourd'hui et capacité d'origine
        public uint Cycles;         // cycles de charge, 0 si la batterie ne les compte pas
        public bool Backup;         // onduleur
    }

    public static class Batteries
    {
        static readonly Guid BatteryInterface = new Guid("72631e54-78a4-11d0-bcf7-00aa00b7b32a");
        const uint IOCTL_QUERY_TAG = 0x294040, IOCTL_QUERY_INFORMATION = 0x294044;

        /// <summary>Usure de chaque batterie, telle que Windows la donne : valeurs brutes, triées par app/alerts.js</summary>
        public static List<BatteryWear> Read()
        {
            var result = new List<BatteryWear>();
            foreach (var b in UsbTopology.Interfaces(BatteryInterface))
            {
                using (var h = UsbTopology.CreateFile(b.Key, 0xC0000000, 0x3, IntPtr.Zero, 3, 0, IntPtr.Zero))
                {
                    if (h.IsInvalid) continue;
                    int ret; var tag = new byte[4];
                    if (!UsbTopology.DeviceIoControl(h, IOCTL_QUERY_TAG, new byte[4], 4, tag, 4, out ret, IntPtr.Zero) || BitConverter.ToUInt32(tag, 0) == 0) continue;
                    // BATTERY_QUERY_INFORMATION { BatteryTag, InformationLevel = BatteryInformation (0), AtRate }
                    var query = new byte[12]; tag.CopyTo(query, 0);
                    var info = new byte[64];
                    if (!UsbTopology.DeviceIoControl(h, IOCTL_QUERY_INFORMATION, query, query.Length, info, info.Length, out ret, IntPtr.Zero)) continue;
                    // BATTERY_INFORMATION : capacité d'origine à l'octet 12, capacité pleine à 16, cycles à 32
                    result.Add(new BatteryWear {
                        Design = BitConverter.ToUInt32(info, 12), Full = BitConverter.ToUInt32(info, 16), Cycles = BitConverter.ToUInt32(info, 32),
                        Backup = (BitConverter.ToUInt32(info, 0) & 0x20000000) != 0 });
                }
            }
            return result;
        }
    }
}
