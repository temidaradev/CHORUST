#ifndef CHORUST_FFI_H
#define CHORUST_FFI_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct ChorustEngine ChorustEngine;

typedef struct {
    int16_t* samples;
    size_t sample_count;
    uint32_t* slice_starts;
    size_t slice_start_count;
} ChorustAudioBuffer;

typedef struct {
    uint8_t* data;
    size_t len;
} ChorustBytes;

/* Lifecycle */
ChorustEngine* chorust_engine_new(void);
void chorust_engine_free(ChorustEngine* engine);

/* Presets & Input */
char* chorust_presets_json(void);
int32_t chorust_load_preset(ChorustEngine* engine, size_t preset_index);
int32_t chorust_import_file(ChorustEngine* engine, const char* file_path, char** out_err);
int32_t chorust_load_solfege(ChorustEngine* engine, const char* solfege_text, char** out_err);
char* chorust_export_solfege(const ChorustEngine* engine);

/* Interactive Soprano Melody Editing */
int32_t chorust_set_beat(ChorustEngine* engine, size_t beat_index, int32_t midi_pitch, int32_t fermata);
int32_t chorust_append_beat(ChorustEngine* engine, int32_t midi_pitch, int32_t fermata);
int32_t chorust_remove_last_beat(ChorustEngine* engine);
int32_t chorust_set_key(ChorustEngine* engine, int32_t tonic_pc, int32_t is_minor);
int32_t chorust_set_mode(ChorustEngine* engine, int32_t is_minor);
int32_t chorust_set_anacrusis(ChorustEngine* engine, int32_t anacrusis);
int32_t chorust_set_fundprog(ChorustEngine* engine, int32_t fundprog); /* 0=third, 1=fifth, 2=octave */
int32_t chorust_clear_melody(ChorustEngine* engine, int32_t is_minor);

/* Harmonize with CHORAL 6-viewpoint engine */
int32_t chorust_harmonize(
    ChorustEngine* engine,
    int32_t enable_fill_in,
    int32_t allow_modulations,
    int32_t allow_sevenths,
    int32_t allow_picardy,
    size_t solution_index,
    char** out_err
);

/* Full state + all 6 viewpoints as JSON for QML UI */
char* chorust_state_json(const ChorustEngine* engine);

/* Audio Synthesis (16-bit signed interleaved stereo PCM) */
ChorustAudioBuffer chorust_synthesize_pcm(
    const ChorustEngine* engine,
    uint32_t bpm,
    uint32_t sample_rate,
    uint8_t timbre,          /* 0=PipeOrgan, 1=Harpsichord, 2=ChoirPad */
    uint8_t voice_mask       /* bit 0=Bass, 1=Tenor, 2=Alto, 3=Soprano */
);
void chorust_audio_free(ChorustAudioBuffer buf);

/* File Exports */
ChorustBytes chorust_export_midi(const ChorustEngine* engine, uint32_t bpm);
char* chorust_export_musicxml(const ChorustEngine* engine);
ChorustBytes chorust_export_wav(
    const ChorustEngine* engine,
    uint32_t bpm,
    uint32_t sample_rate,
    uint8_t timbre,
    uint8_t voice_mask
);

/* Memory Helpers */
void chorust_string_free(char* s);
void chorust_bytes_free(ChorustBytes b);

#ifdef __cplusplus
}
#endif

#endif /* CHORUST_FFI_H */
