// Drive the English WindLDR 9.5 UI in a dedicated 1280x900 Wine desktop.
// Only operate on the foreground windows of the process launched here.
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static DWORD pid;

static volatile HWND child;

static void fail(const char *message) {
    fprintf(stderr, "WindLDR: %s\n", message);
    exit(1);
}

static HWND dialog(const char *title, int seconds) {
    char text[256] = "";
    for (int i = 0; i < seconds * 10; ++i) {
        Sleep(100);
        HWND w = GetForegroundWindow();
        DWORD owner = 0;
        GetWindowThreadProcessId(w, &owner);
        if (!w || owner != pid)
            continue;
        GetWindowTextA(w, text, sizeof text);
        if ((title ? !strcmp(text, title) : strstr(text, "[Main Program]") != NULL)) {
            Sleep(250);
            return w;
        }
    }
    fprintf(stderr, "Expected '%s', last window '%s'\n", title ? title : "main", text);
    fail("unexpected dialog or timeout");
    return NULL;
}

static BOOL CALLBACK match(HWND w, LPARAM p) {
    if (!IsWindowVisible(w))
        return TRUE;
    char text[256] = "";
    SendMessageTimeoutA(w, WM_GETTEXT, sizeof text, (LPARAM)text, SMTO_ABORTIFHUNG, 500, NULL);
    if (strcmp(text, (char *)p))
        return TRUE;
    child = w;
    return FALSE;
}

static HWND control(HWND parent, const char *label) {
    child = NULL;
    EnumChildWindows(parent, match, (LPARAM)label);
    return child;
}

static void click(int x, int y, int count) {
    DWORD owner = 0;
    GetWindowThreadProcessId(GetForegroundWindow(), &owner);
    if (owner != pid)
        fail("lost focus");
    SetCursorPos(x, y);
    Sleep(80);
    for (int i = 0; i < count; ++i) {
        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
        Sleep(30);
        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
        Sleep(65);
    }
}

static void button(HWND parent, const char *label) {
    HWND w = control(parent, label);
    if (!w || !IsWindowEnabled(w))
        fail(label);
    RECT r;
    GetWindowRect(w, &r);
    click((r.left + r.right) / 2, (r.top + r.bottom) / 2, 1);
}

static void shortcut(HWND parent, BYTE key) {
    if (parent != GetForegroundWindow())
        fail("lost main window");
    keybd_event(VK_CONTROL, 0, 0, 0);
    keybd_event(key, 0, 0, 0);
    keybd_event(key, 0, KEYEVENTF_KEYUP, 0);
    keybd_event(VK_CONTROL, 0, KEYEVENTF_KEYUP, 0);
}

int main(void) {
    STARTUPINFOA startup = {0};
    startup.cb = sizeof startup;
    PROCESS_INFORMATION process;
    char cmd[] = "WINDLDR.exe C:\\build.pjw";
    if (!CreateProcessA("WINDLDR.exe", cmd, NULL, NULL, FALSE, 0, NULL, NULL, &startup, &process))
        fail("could not start WindLDR");
    pid = process.dwProcessId;
    HWND main = dialog(NULL, 40);
    for (int i = 0; i < 40 && !control(main, "Project Window"); i++)
        Sleep(500);
    Sleep(1800);
    if (!control(main, "Project Window"))
        fail("missing Project Window");
    if (!control(main, "FC6A-C24P1CE (CPU module)"))
        fail("unexpected CPU module");
    click(379, 154, 1);
    Sleep(300);
    shortcut(main, 'M');
    HWND result = dialog("Ladder Program Conversion", 20);
    if (!control(result, "Ladder program conversion succeeded.")) {
        // Allow debug screenshots to show the diagnostics in the Info Window.
        button(result, "OK");
        Sleep(4000);
        fail("conversion failed");
    }
    button(result, "OK");
    dialog(NULL, 5);
    shortcut(main, 'S');
    Sleep(3000);
    PostMessageA(main, WM_CLOSE, 0, 0);
    if (WaitForSingleObject(process.hProcess, 15000) != WAIT_OBJECT_0)
        fail("save/close timeout");
    return 0;
}
