// In PurePoint's place for vouch.py: serves a pipe as its daemon does, joins thirdhand, and passes lines between that and whoever
// started it. The version it says is chosen as it is built.
//   Standin.exe join THIRDHAND [SERVES [once|late]]  serves the pipe SERVES meanwhile; with "once" for a single caller, itself; with
//                                                  "late" it joins only once it was given an empty line
//   Standin.exe starts EXE SERVES                  serves too, and starts `EXE mcp` instead, as PurePoint did before it joined
//   Standin.exe hand THIRDHAND EXE                 joins, leaves the connection to EXE, and ends
//   Standin.exe take NAME                         has a pipe of this name that nobody may open, as another account would
//   Standin.exe goes-on HANDLE                     goes on with the connection that was left to it
using System; using System.Diagnostics; using System.IO; using System.IO.Pipes; using System.Reflection; using System.Runtime.InteropServices; using System.Security.Principal; using System.Threading;
using Microsoft.Win32.SafeHandles;
#if OLD
[assembly: AssemblyFileVersion("0.22.9.0")]
#else
[assembly: AssemblyFileVersion("0.23.0.0")]
#endif
static class Standin {
    static void Say(string what) { Console.Error.WriteLine(what); Console.Error.Flush(); }
    static NamedPipeServerStream One(string name, int most) { return new NamedPipeServerStream(name, PipeDirection.InOut, most, PipeTransmissionMode.Byte, PipeOptions.Asynchronous); }
    static void Serve(string name, bool once) {
        if (once) {
            var only = One(name, 1); var self = new NamedPipeClientStream(".", name, PipeDirection.InOut); var came = only.BeginWaitForConnection(null, null);
            self.Connect(5000); only.EndWaitForConnection(came); GC.KeepAlive(only); held = new object[] { only, self }; return;
        }
        var next = One(name, -1);
        new Thread(() => { while (true) { next.WaitForConnection(); var was = next; next = One(name, -1); was.Dispose(); } }) { IsBackground = true }.Start();
    }
    static object[] held;
    [StructLayout(LayoutKind.Sequential)] struct Safe { public int Size; public IntPtr Rule; public int Inherits; }
    [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateFileW(string name, uint access, uint share, ref Safe safe, uint how, uint flags, IntPtr none);
    /// One that another process can go on with: .NET binds its own to this process alone.
    static IntPtr JoinToLeave(string name) {
        var safe = new Safe { Inherits = 1 }; safe.Size = Marshal.SizeOf(safe);
        var pipe = CreateFileW("\\\\.\\pipe\\" + name, 0xC0000000, 0, ref safe, 3, 0x40110000, IntPtr.Zero);
        if (pipe == new IntPtr(-1)) throw new System.ComponentModel.Win32Exception(); return pipe;
    }
    static NamedPipeClientStream Join(string name) {
        var pipe = new NamedPipeClientStream(".", name, PipeDirection.InOut, PipeOptions.Asynchronous, TokenImpersonationLevel.Identification);
        pipe.Connect(20000); return pipe;
    }
    static void Copy(Stream from, Stream to) {
        var bytes = new byte[65536]; int n;
        try { while ((n = from.Read(bytes, 0, bytes.Length)) > 0) { to.Write(bytes, 0, n); to.Flush(); } } catch (IOException) { }
    }
    static void Pass(Stream pipe) {
        new Thread(() => { Copy(pipe, Console.OpenStandardOutput()); Environment.Exit(0); }) { IsBackground = true }.Start();
        Copy(Console.OpenStandardInput(), pipe);
    }
    static void Main(string[] args) {
        if (args[0] == "goes-on") { Say("goes on"); Pass(new NamedPipeClientStream(PipeDirection.InOut, true, true, new SafePipeHandle(new IntPtr(long.Parse(args[1])), true))); return; }
        if (args[0] == "take") {
            var none = new PipeSecurity(); none.AddAccessRule(new PipeAccessRule(new SecurityIdentifier(WellKnownSidType.LocalSystemSid, null), PipeAccessRights.FullControl, System.Security.AccessControl.AccessControlType.Allow));
            var pipe_ = new NamedPipeServerStream(args[1], PipeDirection.InOut, -1, PipeTransmissionMode.Byte, PipeOptions.Asynchronous, 64, 64, none);
            Say("taken"); Thread.Sleep(Timeout.Infinite); GC.KeepAlive(pipe_);
        }
        if (args.Length > 2 && args[0] == "join") Serve(args[2], args.Length > 3 && args[3] == "once");
        if (args[0] == "starts") { Serve(args[2], false); Process.Start(new ProcessStartInfo(args[1], "mcp") { UseShellExecute = false }).WaitForExit(); return; }
        if (args.Length > 3 && args[3] == "late") while (Console.OpenStandardInput().ReadByte() != 10) { }
        if (args[0] == "join") { var pipe = Join(args[1]); Say("joined"); Pass(pipe); return; }
        Process.Start(new ProcessStartInfo(args[2], "goes-on " + JoinToLeave(args[1])) { UseShellExecute = false });
    }
}
