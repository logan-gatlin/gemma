#include <dlfcn.h>
#include <stddef.h>

#define CALLS(X) \
    X(vaAcquireBufferHandle) X(vaBeginPicture) X(vaCreateBuffer) X(vaCreateConfig) X(vaCreateContext) \
    X(vaCreateImage) X(vaCreateSurfaces) X(vaDeriveImage) X(vaDestroyBuffer) X(vaDestroyConfig) \
    X(vaDestroyContext) X(vaDestroyImage) X(vaDestroySurfaces) X(vaEndPicture) X(vaEntrypointStr) X(vaErrorStr) \
    X(vaExportSurfaceHandle) X(vaGetConfigAttributes) X(vaGetDisplayDRM) X(vaGetImage) X(vaInitialize) \
    X(vaMapBuffer) X(vaMapBuffer2) X(vaMaxNumEntrypoints) X(vaMaxNumImageFormats) X(vaMaxNumProfiles) X(vaProfileStr) \
    X(vaPutImage) X(vaQueryConfigEntrypoints) X(vaQueryConfigProfiles) X(vaQueryImageFormats) \
    X(vaQuerySurfaceAttributes) X(vaQueryVendorString) X(vaReleaseBufferHandle) X(vaRenderPicture) \
    X(vaSetDriverName) X(vaSetErrorCallback) X(vaSetInfoCallback) X(vaSyncBuffer) X(vaSyncSurface) X(vaTerminate) X(vaUnmapBuffer)

static void *absent(void) { return NULL; }

#define WAY(name) \
    __attribute__((visibility("hidden"))) void *way_##name = (void *)absent; \
    __asm__(".text\n.globl " #name "\n.hidden " #name "\n.type " #name ",@function\n" #name ":\n\tjmp *way_" #name "(%rip)\n");
CALLS(WAY)

__attribute__((constructor)) static void find(void) {
    void *parts[] = { dlopen("libva.so.2", RTLD_LAZY), dlopen("libva-drm.so.2", RTLD_LAZY) };
    if (!parts[0] || !parts[1]) return;
#define FIND(name) \
    for (int i = 0; i < 2; i++) { \
        void *found = dlsym(parts[i], #name); \
        if (found) way_##name = found; \
    }
    CALLS(FIND)
}
