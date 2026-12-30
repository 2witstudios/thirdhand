// What the app was told, one JSON object a line: at (microseconds since 1970), app, what, control, value.
using System.Collections.ObjectModel;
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
    /// From its own thread: whenever a test sets the event "ProofBusy", the app is busy for 0.6 s and looks at nothing.
    public static void BusyWhenAsked()
    {
        var own = SynchronizationContext.Current!; var asked = new EventWaitHandle(false, EventResetMode.AutoReset, "ProofBusy");
        new Thread(() => { while (asked.WaitOne()) own.Post(_ => { Log.Write("busy"); Thread.Sleep(600); Log.Write("busy no more"); }, null); }) { IsBackground = true }.Start();
    }
    /// Opened with PROOF_CLAIMS=1, an app has a field that says it has the cursor, whoever has it.
    public static readonly bool Claims = Environment.GetEnvironmentVariable("PROOF_CLAIMS") == "1";
    /// Opened with PROOF_ASKS=1, an app has a box that asks something in a message box of the system's while it is ticked.
    public static readonly bool Asks = Environment.GetEnvironmentVariable("PROOF_ASKS") == "1";
    public static void Ask(nint owner)
    {
        Log.Write("asked", "Ask"); Log.Write("said", "Ask", MessageBoxW(owner, "Delete these files?", "Check", 0x4004) == 6 ? "Yes" : "No"); // Yes, No and Help; 6 is Yes
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int MessageBoxW(nint owner, string text, string title, uint kind);
    /// Opened with PROOF_MOVES=1, an app has a field that says after how many milliseconds it is busy, and for how many. Then its cursor goes
    /// from the name to a password, where no key of an agent's may ever arrive.
    public static readonly bool Moves = Environment.GetEnvironmentVariable("PROOF_MOVES") == "1";
    public static async void Move(string when, Action name, Action secret)
    {
        if (when.Split(' ') is not [var after, var busy, ..]) return;
        name(); Log.Write("armed", "", when); await Task.Delay(int.Parse(after)); Thread.Sleep(int.Parse(busy)); secret(); Log.Write("moved", "", when);
    }
    /// Opened with PROOF_CHANGES=<file>, an app's list changes as soon as something is written there, as when new orders come in: `other <row>` puts another in the
    /// place of that one, `twin <row>` one of the same name before it, `gone <row>` takes the first of that name out, `scrolls <row>` puts a twin there once the list has scrolled, and `called <row>` gives the same one another name, as when what is shown of it changes. Which one is chosen is written down by its mark.
    static readonly string? Changes = Environment.GetEnvironmentVariable("PROOF_CHANGES");
    sealed class Parcel(string name, string mark) { public readonly string Mark = mark; public override string ToString() => name; }
    static readonly ObservableCollection<Parcel> Parcels = [.. Orders.Select(o => new Parcel(o, o))];
    public static System.Collections.IEnumerable Rows => Changes is null ? Orders : Parcels;
    static string? later; public static Action<object, string>? Call { get; set; }
    /// The list makes a row, or has scrolled.
    public static void Scrolled() { if (later is { } row) { later = null; SynchronizationContext.Current!.Post(_ => Alter("twin", row), null); } }
    public static object? Mark(object? row) => row is Parcel p ? p.Mark : row;
    public static async void Change()
    {
        while (Changes is not null)
        {
            await Task.Delay(10); if (!File.Exists(Changes)) continue;
            string text; try { text = File.ReadAllText(Changes); File.Delete(Changes); } catch (IOException) { continue; }
            var (how, row) = (text.Split(' ')[0], $"Parcel {text.Split(' ')[1]}");
            if (how == "scrolls") { later = row; Log.Write("list waits", "Parcels", row); } else Alter(how, row);
        }
    }
    static void Alter(string how, string row)
    {
        var at = Parcels.IndexOf(Parcels.First(p => $"{p}" == row));
        if (how == "other") Parcels[at] = new("Parcel 2000", "other"); else if (how == "twin") Parcels.Insert(at, new(row, "twin")); else if (how == "called") Call!(Parcels[at], "Parcel 2000"); else Parcels.RemoveAt(at);
        Log.Write("list", "Parcels", $"{how} {row}");
    }
    /// How long after its button is pressed a note is cleared. A next step that doesn't wait for it is wiped out.
    public static readonly int[] Clears = [50, 200, 700];
}
