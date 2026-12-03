# Exercise the editor's two IFileOpenDialog instances on a Windows desktop runner.
# Enumerate the launched process's HWNDs, including its chooser worker thread.
param([Parameter(Mandatory = $true)][string]$Editor)
$ErrorActionPreference = 'Stop'


function Write-ToneWave([string]$Path) {
    $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew)
    $writer = [IO.BinaryWriter]::new($stream)
    try {
        $frames = 32000
        $ascii = [Text.Encoding]::ASCII
        $writer.Write($ascii.GetBytes('RIFF'))
        $writer.Write([int](36 + 2 * $frames))
        $writer.Write($ascii.GetBytes('WAVEfmt '))
        $writer.Write([int]16)
        $writer.Write([int16]1) # PCM
        $writer.Write([int16]1) # mono
        $writer.Write([int]32000)
        $writer.Write([int]64000)
        $writer.Write([int16]2)
        $writer.Write([int16]16)
        $writer.Write($ascii.GetBytes('data'))
        $writer.Write([int](2 * $frames))
        for ($i = 0; $i -lt $frames; $i++) {
            $writer.Write([int16][Math]::Round(12000 * [Math]::Sin($i * 0.05)))
        }
    } finally { $writer.Dispose() }
}

# System messages below WM_USER are marshalled across processes by user32.
# Never send a pointer-bearing CDM_* message to a remote process.
Add-Type -ReferencedAssemblies 'System.dll', 'System.Core.dll' -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;

public static class EditorPicker {
    delegate bool Callback(IntPtr window, IntPtr param);
    [DllImport("user32")] static extern bool EnumWindows(Callback callback, IntPtr param);
    [DllImport("user32")] static extern bool EnumThreadWindows(uint tid, Callback callback, IntPtr param);
    [DllImport("user32")] static extern bool EnumChildWindows(IntPtr parent, Callback callback, IntPtr param);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr window, uint which);
    [DllImport("user32")] static extern IntPtr GetParent(IntPtr window);
    [DllImport("user32")] static extern int GetDlgCtrlID(IntPtr window);
    [DllImport("user32")] static extern bool IsWindowEnabled(IntPtr window);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int length);
    [DllImport("user32", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int length);
    [DllImport("user32", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern IntPtr SendMessageTimeout(IntPtr w, uint msg, UIntPtr wp, IntPtr lp, uint flags, uint ms, out UIntPtr result);
    [DllImport("user32", SetLastError=true)] static extern bool PostMessage(IntPtr w, uint msg, IntPtr wp, IntPtr lp);

    static uint Pid(IntPtr w) { uint id; GetWindowThreadProcessId(w, out id); return id; }
    static string Class(IntPtr w) { var s = new StringBuilder(160); GetClassName(w,s,s.Capacity); return s.ToString(); }
    static string Title(IntPtr w) { var s = new StringBuilder(256); GetWindowText(w,s,s.Capacity); return s.ToString(); }
    static string Describe(IntPtr w) {
        return String.Format("0x{0:x}:{1} id={2} visible={3} enabled={4} title='{5}'",
            w.ToInt64(), Class(w), GetDlgCtrlID(w), IsWindowVisible(w), IsWindowEnabled(w), Title(w));
    }
    static List<IntPtr> Children(IntPtr w) {
        var list = new List<IntPtr>();
        EnumChildWindows(w, delegate(IntPtr child, IntPtr _) {list.Add(child); return true;}, IntPtr.Zero);
        return list;
    }
    static bool IsEditorWindow(IntPtr w, int pid) {
        return Pid(w)==pid || Pid(GetAncestor(w,3))==pid; // GA_ROOTOWNER
    }
    static bool IsFileNameEdit(IntPtr w, IntPtr dialog) {
        if (Class(w)!="Edit" || !IsWindowVisible(w)) return false;
        if (GetDlgCtrlID(w)==1152) return true; // edt1 on classic common dialogs
        for (IntPtr parent=GetParent(w); parent!=IntPtr.Zero && parent!=dialog; parent=GetParent(parent)) {
            if (GetDlgCtrlID(parent)==1148) return true; // cmb13 on shell dialogs
        }
        // Current shell builds use an Edit #1001 nested in the filename ComboBox.
        return GetDlgCtrlID(w)==1001 && Class(GetParent(w))=="ComboBox";
    }
    public static bool Select(Process process, string title, string path, out string diagnostic) {
        int pid=process.Id;
        var windows=new HashSet<IntPtr>();
        Callback add=delegate(IntPtr w,IntPtr _) {
            if(IsEditorWindow(w,pid)) windows.Add(w);
            return true;
        };
        EnumWindows(add,IntPtr.Zero);
        process.Refresh();
        foreach(ProcessThread thread in process.Threads) EnumThreadWindows((uint)thread.Id,add,IntPtr.Zero);
        diagnostic=String.Join(" | ",windows.Select(Describe));
        foreach(var w in windows) {
            if (Class(w)!="#32770" || Title(w)!=title) continue;
            var children=Children(w);
            diagnostic+="; picker controls: "+String.Join(" | ",children.Select(Describe));
            var edits=children.Where(c=>IsFileNameEdit(c,w)).ToArray();
            var ok=children.FirstOrDefault(c=>GetDlgCtrlID(c)==1 && Class(c)=="Button");
            if (edits.Length!=1 || ok==IntPtr.Zero) continue;
            var edit=edits[0];
            IntPtr buffer=Marshal.StringToHGlobalUni(path);
            try {
                UIntPtr result;
                if(SendMessageTimeout(edit,0x000C,UIntPtr.Zero,buffer,2,2000,out result)==IntPtr.Zero ||
                    result==UIntPtr.Zero) throw new Exception("WM_SETTEXT failed for "+Describe(edit));
                Marshal.WriteInt16(buffer,0); // Confirm WM_GETTEXT readback from the correct HWND.
                if(SendMessageTimeout(edit,0x000D,(UIntPtr)(uint)(path.Length+1),buffer,2,2000,out result)==IntPtr.Zero ||
                    Marshal.PtrToStringUni(buffer)!=path) throw new Exception("File-name control rejected "+path);
            } finally {Marshal.FreeHGlobal(buffer);}
            if (!IsWindowEnabled(ok)) {diagnostic+="; Open is disabled";continue;}
            if (!IsEditorWindow(w,pid) || !PostMessage(w,0x0111,(IntPtr)1,ok))
                throw new Exception("WM_COMMAND IDOK failed for "+Describe(w));
            return true;
        }
        return false;
    }
}
'@

function Select-SlotFile($Process, [string]$Slot, [string]$Path) {
    $title = "Load Sample $Slot"
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    $previous = $null
    while ($deadline.Elapsed.TotalSeconds -lt 65) {
        if ($Process.HasExited) { throw "Editor exited with code $($Process.ExitCode) before selecting $Slot. Last HWND state: $previous" }
        $diagnostic = ''
        if ([EditorPicker]::Select($Process, $title, $Path, [ref]$diagnostic)) {
            Write-Host "Submitted $Path in the editor's $title dialog"
            return
        }
        if ($diagnostic -ne $previous) {
            Write-Host "Waiting for '$title' in PID $($Process.Id). HWNDs: $diagnostic"
            $previous = $diagnostic
        }
        Start-Sleep -Milliseconds 150
    }
    throw "Timed out waiting for '$title' in editor PID $($Process.Id). Last HWND state: $previous"
}

$editorPath = (Resolve-Path -LiteralPath $Editor).Path
$mp3 = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../tests/fixtures/granular-tones-vbr.mp3')).Path
$temp = [IO.Directory]::CreateDirectory((Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())))
$process = $null
try {
    $wav = Join-Path $temp.FullName 'Picker B.wav'
    Write-ToneWave $wav
    $start = [Diagnostics.ProcessStartInfo]::new($editorPath, '--file-dialogs')
    $start.UseShellExecute = $false
    $process = [Diagnostics.Process]::Start($start)
    $null = $process.Handle # Retain the process handle so ExitCode survives process exit.
    Select-SlotFile $process 'A' $mp3
    Select-SlotFile $process 'B' $wav
    if (-not $process.WaitForExit(70000)) { throw 'Editor timed out during reopen and audio verification' }
    if ($process.ExitCode -ne 0) { throw "Editor smoke test exited with code $($process.ExitCode)" }
} finally {
    if ($null -ne $process) {
        if (-not $process.HasExited) { $process.Kill(); $process.WaitForExit() }
        $process.Dispose()
    }
    Remove-Item -LiteralPath $temp.FullName -Recurse -Force
}
