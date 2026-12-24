// Only starts the made-up game in the made-up ViceHook.dll (hook.c).
#include <windows.h>
int main(int argc, char **argv)
{
    HMODULE m = LoadLibraryA("ViceHook.dll");
    int (*run)(int, char **) = m ? (int (*)(int, char **))(void *)GetProcAddress(m, "run") : NULL;
    return run ? run(argc, argv) : 1;
}
