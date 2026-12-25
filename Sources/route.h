// The part of an app's route that runs on the sound thread. In C, because nothing here may allocate or lock.
#pragma once
#include <CoreAudio/CoreAudio.h>
#include <stdbool.h>

typedef struct Route Route;

/// Plays on the output's channels `left` and `right`. With `plays` false it only listens, and gives the output silence.
Route *_Nullable route_new(double rate, unsigned left, unsigned right, bool plays);
void route_free(Route *_Nonnull);

/// What arrives now. Without the permission, macOS delivers only exact silence.
typedef enum { route_nothing_yet, route_sound, route_silence } Hearing;
Hearing route_hearing(const Route *_Nonnull);
/// Counts the silence from the start again.
void route_recount(Route *_Nonnull);
/// Sleeps until the hearing changes. False once the route has ended.
bool route_wait(Route *_Nonnull);
void route_end(Route *_Nonnull);

/// An AudioDeviceIOProc whose client data is the Route.
OSStatus route_play(AudioObjectID, const AudioTimeStamp *_Nonnull, const AudioBufferList *_Nonnull, const AudioTimeStamp *_Nonnull, AudioBufferList *_Nonnull, const AudioTimeStamp *_Nonnull, void *_Nullable);
