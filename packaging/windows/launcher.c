/* Starts bin\rangee.exe, which has to be beside its libraries: with this, the
   folder one opens shows a single program. */
#include <windows.h>
#include <wchar.h>

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE before, PWSTR words, int show)
{
    wchar_t program[32768], line[32768];
    DWORD length = GetModuleFileNameW(NULL, program, 32768);
    wchar_t *name = wcsrchr(program, L'\\');
    if (length == 0 || name == NULL || name - program > 32700)
        return 1;
    wcscpy(name, L"\\bin\\rangee.exe");
    if (_snwprintf(line, 32767, L"\"%ls\" %ls", program, words) < 0)
        return 1;
    line[32767] = 0;
    STARTUPINFOW startup = {.cb = sizeof startup};
    PROCESS_INFORMATION started;
    if (!CreateProcessW(program, line, NULL, NULL, FALSE, 0, NULL, NULL, &startup, &started)) {
        MessageBoxW(NULL, program, L"rang\u00e9e", MB_ICONERROR);
        return 1;
    }
    return 0;
}
