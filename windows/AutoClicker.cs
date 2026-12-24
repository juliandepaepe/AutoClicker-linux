// AutoClicker for Windows - C# / WinForms / .NET Framework 4.x (part of Windows 10 and 11).
// Keep it C# 5: build.bat uses the compiler that comes with Windows, which knows nothing newer.
using System;
using System.Drawing;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

[assembly: System.Reflection.AssemblyTitle("AutoClicker")]
[assembly: System.Reflection.AssemblyVersion("1.1.0.0")]
[assembly: System.Reflection.AssemblyFileVersion("1.1.0.0")]
[assembly: System.Reflection.AssemblyProduct("AutoClicker")]

class AutoClicker : Form
{
    [DllImport("user32.dll", SetLastError = true)] static extern bool RegisterHotKey(IntPtr h, int id, uint mod, uint vk);
    [DllImport("user32.dll")] static extern bool UnregisterHotKey(IntPtr h, int id);
    [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint n, INPUT[] i, int size);

    // Must match Windows exactly: 40 bytes on 64-bit, 28 on 32-bit.
    // (The old extra pad1/pad2 fields made it 48 bytes, so Windows rejected every click with error 87.)
    [StructLayout(LayoutKind.Sequential)]
    struct INPUT { public uint type; public MOUSEINPUT mi; }
    [StructLayout(LayoutKind.Sequential)]
    struct MOUSEINPUT { public int dx, dy; public uint data, flags, time; public IntPtr extra; }

    const int HOTKEY_ID = 1;
    const int WM_HOTKEY = 0x0312;

    readonly string iniPath = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "settings.ini");
    NumericUpDown numInterval, numDelay, numDuration, numHold;
    ComboBox cboButton, cboHotkey;
    Button btnToggle;
    Label lblStatus, lblActive;
    System.Windows.Forms.Timer activeTimer = new System.Windows.Forms.Timer { Interval = 100 };
    System.Diagnostics.Stopwatch activeWatch;
    Thread worker;
    bool workerActive;   // GUI thread only: true until the worker has completely finished
    volatile bool running;
    ManualResetEvent stopEvent = new ManualResetEvent(false);

    [STAThread]
    static void Main()
    {
        Log.Init(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "AutoClicker.log"));
        Log.Info("==== AutoClicker started ====");
        Log.Info(string.Format("OS {0}, 64-bit process: {1}, administrator: {2}, INPUT size: {3} bytes (expected {4})",
            Diag.WindowsVersion(), Environment.Is64BitProcess, Diag.IsAdmin(),
            Marshal.SizeOf(typeof(INPUT)), Environment.Is64BitProcess ? 40 : 28));
        AppDomain.CurrentDomain.UnhandledException += (s, e) => Log.Error("Unhandled exception: " + e.ExceptionObject);
        Application.ThreadException += (s, e) => Log.Error("UI exception: " + e.Exception);
        Application.EnableVisualStyles();
        Application.Run(new AutoClicker());
        Log.Info("==== AutoClicker closed ====");
    }

    AutoClicker()
    {
        Text = "AutoClicker";
        FormBorderStyle = FormBorderStyle.FixedSingle;
        MaximizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        ClientSize = new Size(300, 314);
        Font = new Font("Segoe UI", 9f);
        TopMost = true;
        try { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); }
        catch (Exception) { } // only cosmetic

        int y = 15;
        numInterval = AddNum("Click interval (sec):", ref y, 0.01m, 3600m, 2, 1m);
        numDelay    = AddNum("Start delay (sec):", ref y, 0m, 3600m, 1, 3m);
        numDuration = AddNum("Active for (sec, 0 = no limit):", ref y, 0m, 86400m, 0, 0m);
        // Games read the mouse once per frame: a click shorter than a frame is missed.
        numHold     = AddNum("Hold button (ms):", ref y, 0m, 1000m, 0, 30m);
        numHold.Increment = 5m;
        cboButton   = AddCombo("Mouse button:", ref y, new object[] { "Left", "Right", "Middle" });
        object[] keys = new object[12];
        for (int i = 0; i < 12; i++) keys[i] = "F" + (i + 1);
        cboHotkey   = AddCombo("Start/Stop hotkey:", ref y, keys);
        cboHotkey.SelectedIndex = 5; // default F6

        btnToggle = new Button { Text = "Start", Location = new Point(15, y + 5), Size = new Size(270, 32) };
        btnToggle.Click += delegate { Toggle(); };
        Controls.Add(btnToggle);
        lblStatus = new Label { Text = "Stopped", Location = new Point(15, y + 45), Size = new Size(270, 20), TextAlign = ContentAlignment.MiddleCenter };
        Controls.Add(lblStatus);
        lblActive = new Label { Location = new Point(15, y + 67), Size = new Size(270, 20), TextAlign = ContentAlignment.MiddleCenter };
        Controls.Add(lblActive);
        ShowActiveTime(0);
        activeTimer.Tick += delegate { ShowActiveTime(activeWatch.ElapsedMilliseconds); };

        LoadSettings();
        cboHotkey.SelectedIndexChanged += delegate { RegisterKey(); SaveSettings(); };
        EventHandler save = delegate { SaveSettings(); };
        numInterval.ValueChanged += save; numDelay.ValueChanged += save;
        numDuration.ValueChanged += save; cboButton.SelectedIndexChanged += save;
        numHold.ValueChanged += save;
    }

    NumericUpDown AddNum(string label, ref int y, decimal min, decimal max, int dec, decimal def)
    {
        Controls.Add(new Label { Text = label, Location = new Point(15, y + 3), AutoSize = true });
        var n = new NumericUpDown { Location = new Point(195, y), Width = 90, Minimum = min, Maximum = max, DecimalPlaces = dec, Value = def, Increment = dec > 0 ? 0.1m : 1m };
        Controls.Add(n); y += 32; return n;
    }

    ComboBox AddCombo(string label, ref int y, object[] items)
    {
        Controls.Add(new Label { Text = label, Location = new Point(15, y + 3), AutoSize = true });
        var c = new ComboBox { Location = new Point(195, y), Width = 90, DropDownStyle = ComboBoxStyle.DropDownList };
        c.Items.AddRange(items); c.SelectedIndex = 0;
        Controls.Add(c); y += 32; return c;
    }

    protected override void OnHandleCreated(EventArgs e) { base.OnHandleCreated(e); RegisterKey(); }

    void RegisterKey()
    {
        if (!IsHandleCreated) return;
        UnregisterHotKey(Handle, HOTKEY_ID);
        uint vk = (uint)(Keys.F1 + cboHotkey.SelectedIndex);
        if (!RegisterHotKey(Handle, HOTKEY_ID, 0x4000 /*MOD_NOREPEAT*/, vk))
        {
            lblStatus.Text = "Hotkey " + cboHotkey.Text + " is in use by another app";
            Log.Warn("Hotkey " + cboHotkey.Text + " could not be registered (Win32 error " + Marshal.GetLastWin32Error() + ")");
        }
        else Log.Info("Hotkey " + cboHotkey.Text + " registered");
    }

    protected override void WndProc(ref Message m)
    {
        if (m.Msg == WM_HOTKEY && m.WParam.ToInt32() == HOTKEY_ID) Toggle();
        base.WndProc(ref m);
    }

    // Based on the worker, not on "running": starting again while the old run is still ending would give two runs.
    void Toggle() { if (workerActive) StopClicking(); else StartClicking(); }

    void ShowActiveTime(long ms)
    {
        long sec = ms / 1000;
        lblActive.Text = string.Format("Active: {0} min {1} sec ({2} seconds)", sec / 60, sec % 60, sec);
    }

    void StartClicking()
    {
        running = true;
        workerActive = true;
        stopEvent.Reset();
        ShowActiveTime(0);
        SetInputsEnabled(false);
        btnToggle.Text = "Stop (" + cboHotkey.Text + ")";
        int intervalMs = (int)(numInterval.Value * 1000m);
        int delayMs = (int)(numDelay.Value * 1000m);
        long durationMs = (long)(numDuration.Value * 1000m);
        int btn = cboButton.SelectedIndex;
        int holdMs = (int)numHold.Value;
        worker = new Thread(delegate () { Run(intervalMs, delayMs, durationMs, btn, holdMs); }) { IsBackground = true };
        worker.Start();
    }

    void StopClicking()
    {
        running = false;
        stopEvent.Set();
    }

    void Run(int intervalMs, int delayMs, long durationMs, int btn, int holdMs)
    {
        // Countdown before starting
        for (int left = delayMs; left > 0 && running; left -= 100)
        {
            SetStatus("Starting in " + Math.Ceiling(left / 1000.0) + "s...");
            if (stopEvent.WaitOne(Math.Min(100, left))) break;
        }

        uint down = btn == 0 ? 0x0002u : btn == 1 ? 0x0008u : 0x0020u;
        uint up   = btn == 0 ? 0x0004u : btn == 1 ? 0x0010u : 0x0040u;
        INPUT[] downIn = new INPUT[1]; downIn[0].mi.flags = down;
        INPUT[] upIn   = new INPUT[1]; upIn[0].mi.flags = up;
        int size = Marshal.SizeOf(typeof(INPUT));
        int waitMs = Math.Max(1, intervalMs - holdMs);
        Log.Info(string.Format("Run started: button={0}, interval={1} ms, hold={2} ms, delay={3} ms, duration={4}",
            btn == 0 ? "Left" : btn == 1 ? "Right" : "Middle", intervalMs, holdMs, delayMs, durationMs > 0 ? durationMs + " ms" : "unlimited"));
        if (holdMs >= intervalMs) Log.Warn("Hold time is not shorter than the interval; effective rate is lower than set.");

        var sw = System.Diagnostics.Stopwatch.StartNew();
        long clicks = 0;
        string error = null;
        if (running)
        {
            SetStatus("Clicking...");
            Post(delegate { activeWatch = sw; activeTimer.Start(); }); // the start delay is not counted
        }
        while (running)
        {
            if (durationMs > 0 && sw.ElapsedMilliseconds >= durationMs) break;
            if (SendInput(1, downIn, size) != 1)
            {
                int err = Marshal.GetLastWin32Error();
                error = "Windows blocked the click (error " + err + "). Try running as administrator.";
                Log.Error("SendInput(button down) failed, Win32 error " + err + ", foreground: " + Diag.Foreground());
                break;
            }
            if (holdMs > 0) Thread.Sleep(holdMs);   // keep it down long enough for the game to see it
            if (SendInput(1, upIn, size) != 1)       // always release, even if Stop was pressed
                Log.Warn("SendInput(button up) failed, Win32 error " + Marshal.GetLastWin32Error());
            clicks++;
            if (clicks == 1) Log.Info("First click sent OK, foreground: " + Diag.Foreground());
            if (clicks % 10 == 0) SetStatus("Clicking... " + clicks + " clicks");
            if (clicks % 500 == 0) Log.Info(clicks + " clicks sent, foreground: " + Diag.Foreground());
            if (stopEvent.WaitOne(waitMs)) break;
        }

        sw.Stop();
        running = false;
        if (error != null) Log.Error(error);
        Log.Info(string.Format("Run ended: {0} clicks in {1:F1} s, stopped by {2}", clicks, sw.Elapsed.TotalSeconds,
            error != null ? "error" : (durationMs > 0 && sw.ElapsedMilliseconds >= durationMs) ? "duration limit" : "user"));
        Post(delegate
        {
            activeTimer.Stop();
            ShowActiveTime(clicks > 0 ? sw.ElapsedMilliseconds : 0);
            workerActive = false;
            btnToggle.Text = "Start";
            SetInputsEnabled(true);
            lblStatus.Text = error ?? ("Stopped (" + clicks + " clicks)");
        });
    }

    void SetStatus(string s) { Post(delegate { lblStatus.Text = s; }); }

    // Runs on the GUI thread, without waiting for it.
    void Post(MethodInvoker action)
    {
        try { BeginInvoke(action); }
        catch (InvalidOperationException) { } // form already closed
    }

    void SetInputsEnabled(bool on)
    {
        numInterval.Enabled = numDelay.Enabled = numDuration.Enabled = cboButton.Enabled = cboHotkey.Enabled = on;
    }

    void LoadSettings()
    {
        if (!File.Exists(iniPath)) return;
        try
        {
            foreach (string line in File.ReadAllLines(iniPath))
            {
                string[] kv = line.Split(new[] { '=' }, 2);
                if (kv.Length != 2) continue;
                string k = kv[0].Trim(), v = kv[1].Trim();
                decimal d; int i;
                var inv = System.Globalization.CultureInfo.InvariantCulture;
                if (k == "Interval" && decimal.TryParse(v, System.Globalization.NumberStyles.Number, inv, out d)) numInterval.Value = Clamp(numInterval, d);
                else if (k == "Delay" && decimal.TryParse(v, System.Globalization.NumberStyles.Number, inv, out d)) numDelay.Value = Clamp(numDelay, d);
                else if (k == "Duration" && decimal.TryParse(v, System.Globalization.NumberStyles.Number, inv, out d)) numDuration.Value = Clamp(numDuration, d);
                else if (k == "Button" && int.TryParse(v, out i) && i >= 0 && i < cboButton.Items.Count) cboButton.SelectedIndex = i;
                else if (k == "Hotkey" && int.TryParse(v, out i) && i >= 0 && i < cboHotkey.Items.Count) cboHotkey.SelectedIndex = i;
                else if (k == "Hold" && decimal.TryParse(v, System.Globalization.NumberStyles.Number, inv, out d)) numHold.Value = Clamp(numHold, d);
            }
        }
        catch (IOException) { }
    }

    static decimal Clamp(NumericUpDown n, decimal d) { return Math.Max(n.Minimum, Math.Min(n.Maximum, d)); }

    void SaveSettings()
    {
        var inv = System.Globalization.CultureInfo.InvariantCulture;
        try
        {
            File.WriteAllLines(iniPath, new[] {
                "Interval=" + numInterval.Value.ToString(inv),
                "Delay=" + numDelay.Value.ToString(inv),
                "Duration=" + numDuration.Value.ToString(inv),
                "Button=" + cboButton.SelectedIndex,
                "Hotkey=" + cboHotkey.SelectedIndex,
                "Hold=" + numHold.Value.ToString(inv) });
        }
        catch (Exception ex) { lblStatus.Text = "Could not save settings"; Log.Warn("Saving settings failed: " + ex.Message); }
    }

    protected override void OnFormClosing(FormClosingEventArgs e)
    {
        StopClicking();
        if (worker != null) worker.Join(2000); // let it release the mouse button (hold is at most 1 s)
        activeTimer.Stop();
        SaveSettings();
        UnregisterHotKey(Handle, HOTKEY_ID);
        base.OnFormClosing(e);
    }
}

// Size-capped log: AutoClicker.log rolls over to AutoClicker.log.1 at 512 KB (max ~1 MB on disk in total).
static class Log
{
    const long MaxBytes = 512 * 1024;
    static string path;
    static readonly object gate = new object();

    public static void Init(string p) { path = p; }
    public static void Info(string m)  { Write("INFO ", m); }
    public static void Warn(string m)  { Write("WARN ", m); }
    public static void Error(string m) { Write("ERROR", m); }

    static void Write(string level, string msg)
    {
        if (path == null) return;
        lock (gate)
        {
            try
            {
                var fi = new FileInfo(path);
                if (fi.Exists && fi.Length >= MaxBytes)
                {
                    string old = path + ".1";
                    if (File.Exists(old)) File.Delete(old);
                    File.Move(path, old);
                }
                File.AppendAllText(path, string.Format("{0:yyyy-MM-dd HH:mm:ss.fff} [{1}] [T{2}] {3}{4}",
                    DateTime.Now, level, Thread.CurrentThread.ManagedThreadId, msg, Environment.NewLine));
            }
            catch (Exception) { } // logging must never break the clicker
        }
    }
}

static class Diag
{
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);

    // Environment.OSVersion reports 6.2 without an app manifest; read the real build instead.
    public static string WindowsVersion()
    {
        try
        {
            using (var k = Microsoft.Win32.Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\Windows NT\CurrentVersion"))
            {
                string name = "" + k.GetValue("ProductName"), build = "" + k.GetValue("CurrentBuild");
                int b; // the registry still says "Windows 10" on Windows 11; build 22000+ is Windows 11
                if (int.TryParse(build, out b) && b >= 22000) name = name.Replace("Windows 10", "Windows 11");
                return string.Format("{0} {1} (build {2}.{3})", name, k.GetValue("DisplayVersion"), build, k.GetValue("UBR"));
            }
        }
        catch (Exception) { return Environment.OSVersion.VersionString; }
    }

    public static bool IsAdmin()
    {
        try { return new System.Security.Principal.WindowsPrincipal(System.Security.Principal.WindowsIdentity.GetCurrent())
                  .IsInRole(System.Security.Principal.WindowsBuiltInRole.Administrator); }
        catch (Exception) { return false; }
    }

    // "ProcessName (pid N) 'Window title'" of the window that receives the clicks.
    public static string Foreground()
    {
        try
        {
            IntPtr h = GetForegroundWindow();
            if (h == IntPtr.Zero) return "(none)";
            uint pid; GetWindowThreadProcessId(h, out pid);
            var sb = new System.Text.StringBuilder(256); GetWindowText(h, sb, sb.Capacity);
            string name = "?";
            try { name = System.Diagnostics.Process.GetProcessById((int)pid).ProcessName; } catch (Exception) { }
            return string.Format("{0} (pid {1}) '{2}'", name, pid, sb);
        }
        catch (Exception ex) { return "(unknown: " + ex.Message + ")"; }
    }
}
