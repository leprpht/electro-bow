#ifndef ELECTROBOW_GRANULAR_H
#define ELECTROBOW_GRANULAR_H

#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

typedef struct EbGranular EbGranular;
typedef struct EbSample EbSample;

enum { EB_GRANULAR_PARAM_COUNT = 25 };

typedef struct EbGranularParam {
    const char* id;
    const char* name;
    const char* unit;
    float minimum, maximum, initial, skew;
} EbGranularParam;

/* Static UTF-8 strings. Indices: 8 performance parameters, Freeze, 8 parameters per slot. */
const EbGranularParam* eb_granular_parameter(int32_t index);

/* Allocate and decode on a worker. Samples must have 1 or 2 channels. All frames
   in each channel must be initialized before publication. A channel pointer is
   exclusive to its owner and must never be used after publishing the sample. */
EbSample* eb_sample_create(double source_rate, uint64_t frames, int32_t channels);
float* eb_sample_channel(EbSample*, int32_t channel);
void eb_sample_destroy(EbSample*);

/* Serialize all calls on a given engine. Create/destroy/prepare off the audio
   thread. Prepare and reset retain sample ownership and a captured Freeze. */
EbGranular* eb_granular_create(double host_rate);
int32_t eb_granular_prepare(EbGranular*, double host_rate);
void eb_granular_reset(EbGranular*);
void eb_granular_destroy(EbGranular*);

/* Real-time-safe ownership exchange. Slot 0/1 takes exclusive ownership of next
   (NULL clears it); return the old allocation to a worker for reclamation.
   An invalid handle or slot returns next unchanged. Never pass an already-owned
   sample. Engine destruction reclaims any samples still installed. */
EbSample* eb_granular_swap_sample(EbGranular*, int32_t slot, EbSample* next);

/* In-place, disjoint channels, 1 or 2, each writable for frames floats. Supply
   25 finite physical parameter values in descriptor order. Length zero permits
   NULL channels. No fixed block-size limit. Invalid arguments return zero. */
int32_t eb_granular_process(EbGranular*, float* const* in_out, int32_t channels, int32_t frames,
                            const float* values);

/* Normalized center of the last launched grain, or -1 before the first launch. */
float eb_granular_read_center(const EbGranular*, int32_t slot);

/* 3 normalized floats: generation strength, region A, region B. set stages a
   context for the next processing call with Freeze on. Grain ages regenerate.
   Get returns 1 only when a valid frozen context is available. */
/* A preset without captured context takes fresh anchors from its own positions. */
void eb_granular_clear_freeze(EbGranular*);
int32_t eb_granular_get_freeze(const EbGranular*, float context[3]);
int32_t eb_granular_set_freeze(EbGranular*, const float context[3]);

#ifdef __cplusplus
}
#endif
#endif
