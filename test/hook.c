// A made-up ViceHook.dll with a made-up game in it, to try FireRateTest.asi under Wine:
// the image with its header, clock, component tables and two functions at the addresses of
// build 1.0.2.1; a ped with a few guns, each fired until its magazine is empty. While a
// script runs, everything of the game is write-protected: a plugin that writes crashes.
//
//   mock.exe <the .asi> <case>
#include <windows.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define API __declspec(dllexport)
#define IMAGE 0xB06D000u
#define BUILD 1794606036u
typedef void (*Entry)(void);

static uint8_t *image;
static struct { uint8_t *at; size_t size; DWORD usual, locked; } blocks[64];
static int block_count;
static void *main_fiber, *script_fiber;
static HMODULE script_module;
static Entry script_entry, unload_handler;
static uint64_t native_id, cells[16], result[4];
static int cell_count;
static char line[512], last_line[512];

// ---- the game ----
typedef struct { uint32_t hash; const char *name; double gap; int magazine; int single; uint8_t *weapon, *def, *type, *object, *part; } Gun;
static Gun guns[] = {
    { 0x5EA6E528, "BZI Vatra", 64, 30, 0 },     { 0x01B42DD9, "Kozlov Hind", 100, 30, 0 }, { 0x58A6DAA2, "Klose K17", 55, 25, 0 },
    { 0x9999AAAA, "a pistol", 100, 10, 1 },     { 0xEDDA1BF8, "VF5C", 84, 30, 0 },         { 0xD1882243, "AdB M350", 98, 100, 0 },
    { 0x62315124, "KVGA-12", 270, 8, 0 },
};
enum { GUNS = sizeof guns / sizeof *guns };
static int held = -1, shooting, loading, mode;
static double now_ms = 5000000.25, next_ms;
static uint8_t *ped, *part19, *part4B, *record, *pool_items;
static uint32_t rnd = 12345;

static double chance(void) { rnd ^= rnd << 13; rnd ^= rnd >> 17; rnd ^= rnd << 5; return rnd / 4294967296.0; }

static uint8_t *block(size_t size, DWORD usual, DWORD locked)
{
    size = (size + 0xFFF) & ~(size_t)0xFFF;
    uint8_t *p = VirtualAlloc(NULL, size, MEM_RESERVE | MEM_COMMIT, usual);
    blocks[block_count].at = p, blocks[block_count].size = size, blocks[block_count].usual = usual, blocks[block_count++].locked = locked;
    return p;
}
static uint8_t *heap(size_t size) { return block(size, PAGE_READWRITE, PAGE_READONLY); }
static uint8_t *piece(uint32_t at, uint32_t size, DWORD usual, DWORD locked)
{
    VirtualAlloc(image + at, size, MEM_COMMIT, usual);
    blocks[block_count].at = image + at, blocks[block_count].size = size, blocks[block_count].usual = usual, blocks[block_count++].locked = locked;
    return image + at;
}
static void lock_game(int on)
{
    DWORD old;
    for (int i = 0; i < block_count; i++)
        if (!VirtualProtect(blocks[i].at, blocks[i].size, on ? blocks[i].locked : blocks[i].usual, &old)) { printf("protect %d failed\n", i); exit(3); }
}
static void w32(uint8_t *p, uint32_t v) { memcpy(p, &v, 4); }
static void wf(uint8_t *p, float v) { memcpy(p, &v, 4); }
static void w64(uint8_t *p, uint64_t v) { memcpy(p, &v, 8); }

static uint64_t __stdcall handling_of(uint32_t slot) { return slot == 3 ? (uint64_t)part4B : 0; }
static int loads;
static uint64_t __stdcall weapon_at(uint8_t *places, uint32_t slot) { if (loads) printf("asked for the weapon while the game loads\n"), *(volatile int *)8 = 1; return places == part4B + 0x1410 && !slot && held >= 0 ? (uint64_t)guns[held].weapon : 0; }

static void functions(void)
{
    // The ped's component 4B by his number: as the game's begins, then on to ours.
    uint8_t a[] = { 0x89, 0xC8, 0x25, 0, 0, 0x3E, 0, 0x3D, 0, 0, 6, 0, 0x75, 0x3A, 0x81, 0xE1, 0xFF, 0xFF, 1, 0, 0x48, 0xB8, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xE0 };
    w64(a + 22, (uint64_t)handling_of);
    memcpy(image + 0x4F3A1D0, a, sizeof a);
    memcpy(image + 0x4F3A1D0 + 14 + 0x3A, "\x31\xC0\xC3", 3);
    // The weapon at a place on him.
    uint8_t b[] = { 0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xCE, 0xE8, 0xC2, 0, 0, 0, 0x48, 0x85, 0xC0, 0x48, 0x83, 0xC4, 0x28, 0x5F, 0x5E, 0xC3 };
    uint8_t c[] = { 0x48, 0xB8, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xE0 };
    w64(c + 2, (uint64_t)weapon_at);
    memcpy(image + 0x50975B0, b, sizeof b);
    memcpy(image + 0x5097680, c, sizeof c);
    if (mode == 3) image[0x50975B0] = 0xE9; // another mod's hook: not to be called
    // One that sets the next shot's time: mov eax, [the clock]; add eax, edx; mov [rcx+310h], eax; ret
    uint8_t d[] = { 0x8B, 0x05, 0, 0, 0, 0, 0x01, 0xD0, 0x89, 0x81, 0x10, 0x03, 0, 0, 0xC3 };
    w32(d + 2, 0xABBEF40 - (0xE0A0A0 + 6));
    memcpy(image + 0xE0A0A0, d, sizeof d);
    // Its row and the others' among the functions.
    uint32_t rows[][3] = { { 0xE0A0A0, 0xE0A0AF, 0 }, { 0x4F3A1D0, 0x4F3A220, 0 }, { 0x50975B0, 0x50975C8, 0 }, { 0x5097680, 0x509768C, 0 } };
    memcpy(image + 0x6000000, rows, sizeof rows);
    uint8_t *nt = image + 0x80;
    memcpy(image, "MZ", 2), w32(image + 0x3C, 0x80);
    memcpy(nt, "PE\0\0\x64\x86\x03\0", 8);
    w32(nt + 8, BUILD), nt[20] = 240, nt[24] = 0x0B, nt[25] = 2;
    w32(nt + 24 + 56, IMAGE), w32(nt + 24 + 108, 16);
    w32(nt + 24 + 112 + 24, 0x6000000), w32(nt + 24 + 112 + 28, sizeof rows);
    if (mode >= 10) {
        // As big as the game: ~80 MB of code in functions of 0x100 bytes each.
        uint32_t n = 0; uint32_t *r = (uint32_t *)(image + 0x6000000);
        static const uint8_t body[] = { 0x48,0x89,0x5C,0x24,0x08, 0x48,0x8B,0x81,0x10,0x03,0,0, 0xF3,0x0F,0x10,0x81,0xAC,0x11,0,0, 0x0F,0xAF,0xC2, 0x48,0x8D,0x4C,0x24,0x20, 0x33,0xC0, 0x90 };
        for (uint32_t a = 0x10000; a < 0x5200000; a += 0x100) {
            if (a >= 0xE0A000 && a < 0xE0A200) continue;
            if (a >= 0x4F3A100 && a < 0x4F3A300) continue;
            if (a >= 0x5097500 && a < 0x5097800) continue;
            for (int k = 0; k < 0xF8; k += sizeof body) memcpy(image + a + k, body, k + sizeof body > 0xF8 ? 0xF8 - k : sizeof body);
            image[a + 5 + 3] = 0x18; // not the place
            r[n * 3] = a, r[n * 3 + 1] = a + 0xF8, r[n * 3 + 2] = 0, n++;
        }
        memcpy(r + n * 3, rows, sizeof rows); n += 4;
        w32(nt + 24 + 112 + 28, n * 12);
        printf("%u functions\n", n);
    }
    struct { const char *name; uint32_t size, at, flags; } parts[] = { { ".text", 0x5400000, 0x1000, 0x60000020 }, { ".pdata", 0x500000, 0x6000000, 0x40000040 }, { ".data", 0x86D000, 0xA800000, 0xC0000040 } };
    for (int i = 0; i < 3; i++) {
        uint8_t *s = nt + 24 + 240 + i * 40;
        strcpy((char *)s, parts[i].name), w32(s + 8, parts[i].size), w32(s + 12, parts[i].at), w32(s + 36, parts[i].flags);
    }
}

// A kind of entity: its count, table and pools; and one component of one of them.
static uint8_t *peds, *ped_pools, *objects, *object_pools;
static void component(uint8_t *table, uint8_t *pools, int slot, int number, uint8_t *at, uint64_t size)
{
    uint16_t place = 1;
    memcpy(table + (slot * 80 + number) * 2, &place, 2);
    w64(pools + number * 16, (uint64_t)at - size), w64(pools + number * 16 + 8, size);
}

static void make(void)
{
    image = VirtualAlloc(NULL, IMAGE, MEM_RESERVE, PAGE_READWRITE);
    piece(0, 0x1000, PAGE_READWRITE, PAGE_READONLY);
    piece(0x1000, 0x5400000 - 0x1000, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_READ);
    piece(0x6000000, 0x500000, PAGE_READWRITE, PAGE_READONLY);
    piece(0x65F0000, 0x10000, PAGE_READWRITE, PAGE_READONLY);
    piece(0xA900000, IMAGE - 0xA900000, PAGE_READWRITE, PAGE_READONLY);
    functions();
    ped = heap(0x4000), peds = heap(0x4000), ped_pools = heap(0x1000), objects = heap(0x4000), object_pools = heap(0x1000), pool_items = heap(0x4000);
    part19 = heap(0x1000), part4B = heap(0x2000), record = heap(0x1000);
    memset(peds, 0xFF, 0x4000), memset(objects, 0xFF, 0x4000);
    w64(image + 0xAB56E38, (uint64_t)ped);
    w32(ped + 0x9C, 0x60003);
    w32(image + 0xABBEECC, 80), w64(image + 0xABBEED8, (uint64_t)peds), w64(image + 0xABBEEE8, (uint64_t)ped_pools);
    w32(image + 0xABBE024, 80), w64(image + 0xABBE030, (uint64_t)objects), w64(image + 0xABBE040, (uint64_t)object_pools);
    component(peds, ped_pools, 3, 0x19, part19, 0x900);
    component(peds, ped_pools, 3, 0x4B, part4B, 0x1900);
    w64(part19 + 0x88, (uint64_t)record);
    uint8_t *pool = heap(0x1000);
    w64(image + 0xABBE2E8, (uint64_t)pool), w64(pool, (uint64_t)pool_items), w32(pool + 8, 0x200);
    for (int i = 0; i < GUNS; i++) {
        Gun *g = guns + i;
        uint8_t *all = heap(0x8000);
        g->weapon = all, g->def = all + 0x2000, g->type = all + 0x3000, g->part = all + 0x4000;
        w64(g->weapon + 0x350, (uint64_t)image + 0x65FB960);
        w64(g->weapon + 0x28, (uint64_t)g->def), w32(g->weapon + 0x10, g->hash);
        w32(g->def + 0x20, g->hash), w64(g->def + 0x28, (uint64_t)g->def + 0x100), w64(g->def + 0x110, (uint64_t)g->type);
        wf(g->type + 0x12C, 250), w32(g->type + 0x150, 0x1111 * i), wf(g->type + 0x168, -1), wf(g->type + 0x178, -1);
        w64(g->part + 0x1F08, (uint64_t)g->weapon), w64(g->weapon + 0x780, (uint64_t)g->weapon + 0x1C00);
        w32(pool_items + (i + 2) * 0x200 + 0x9C, 0x80000 | (i + 5));
        if (mode != 2) wf(g->weapon + 0x11AC, (float)(g->gap / 1000)), wf(g->weapon + 0x11A8, (float)(1000 / g->gap));
        else wf(g->type + 0x2C0, (float)(g->gap / 1000)); // somewhere else
    }
}

static void take(int n)
{
    held = n;
    // The object's component is found by its own number: one pool that starts at this gun's.
    if (n >= 0) component(objects, object_pools, n + 5, 0x1D, guns[n].part, 0x2100);
    w32(record + 0x18, n < 0 ? 0x1FFFF : 0x1540000 | (n + 2));
}

static int due;
static void timer_turn(int trigger)
{
    Gun *g = guns + held;
    float *t = (float *)(g->weapon + 0x1C00) + 12, dt = *(float *)(image + 0xABBEF4C), gap = (float)(g->gap / 1000);
    int after = t[1] > 0; // the state after a shot
    if (after && !trigger) { t[0] += dt, t[1] += dt, due = 0; return; }
    if (after && mode == 21) t[2] = 0;
    t[2] += dt, t[1] = 0, t[0] = t[2], due = 0;
    if (trigger && t[2] >= gap) due = 1, t[1] = t[0] = t[2] - gap + 1e-6f, t[2] = 0;
}
static void shot_turn(int *rounds)
{
    if (due) --*rounds, w32(guns[held].weapon + 0x11A4, (uint32_t)now_ms);
    if (due && mode == 24) wf(guns[held].weapon + 0x11A8, 0), wf(guns[held].weapon + 0x11AC, 0);
    due = 0;
}

// The weapon's turn in a frame.
static void weapon_turn(int trigger, int *rounds)
{
    uint32_t now = (uint32_t)now_ms;
    shooting = 0;
    if (held < 0) return;
    Gun *g = guns + held;
    if (mode >= 20) {
        // As the game does it, by its recordings: the timer, then the script, then the shot
        // (`shot_turn`). 20: the wait goes on from what is in it, 21: begins at nothing.
        timer_turn(trigger && *rounds > 0);
        return;
    }
    if (mode != 2) w32(g->weapon + 0x30C, now);
    if (trigger && *rounds > 0 && now >= (uint32_t)next_ms) {
        shooting = 1, --*rounds;
        next_ms = now + g->gap;
        if (mode != 2) w32(g->weapon + 0x310, now + (uint32_t)g->gap), w32(g->weapon + 0x314, now + (uint32_t)g->gap - 10);
        else wf(g->weapon + 0x440, (float)((now + g->gap - 4990000) / 1000)); // in another clock and unit
        w32(part4B + 0x1848, now);
        w32(g->weapon + 0x560, *rounds);
    }
    wf(g->weapon + 0x40, (float)chance());
}

// ---- ViceHook ----
API void scriptRegister(HMODULE m, Entry e) { script_module = m, script_entry = e; }
API void scriptUnregister(HMODULE m) { if (m == script_module) script_entry = NULL; }
API void scriptWait(DWORD ms) { (void)ms; SwitchToFiber(main_fiber); }
API void drawText(const char *t, float x, float y, float size, uint32_t rgba, int align) { (void)x, (void)y, (void)size, (void)rgba, (void)align; snprintf(line, sizeof line, "%s", t); }
static DWORD box_first, box_last; static float box_y; static uint32_t box_dim = 255;
API void drawRect(float x, float y, float w, float h, uint32_t rgba) { (void)x, (void)h; if (w > 0.1f) { if (!box_first) box_first = GetTickCount(); box_last = GetTickCount(), box_y = y; if ((rgba & 255) < box_dim) box_dim = rgba & 255; } }
API void showNotification(const char *t) { printf("notification: %s\n", t); }
API void logLine(const char *t) { printf("ViceHook.log: %s\n", t); }
API uint32_t getGameVersion(void) { return mode == 6 ? 5 : BUILD; }
API uint32_t getHookVersion(void) { return 0x001100; }
API void *getGameBase(void) { return image; }
API void nativeInit(uint64_t id) { native_id = id, cell_count = 0; }
API void nativePush64(uint64_t c) { cells[cell_count++ & 15] = c; }
API BOOL nativeExists(uint64_t id) { (void)id; return TRUE; }
API void unloadHandlerRegister(HMODULE m, Entry e) { (void)m; unload_handler = e; }
API uint64_t *nativeCall(void)
{
    result[0] = result[1] = 0;
    switch (native_id) {
    case 0x6471F11FF69D8A77: if (!loads) result[0] = 0x1234567812345678, result[1] = 7; return result;
    case 0x582C0998B0981713: result[0] = (uint32_t)now_ms; return result;
    }
    if (cells[0] != 0x1234567812345678 || cells[1] != 7) { printf("not the ped\n"); exit(4); }
    switch (native_id) {
    case 0x32F80E5ECB9E97D7: result[0] = 0xAB00 | shooting; break;
    case 0x739BA6AEDB4EFF39: result[0] = loading; break;
    case 0x465FE2ABC5781BB4:
        if (cell_count != 5 || cells[3] || cells[4]) { printf("wrong cells\n"); exit(4); }
        *(uint32_t *)cells[2] = held < 0 ? 0 : guns[held].hash, result[0] = held >= 0;
        break;
    default: printf("another native: %llx\n", (unsigned long long)native_id); exit(4);
    }
    return result;
}

static void CALLBACK fiber(void *entry) { ((Entry)entry)(); }
static void scripts(void)
{
    if (!script_entry) return;
    if (!script_fiber) script_fiber = CreateFiber(0, fiber, script_entry);
    if (mode < 20) lock_game(1); // from 20 on: the version that writes
    SwitchToFiber(script_fiber);
    if (mode < 20) lock_game(0);
    if (strcmp(line, last_line)) printf("screen: %s\n", strcpy(last_line, line));
}

static void load(const char *plugin)
{
    HMODULE m = LoadLibraryA(plugin);
    if (!m) { printf("not loaded: %lu\n", GetLastError()); exit(2); }
    Entry on_load = (Entry)(void *)GetProcAddress(m, "ViceHookOnLoad");
    if (!on_load) { printf("no ViceHookOnLoad\n"); exit(2); }
    on_load();
    if (script_module != m || !script_entry || !unload_handler) { printf("not registered\n"); exit(2); }
}
static void unload(const char *plugin)
{
    HMODULE m = script_module;
    unload_handler();
    script_entry = NULL, unload_handler = NULL;
    if (script_fiber) DeleteFiber(script_fiber), script_fiber = NULL;
    FreeLibrary(m);
    for (int i = 0; i < 100 && GetModuleHandleA(plugin); i++) Sleep(50);
    printf("%s\n", GetModuleHandleA(plugin) ? "STILL LOADED" : "it went");
}

static void frame(int trigger, int *rounds, double fps)
{
    double dt = 1000 / fps + chance() * 5 - 2.5;
    now_ms += dt;
    w32(image + 0xABBEF40, (uint32_t)now_ms), w32(image + 0xABBEF44, *(uint32_t *)(image + 0xABBEF44) + 1), wf(image + 0xABBEF4C, (float)(dt / 1000));
    if (mode == 1) {
        // The script first; the native tells of a shot in the frame after it.
        scripts();
        weapon_turn(trigger, rounds);
    } else {
        weapon_turn(trigger, rounds);
        scripts();
        if (mode == 5) scripts(); // twice in a frame
        if (mode >= 20 && held >= 0) shot_turn(rounds);
    }
}

API int run(int argc, char **argv)
{
    setvbuf(stdout, NULL, _IONBF, 0);
    mode = argc > 2 ? atoi(argv[2]) : 0;
    double fps = argc > 3 ? atof(argv[3]) : 33;
    main_fiber = ConvertThreadToFiber(NULL);
    make();
    load(argv[1]);
    int none = 0;
    if (mode >= 20) {
        if (mode == 23) {
            // Only the message: 8 s until it comes, 6.5 s of it, and then nothing more.
            DWORD start = GetTickCount();
            while (GetTickCount() - start < 19000) frame(0, &none, 60), Sleep(5);
            printf("the box: after %lu ms, for %lu ms, at y %.3f, faded to %u\n", box_first - start, box_last - box_first, box_y, box_dim);
            unload(argv[1]);
            return 0;
        }
        if (mode == 26) {
            // What it costs: time in the script a frame.
            LARGE_INTEGER q, a, b; QueryPerformanceFrequency(&q);
            int rounds = 1 << 30; double most = 0;
            for (int part = 0; part < 6; part++) {
                double sum = 0; const int many = 5000;
                for (int i = 0; i < many; i++) {
                    if (i % 1000 == 0) take(i / 1000 % 3);
                    double dt = 1000 / 60.0; now_ms += dt;
                    w32(image + 0xABBEF40, (uint32_t)now_ms), w32(image + 0xABBEF44, *(uint32_t *)(image + 0xABBEF44) + 1), wf(image + 0xABBEF4C, (float)(dt / 1000));
                    weapon_turn(i % 200 < 120, &rounds);
                    QueryPerformanceCounter(&a); scripts(); QueryPerformanceCounter(&b);
                    double us = (b.QuadPart - a.QuadPart) * 1e6 / q.QuadPart; sum += us; if (us > most) most = us;
                    shot_turn(&rounds);
                }
                printf("after %d frames: %.1f us a frame (longest %.0f)\n", (part + 1) * many, sum / many, most);
            }
            unload(argv[1]);
            return 0;
        }
        if (mode == 25) {
            // A pistol, as it was recorded: it gets ready, and fires at a pull that begins after that.
            static const double r25[] = { 20, 30, 47, 60 };
            Gun *g = guns + 3; float gap = .16f, *t = (float *)(g->weapon + 0x1C00) + 12;
            wf(g->weapon + 0x11AC, gap), wf(g->weapon + 0x11A8, 1 / gap), take(3), t[0] = t[1] = 5;
            for (int f = 0; f < 4; f++) {
                int ready = 1, was = 0, shots = 0, pulls = 30, seen = 0; double start = now_ms + 500, first = 0, last = 0;
                while (now_ms < start + pulls * 180 + 1500) {
                    LARGE_INTEGER q, a, b; QueryPerformanceFrequency(&q); static LARGE_INTEGER before; if (!before.QuadPart) QueryPerformanceCounter(&before);
                    a = before; do { Sleep(1); QueryPerformanceCounter(&b); } while ((b.QuadPart - a.QuadPart) * 1000.0 / q.QuadPart < 1000 / r25[f] - 1);
                    before = b; double dt = (b.QuadPart - a.QuadPart) * 1000.0 / q.QuadPart, in = now_ms + dt - start;
                    now_ms += dt;
                    w32(image + 0xABBEF40, (uint32_t)now_ms), w32(image + 0xABBEF44, *(uint32_t *)(image + 0xABBEF44) + 1), wf(image + 0xABBEF4C, (float)(dt / 1000));
                    int down = in >= 0 && in < pulls * 180 && fmod(in, 180) < 110, pull = down && !was, shot = ready && pull;
                    was = down, seen += pull;
                    if (shot) t[0] = t[1] = (float)(dt / 1000), t[2] = 0, ready = 0, shots++, last = now_ms, first = first ? first : now_ms;
                    else if (ready) t[0] += (float)(dt / 1000), t[1] += (float)(dt / 1000);
                    else { float w = t[2] + (float)(dt / 1000); t[0] += (float)(dt / 1000); if (w >= gap) ready = 1, t[1] = w - gap + 1e-6f, t[2] = 0; else t[1] = 0, t[2] = w; }
                    scripts();
                    if (shot) w32(g->weapon + 0x11A4, (uint32_t)now_ms);
                }
                printf("pistol at %.0f FPS: %d pulls, %d shots, %.2f a second\n", r25[f], seen, shots, (shots - 1) * 1000 / (last - first));
            }
            unload(argv[1]);
            return 0;
        }
        if (mode == 22) { loads = 1; for (int i = 0; i < 50; i++) frame(0, &none, 60); loads = 0; }
        static const double rates[] = { 20, 29, 43, 60 };
        for (int f = 0; f < 4; f++)
            for (int n = 0; n < 2; n++)
                for (int k = 0; k < 2; k++) {
                    int rounds = guns[n].magazine;
                    take(n);
                    for (int i = 0; i < 30; i++) frame(0, &rounds, rates[f]);
                    for (int i = 0; i < 400; i++) frame(1, &rounds, rates[f]);
                }
        unload(argv[1]);
        return 0;
    }
    LARGE_INTEGER f, a, b; QueryPerformanceFrequency(&f);
    #define NOW(x) QueryPerformanceCounter(&x)
    #define MS ((b.QuadPart - a.QuadPart) * 1000.0 / f.QuadPart)
    if (mode == 10) { // unload before the first tick, then many reloads with ticks
        printf("before the first tick: "); unload(argv[1]); load(argv[1]);
        for (int k = 0; k < 60; k++) {
            for (int i = 0; i < 3; i++) frame(0, &none, fps);
            freopen("NUL", "w", stdout); unload(argv[1]); freopen("CONOUT$", "w", stdout);
            DWORD t = TlsAlloc(); TlsFree(t);
            if (k % 10 == 0) { FILE *o = fopen("tls.txt", "a"); fprintf(o, "reload %d: next TLS index %lu, handles? loaded %d\n", k, t, GetModuleHandleA(argv[1]) != 0); fclose(o); }
            load(argv[1]);
        }
        unload(argv[1]);
        return 0;
    }
    if (mode == 11 || mode == 12 || mode == 13 || mode == 14 || mode == 15) { // two or three guns at once, then unload/exit while the first is judged
        for (int i = 0; i < 50; i++) frame(0, &none, fps);
        double longest = 0;
        for (int n = 0; n < 3; n++) {
            Gun *g = guns + n; int rounds = g->magazine; take(n); next_ms = now_ms;
            for (int i = 0; i < 30; i++) frame(0, &rounds, fps);
            for (int i = 0; rounds > 0 && i < 3000; i++) { NOW(a); frame(1, &rounds, fps); NOW(b); if (MS > longest) longest = MS; }
            for (int i = 0; i < 40; i++) frame(1, &rounds, fps);
            if (n == 0) Sleep(200);
        }
        printf("all fired; longest frame %.1f ms\n", longest);
        if (mode == 13) Sleep(20000);
        if (mode == 14 || mode == 15) {
            // As VISE's reload_vicehook(): handler, script dropped, FreeLibrary, and at once LoadLibrary of the same path, ViceHookOnLoad.
            if (mode == 15) Sleep(6000); // nothing is judged any more
            for (int k = 1; k <= 3; k++) {
                HMODULE m = script_module; if (unload_handler) unload_handler();
                script_entry = NULL, unload_handler = NULL; if (script_fiber) DeleteFiber(script_fiber), script_fiber = NULL;
                FreeLibrary(m);
                HMODULE m2 = LoadLibraryA(argv[1]); ((Entry)(void *)GetProcAddress(m2, "ViceHookOnLoad"))();
                printf("reload %d: %s module, script %s, unload handler %s\n", k, m == m2 ? "the same" : "another", script_entry ? "registered" : "NOT registered", unload_handler ? "registered" : "NOT registered");
                script_module = m2; line[0] = 0;
                for (int i = 0; i < 60; i++) frame(0, &none, fps), Sleep(5);
                printf("reload %d: on screen: '%s'\n", k, line);
                Gun *g = guns + 4; int rounds = g->magazine; take(4); next_ms = now_ms;
                for (int i = 0; i < 200; i++) frame(1, &rounds, fps);
            }
            Sleep(8000); frame(0, &none, fps);
            if (unload_handler) unload_handler();
            script_entry = NULL; if (script_fiber) DeleteFiber(script_fiber), script_fiber = NULL;
            FreeLibrary(script_module); Sleep(1000); printf("%s\n", GetModuleHandleA(argv[1]) ? "STILL LOADED" : "it went");
            return 0;
        }
        if (mode == 12) ExitProcess(0);
        NOW(a); unload(argv[1]); NOW(b); printf("gone after %.0f ms\n", MS);
        return 0;
    }
    for (int i = 0; i < 50; i++) frame(0, &none, fps);
    for (int turn = 0; turn < (mode == 2 ? 2 : 1); turn++)
        for (int n = 0; n < GUNS; n++) {
            Gun *g = guns + n;
            int rounds = g->magazine;
            take(n);
            next_ms = now_ms;
            for (int i = 0; i < 30; i++) frame(0, &rounds, fps);
            for (int i = 0; rounds > 0 && i < 3000; i++) {
                // The pistol: he pulls the trigger now and then.
                int trigger = !g->single || chance() < 0.15;
                frame(trigger, &rounds, fps);
            }
            loading = 1;
            for (int i = 0; i < 40; i++) frame(1, &rounds, fps);
            loading = 0;
            Sleep(mode == 2 ? 2500 : 300);
            if (mode == 4 && n == 1) { printf("reload\n"); unload(argv[1]); load(argv[1]); for (int i = 0; i < 10; i++) frame(0, &none, fps); }
        }
    take(-1);
    for (int i = 0; i < 10; i++) frame(0, &none, fps);
    Sleep(mode == 6 ? 9000 : 1500);
    for (int i = 0; i < 10; i++) frame(0, &none, fps);
    unload(argv[1]);
    printf("end\n");
    return 0;
}
BOOL WINAPI DllMain(HINSTANCE h, DWORD why, void *r) { (void)h, (void)why, (void)r; return TRUE; }
