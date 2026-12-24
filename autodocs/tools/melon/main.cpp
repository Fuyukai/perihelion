// Runs a game in the melonDS core without a window, under control of a script.
// See README.md in this directory.

#include <chrono>
#include <condition_variable>
#include <cstdarg>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <functional>
#include <iostream>
#include <memory>
#include <mutex>
#include <sstream>
#include <string>
#include <thread>
#include <vector>

#include "Args.h"
#include "GPU.h"
#include "NDS.h"
#include "NDSCart.h"
#include "Platform.h"
#include "Savestate.h"
#include "Trace.h"

using namespace melonDS;

namespace melonDS::Trace
{
std::vector<bool> Executed(1 << 24);
std::vector<Watch> Watches;
void (*OnExecute)(ARM&, u32) = nullptr;
void (*OnWrite)(ARM&, u32, u32, int) = nullptr;
void (*OnGeometry)(u8, u32) = nullptr;
void (*OnVBlank)() = nullptr;
void (*OnRender)(GPU&) = nullptr;
}

namespace melonDS::Platform
{
struct FileHandle { FILE* file; };
struct Thread { std::thread thread; };
struct Mutex { std::mutex mutex; };
struct Semaphore { std::mutex mutex; std::condition_variable changed; int count = 0; };

void SignalStop(StopReason reason, void*) { fprintf(stderr, "stopped: %d\n", reason); }
std::string GetLocalFilePath(const std::string& name) { return name; }

FileHandle* OpenFile(const std::string& path, FileMode mode)
{
    if (mode & Write) return nullptr;
    FILE* file = fopen(path.c_str(), "rb");
    return file ? new FileHandle{file} : nullptr;
}

FileHandle* OpenLocalFile(const std::string& path, FileMode mode) { return OpenFile(path, mode); }
bool FileExists(const std::string& name) { return std::ifstream(name).good(); }
bool LocalFileExists(const std::string& name) { return FileExists(name); }
bool CheckFileWritable(const std::string&) { return false; }
bool CheckLocalFileWritable(const std::string&) { return false; }
bool CloseFile(FileHandle* f) { fclose(f->file); delete f; return true; }
bool IsEndOfFile(FileHandle* f) { return feof(f->file); }
bool FileReadLine(char* str, int count, FileHandle* f) { return fgets(str, count, f->file); }
u64 FilePosition(FileHandle* f) { return ftell(f->file); }
bool FileSeek(FileHandle* f, s64 offset, FileSeekOrigin origin)
{
    int from = origin == FileSeekOrigin::Start ? SEEK_SET : origin == FileSeekOrigin::Current ? SEEK_CUR : SEEK_END;
    return fseek(f->file, offset, from) == 0;
}
void FileRewind(FileHandle* f) { rewind(f->file); }
u64 FileRead(void* data, u64 size, u64 count, FileHandle* f) { return fread(data, size, count, f->file); }
bool FileFlush(FileHandle*) { return true; }
u64 FileWrite(const void*, u64, u64, FileHandle*) { return 0; }
u64 FileWriteFormatted(FileHandle*, const char*, ...) { return 0; }
u64 FileLength(FileHandle* f)
{
    long at = ftell(f->file);
    fseek(f->file, 0, SEEK_END);
    long length = ftell(f->file);
    fseek(f->file, at, SEEK_SET);
    return length;
}

void Log(LogLevel level, const char* format, ...)
{
    if (level < Warn) return;
    va_list arguments;
    va_start(arguments, format);
    vfprintf(stderr, format, arguments);
    va_end(arguments);
}

Thread* Thread_Create(std::function<void()> body) { return new Thread{std::thread(body)}; }
void Thread_Free(Thread* t) { if (t->thread.joinable()) t->thread.detach(); delete t; }
void Thread_Wait(Thread* t) { if (t->thread.joinable()) t->thread.join(); }

Semaphore* Semaphore_Create() { return new Semaphore; }
void Semaphore_Free(Semaphore* s) { delete s; }
void Semaphore_Reset(Semaphore* s) { std::lock_guard lock(s->mutex); s->count = 0; }
void Semaphore_Wait(Semaphore* s)
{
    std::unique_lock lock(s->mutex);
    s->changed.wait(lock, [s] { return s->count > 0; });
    s->count--;
}
bool Semaphore_TryWait(Semaphore* s, int ms)
{
    std::unique_lock lock(s->mutex);
    if (!s->changed.wait_for(lock, std::chrono::milliseconds(ms), [s] { return s->count > 0; })) return false;
    s->count--;
    return true;
}
void Semaphore_Post(Semaphore* s, int count)
{
    { std::lock_guard lock(s->mutex); s->count += count; }
    s->changed.notify_all();
}

Mutex* Mutex_Create() { return new Mutex; }
void Mutex_Free(Mutex* m) { delete m; }
void Mutex_Lock(Mutex* m) { m->mutex.lock(); }
void Mutex_Unlock(Mutex* m) { m->mutex.unlock(); }
bool Mutex_TryLock(Mutex* m) { return m->mutex.try_lock(); }

void Sleep(u64) {}
u64 GetMSCount() { return 0; }
u64 GetUSCount() { return 0; }
void WriteNDSSave(const u8*, u32, u32, u32, void*) {}
void WriteGBASave(const u8*, u32, u32, u32, void*) {}
void WriteFirmware(const Firmware&, u32, u32, void*) {}
void WriteDateTime(int, int, int, int, int, int, void*) {}
void MP_Begin(void*) {}
void MP_End(void*) {}
int MP_SendPacket(u8*, int, u64, void*) { return 0; }
int MP_RecvPacket(u8*, u64*, void*) { return 0; }
int MP_SendCmd(u8*, int, u64, void*) { return 0; }
int MP_SendReply(u8*, int, u64, u16, void*) { return 0; }
int MP_SendAck(u8*, int, u64, void*) { return 0; }
int MP_RecvHostPacket(u8*, u64*, void*) { return 0; }
u16 MP_RecvReplies(u8*, u64, u16, void*) { return 0; }
int Net_SendPacket(u8*, int, void*) { return 0; }
int Net_RecvPacket(u8*, void*) { return 0; }
void Camera_Start(int, void*) {}
void Camera_Stop(int, void*) {}
void Camera_CaptureFrame(int, u32*, int, int, bool, void*) {}
void Mic_Start(void*) {}
void Mic_Stop(void*) {}
int Mic_ReadInput(s16*, int, void*) { return 0; }
AACDecoder* AAC_Init() { return nullptr; }
void AAC_DeInit(AACDecoder*) {}
bool AAC_Configure(AACDecoder*, int, int) { return false; }
bool AAC_DecodeFrame(AACDecoder*, const void*, int, void*, int) { return false; }
bool Addon_KeyDown(KeyType, void*) { return false; }
void Addon_RumbleStart(u32, void*) {}
void Addon_RumbleStop(void*) {}
float Addon_MotionQuery(MotionQueryType, void*) { return 0; }
DynamicLibrary* DynamicLibrary_Load(const char*) { return nullptr; }
void DynamicLibrary_Unload(DynamicLibrary*) {}
void* DynamicLibrary_LoadFunction(DynamicLibrary*, const char*) { return nullptr; }
}

static int frame = 0;
static std::vector<Trace::Watch> shown;

static std::vector<u8> readFile(const std::string& path)
{
    std::ifstream file(path, std::ios::binary);
    if (!file) { fprintf(stderr, "cannot open %s\n", path.c_str()); exit(1); }
    return {std::istreambuf_iterator<char>(file), {}};
}

// Memory as the processor sees it, including the tightly coupled memories.
static u8 readByte(NDS& nds, u32 address)
{
    if (address < nds.ARM9.ITCMSize) return nds.ARM9.ITCM[address & 0x7FFF];
    if ((address & nds.ARM9.DTCMMask) == nds.ARM9.DTCMBase) return nds.ARM9.DTCM[address & 0x3FFF];
    return nds.ARM9Read8(address);
}

static void screenshot(NDS& nds, const std::string& path)
{
    std::ofstream file(path, std::ios::binary);
    file << "P6\n256 384\n255\n";
    for (int screen = 0; screen < 2; screen++)
    {
        const u32* pixels = nds.GPU.Framebuffer[nds.GPU.FrontBuffer][screen].get();
        for (int i = 0; i < 256 * 192; i++)
        {
            char rgb[3] = {char(pixels[i] >> 16), char(pixels[i] >> 8), char(pixels[i])};
            file.write(rgb, 3);
        }
    }
}

static u32 keyBit(const std::string& name)
{
    static const char* names[] = {"A", "B", "Select", "Start", "Right", "Left", "Up", "Down", "R", "L", "X", "Y"};
    for (int i = 0; i < 12; i++) if (name == names[i]) return 1 << i;
    fprintf(stderr, "no key %s\n", name.c_str());
    exit(1);
}

static void onExecute(ARM& cpu, u32 address)
{
    printf("exec %d %08x", frame, address);
    for (int i = 0; i < 12; i++) printf(" r%d=%x", i, cpu.R[i]);
    printf(" sp=%x lr=%x", cpu.R[13], cpu.R[14]);
    for (const Trace::Watch& region : shown)
    {
        printf(" %08x=", region.Start);
        for (u32 i = 0; i < region.Size; i++) printf("%02x", readByte(*NDS::Current, region.Start + i));
    }
    printf("\n");
}

static void onWrite(ARM& cpu, u32 address, u32 value, int size)
{
    printf("write %d %08x =%x size=%d pc=%x lr=%x\n", frame, address, value, size,
        cpu.R[15] - ((cpu.CPSR & 0x20) ? 4 : 8), cpu.R[14]);
}

static std::ofstream geometry;
static std::string geometryPath;
static std::vector<u8> textures;

// Commands that run after the vertical blank belong to the next picture, but the current one is drawn later.
static bool isBlank = false;
static std::vector<u32> held;

static void put(const void* data, size_t size) { geometry.write(static_cast<const char*>(data), size); }

static std::string numbered(const char* suffix)
{
    char name[24];
    snprintf(name, sizeof name, "%05d.%s", frame + 1, suffix);
    return geometryPath + name;
}

static void onGeometry(u8 command, u32 parameter)
{
    u32 record[2] = {command, parameter};
    if (isBlank) held.insert(held.end(), record, record + 2);
    else put(record, sizeof record);
}

static void onVBlank() { isBlank = true; }

static void onRender(GPU& gpu)
{
    const GPU3D& engine = gpu.GPU3D;
    u32 header[8] = {0x100, u32(frame + 1), engine.RenderDispCnt, engine.RenderAlphaRef,
        engine.RenderClearAttr1, engine.RenderClearAttr2, engine.RenderFogColor, engine.RenderFogOffset};
    put(header, sizeof header);
    put(engine.RenderToonTable, 64);
    put(engine.RenderEdgeTable, 16);
    put(engine.RenderFogDensityTable, 34);
    put("\0", 2);

    put(held.data(), held.size() * 4);
    held.clear();
    isBlank = false;

    std::vector<u8> now(gpu.VRAMFlat_Texture, gpu.VRAMFlat_Texture + 0x80000);
    now.insert(now.end(), gpu.VRAMFlat_TexPal, gpu.VRAMFlat_TexPal + 0x20000);
    if (now != textures)
    {
        textures = std::move(now);
        std::ofstream(numbered("vram"), std::ios::binary).write((char*)textures.data(), textures.size());
    }

    std::ofstream picture(numbered("3d"), std::ios::binary);
    for (int line = 0; line < 192; line++) picture.write((char*)gpu.GPU3D.GetLine(line), 256 * 4);
}

int main(int count, char** arguments)
{
    if (count != 2) { fprintf(stderr, "usage: melon-script ROM < SCRIPT\n"); return 1; }

    NDSArgs args;
    args.JIT = std::nullopt;
    auto nds = std::make_unique<NDS>(std::move(args));
    NDS::Current = nds.get();
    auto rom = readFile(arguments[1]);
    nds->SetNDSCart(NDSCart::ParseROM(rom.data(), rom.size(), nullptr));
    nds->Reset();
    nds->SetupDirectBoot("game.nds");
    nds->Start();
    Trace::OnExecute = onExecute;
    Trace::OnWrite = onWrite;

    std::string line;
    while (std::getline(std::cin, line))
    {
        std::istringstream words(line);
        std::string command, path;
        if (!(words >> command) || command[0] == '#') continue;
        auto number = [&]
        {
            std::string word;
            words >> word;
            if (word.empty() || word[0] == '-') { fprintf(stderr, "bad number in: %s\n", line.c_str()); exit(1); }
            return u32(std::stoul(word, nullptr, 0));
        };

        if (command == "load")
        {
            words >> path;
            auto data = readFile(path);
            Savestate state(data.data(), data.size(), false);
            if (!nds->DoSavestate(&state) || state.Error) { fprintf(stderr, "cannot load %s\n", path.c_str()); return 1; }
        }
        else if (command == "save")
        {
            words >> path;
            Savestate state;
            nds->DoSavestate(&state);
            state.Finish();
            std::ofstream(path, std::ios::binary).write((char*)state.Buffer(), state.Length());
        }
        else if (command == "run") for (u32 n = number(); n > 0; n--) { nds->RunFrame(); frame++; }
        else if (command == "record")
        {
            u32 frames = number();
            words >> path;
            for (u32 n = 0; n < frames; n++)
            {
                nds->RunFrame();
                frame++;
                char name[16];
                snprintf(name, sizeof name, "%05d.ppm", frame);
                screenshot(*nds, path + name);
            }
        }
        else if (command == "keys")
        {
            u32 mask = 0xFFF;
            for (std::string key; words >> key;) mask &= ~keyBit(key);
            nds->SetKeyMask(mask);
        }
        else if (command == "touch") { u32 x = number(), y = number(); nds->TouchScreen(x, y); }
        else if (command == "release") nds->ReleaseScreen();
        else if (command == "shot") { words >> path; screenshot(*nds, path); }
        else if (command == "dump")
        {
            u32 address = number(), size = number();
            words >> path;
            std::ofstream file(path, std::ios::binary);
            for (u32 i = 0; i < size; i++) file.put(readByte(*nds, address + i));
        }
        else if (command == "read")
        {
            u32 address = number(), size = number();
            printf("read %d %08x ", frame, address);
            for (u32 i = 0; i < size; i++) printf("%02x", readByte(*nds, address + i));
            printf("\n");
        }
        else if (command == "poke")
        {
            u32 address = number(), value = number(), size = number();
            for (u32 i = 0; i < size; i++)
            {
                if ((address & nds->ARM9.DTCMMask) == nds->ARM9.DTCMBase) nds->ARM9.DTCM[(address + i) & 0x3FFF] = value >> (i * 8);
                else nds->ARM9Write8(address + i, value >> (i * 8));
            }
        }
        else if (command == "exec") Trace::Executed[(number() >> 1) & 0xFFFFFF] = true;
        else if (command == "show") { u32 start = number(), size = number(); shown.push_back({start, size}); }
        else if (command == "watch") { u32 start = number(), size = number(); Trace::Watches.push_back({start, size}); }
        else if (command == "geometry")
        {
            words >> geometryPath;
            geometry.close();
            geometry.open(geometryPath + "gx", std::ios::binary);
            textures.clear();
            Trace::OnGeometry = onGeometry;
            Trace::OnVBlank = onVBlank;
            Trace::OnRender = onRender;
        }
        else if (command == "clear") { Trace::Executed.assign(1 << 24, false); Trace::Watches.clear(); shown.clear(); }
        else { fprintf(stderr, "no command %s\n", command.c_str()); return 1; }
        fflush(stdout);
    }

    fflush(stdout);
    geometry.close();
    _Exit(0);
}
