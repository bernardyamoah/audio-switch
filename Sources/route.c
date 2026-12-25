#include "route.h"
#include <mach/mach.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <string.h>

// Exact silence for this long counts as silence. Before any sound it is short, since the app may be muted for nothing.
// Later it has to outlast the pause between two songs.
static const double soon = 2, later = 5;

struct Route {
    unsigned left, right;
    float gain, step;
    bool plays;
    double rate, silent;            // silent counts frames
    _Atomic Hearing hearing;
    atomic_bool recount, ended;
    semaphore_t news;               // signalling it is one call into the kernel, which never waits
};

Route *route_new(double rate, unsigned left, unsigned right, bool plays) {
    Route *r = calloc(1, sizeof *r);
    if (!r) return NULL;
    if (semaphore_create(mach_task_self(), &r->news, SYNC_POLICY_FIFO, 0) != KERN_SUCCESS) { free(r); return NULL; }
    r->left = left;
    r->right = right;
    r->rate = rate > 0 ? rate : 48000;
    r->step = rate > 0 ? (float)(100 / rate) : 1;   // fades in over 10 ms
    r->plays = plays;
    return r;
}

void route_free(Route *r) {
    semaphore_destroy(mach_task_self(), r->news);
    free(r);
}

// the sound thread may take a while to see a recount, or not run at all
Hearing route_hearing(const Route *r) { return atomic_load(&r->recount) ? route_nothing_yet : atomic_load(&r->hearing); }
void route_recount(Route *r) { atomic_store(&r->recount, true); }

bool route_wait(Route *r) {
    kern_return_t result;
    do result = semaphore_wait(r->news); while (result == KERN_ABORTED);
    return result == KERN_SUCCESS && !atomic_load(&r->ended);
}

void route_end(Route *r) {
    atomic_store(&r->ended, true);
    semaphore_signal(r->news);
}

static void hear(Route *r, Hearing what) {
    if (atomic_load_explicit(&r->hearing, memory_order_relaxed) == what) return;
    atomic_store(&r->hearing, what);
    semaphore_signal(r->news);
}

static void listen(Route *r, const float *samples, unsigned count, unsigned frames) {
    if (atomic_load(&r->recount)) {
        r->silent = 0;
        atomic_store(&r->hearing, route_nothing_yet);
        atomic_store(&r->recount, false);               // last, so nobody sees the old hearing
    }
    for (unsigned i = 0; i < count; i++) {
        if (samples[i] != 0) { r->silent = 0; return hear(r, route_sound); }
    }
    r->silent += frames;
    double limit = atomic_load_explicit(&r->hearing, memory_order_relaxed) == route_sound ? later : soon;
    if (r->silent >= limit * r->rate) hear(r, route_silence);
}

OSStatus route_play(AudioObjectID device, const AudioTimeStamp *now, const AudioBufferList *in, const AudioTimeStamp *inTime, AudioBufferList *out, const AudioTimeStamp *outTime, void *data) {
    Route *r = data;
    unsigned channels = 0;
    for (unsigned b = 0; b < out->mNumberBuffers; b++) {
        AudioBuffer *o = &out->mBuffers[b];
        channels += o->mNumberChannels;
        if (o->mData) memset(o->mData, 0, o->mDataByteSize);
    }
    // the tap comes after the output's own inputs, which are switched off
    const AudioBuffer *tap = in->mNumberBuffers ? &in->mBuffers[in->mNumberBuffers - 1] : NULL;
    if (!tap || !tap->mData || !tap->mNumberChannels) {
        const AudioBuffer *o = out->mBuffers;
        listen(r, NULL, 0, out->mNumberBuffers && o->mNumberChannels ? o->mDataByteSize / sizeof(float) / o->mNumberChannels : 0);
        return noErr;
    }
    const float *from = tap->mData;
    unsigned wide = tap->mNumberChannels, second = wide > 1, frames = tap->mDataByteSize / sizeof(float) / wide;

    listen(r, from, frames * wide, frames);
    if (!r->plays) return noErr;
    // an output that has lost its preferred channels still has its first two
    bool fits = r->left < channels && r->right < channels;
    unsigned first = fits ? r->left : 0, other = fits ? r->right : 1;

    float start = r->gain, gain = start;
    for (unsigned b = 0, base = 0; b < out->mNumberBuffers; base += out->mBuffers[b++].mNumberChannels) {
        AudioBuffer *o = &out->mBuffers[b];
        if (!o->mData || !o->mNumberChannels) continue;
        unsigned size = o->mNumberChannels, room = o->mDataByteSize / sizeof(float) / size;
        unsigned left = first - base, right = other - base;   // huge when the channel is in another buffer
        float *to = o->mData;
        const float *s = from;
        gain = start;
        for (unsigned f = 0; f < frames && f < room; f++, s += wide, to += size) {
            if (gain < 1) gain = gain + r->step < 1 ? gain + r->step : 1;
            if (channels == 1) { to[0] = (s[0] + s[second]) / 2 * gain; continue; }
            if (left < size) to[left] = s[0] * gain;
            if (right < size) to[right] = s[second] * gain;
        }
    }
    r->gain = gain;
    return noErr;
}
