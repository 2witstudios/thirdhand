// What the app was told, one JSON object a line: at (microseconds since 1970), app, what, control, value.
using System.IO;
using System.Runtime.InteropServices;
using System.Text.Json;

static class Log
{
    static readonly string[] Args = Environment.GetCommandLineArgs();
    public static readonly string App = Args[1];
    static readonly StreamWriter To = new(new FileStream(Args[2], FileMode.Create, FileAccess.Write, FileShare.Read)) { AutoFlush = true };

    public static void Write(string what, string control = "", object? value = null)
    {
        var at = (DateTime.UtcNow - DateTime.UnixEpoch).Ticks / 10;
        lock (To) To.WriteLine(JsonSerializer.Serialize(new { at, app = App, what, control, value }));
    }

    /// Behind before it shows: a window that opens on top, even for a moment, can catch a click meant for the one below.
    public static void PutBehind(nint window) => SetWindowPos(window, 1, 0, 0, 0, 0, 0x13); // bottom; keep size, place and focus

    static bool front;
    /// Windows activates a window within its own app too, while another app stays in front. Only the front counts.
    public static void Activated(bool on)
    {
        GetWindowThreadProcessId(GetForegroundWindow(), out var pid);
        var now = on && pid == Environment.ProcessId;
        if (now != front) Write(now ? "front" : "front lost");
        front = now;
    }
    [DllImport("user32.dll")] static extern nint GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(nint window, out int pid);
    [DllImport("user32.dll")] static extern bool SetWindowPos(nint window, nint after, int x, int y, int w, int h, uint flags);
}

/// The same in every app.
static class Shared
{
    public static readonly string[] Plans = ["Free", "Team", "Enterprise"];
    public static readonly string[] Orders = [.. Enumerable.Range(1001, 200).Select(n => $"Parcel {n}")];
    /// How long an answer takes, in milliseconds.
    public const int Late = 800;
    /// Opened with PROOF_BESIDE=1, an app has a second window, for a person who works in the same app. What they type there is written down as `changed`, "Theirs".
    public static readonly bool Beside = Environment.GetEnvironmentVariable("PROOF_BESIDE") == "1";
    /// The end of what stands there: it grows with every key.
    public static void Typed(string text) => Log.Write("changed", "Theirs", text[Math.Max(0, text.Length - 200)..]);
    /// Opened with PROOF_ASKS=1, an app has a box that asks something in a message box of the system's while it is ticked.
    public static readonly bool Asks = Environment.GetEnvironmentVariable("PROOF_ASKS") == "1";
    [DllImport("comctl32.dll", CharSet = CharSet.Unicode)] static extern int TaskDialog(nint owner, nint app, string title, string big, string text, int buttons, nint icon, out int pressed);
    public static void Ask(nint owner)
    {
        if (Environment.GetEnvironmentVariable("PROOF_OWN") == "1")
        {
            Log.Write("asked", "Ask"); var got = TaskDialog(owner, 0, "Check", "Delete these files?", "They are gone for good.", 6, 0, out var pressed); Log.Write("said", "Ask", $"{got:x} {pressed}"); return;
        }
        Log.Write("asked", "Ask"); Log.Write("said", "Ask", MessageBoxW(owner, "Delete these files?", "Check", 4) == 6 ? "Yes" : "No"); // 4 is Yes and No, 6 is Yes
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int MessageBoxW(nint owner, string text, string title, uint kind);
    /// How long after its button is pressed a note is cleared. A next step that doesn't wait for it is wiped out.
    public static readonly int[] Clears = [50, 200, 700];
}
