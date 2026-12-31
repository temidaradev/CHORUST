#include "ChoralBackend.h"

#include <QAudioDevice>
#include <QAudioFormat>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMediaDevices>

#include <algorithm>
#include <cstring>

ChoralBackend::ChoralBackend(QObject* parent)
    : QObject(parent) {
    m_engine = chorust_engine_new();

    // Load presets list from Rust
    char* presetsJson = chorust_presets_json();
    if (presetsJson) {
        const auto doc = QJsonDocument::fromJson(QByteArray(presetsJson));
        m_presets = doc.array().toVariantList();
        chorust_string_free(presetsJson);
    }

    m_playTimer.setInterval(25);
    connect(&m_playTimer, &QTimer::timeout, this, &ChoralBackend::updatePlayhead);

    refreshState();
    setStatus("Loaded Bach chorale preset and harmonized via CHORAL (6 viewpoints).");
}

ChoralBackend::~ChoralBackend() {
    stop();
    if (m_engine) {
        chorust_engine_free(m_engine);
        m_engine = nullptr;
    }
}

void ChoralBackend::refreshState() {
    if (!m_engine) return;
    char* raw = chorust_state_json(m_engine);
    if (!raw) return;
    const auto doc = QJsonDocument::fromJson(QByteArray(raw));
    chorust_string_free(raw);
    m_state = doc.object().toVariantMap();

    const int beatCount = m_state.value("inputBeats").toList().size();
    if (m_selectedBeat >= beatCount) {
        m_selectedBeat = std::max(0, beatCount - 1);
        emit selectedBeatChanged();
    }
    emit stateChanged();
}

void ChoralBackend::setStatus(const QString& msg) {
    if (m_statusMessage != msg) {
        m_statusMessage = msg;
        emit statusMessageChanged();
    }
}

void ChoralBackend::setSelectedBeat(int beat) {
    if (m_selectedBeat != beat) {
        m_selectedBeat = beat;
        emit selectedBeatChanged();
    }
}

void ChoralBackend::setBpm(int bpm) {
    bpm = std::clamp(bpm, 40, 200);
    if (m_bpm != bpm) {
        m_bpm = bpm;
        emit bpmChanged();
    }
}

void ChoralBackend::setTimbre(int timbre) {
    timbre = std::clamp(timbre, 0, 2);
    if (m_timbre != timbre) {
        m_timbre = timbre;
        emit timbreChanged();
    }
}

void ChoralBackend::setBassEnabled(bool on) {
    uint8_t next = on ? (m_voiceMask | 1) : (m_voiceMask & ~1);
    if (next != m_voiceMask) {
        m_voiceMask = next;
        emit voiceMaskChanged();
    }
}

void ChoralBackend::setTenorEnabled(bool on) {
    uint8_t next = on ? (m_voiceMask | 2) : (m_voiceMask & ~2);
    if (next != m_voiceMask) {
        m_voiceMask = next;
        emit voiceMaskChanged();
    }
}

void ChoralBackend::setAltoEnabled(bool on) {
    uint8_t next = on ? (m_voiceMask | 4) : (m_voiceMask & ~4);
    if (next != m_voiceMask) {
        m_voiceMask = next;
        emit voiceMaskChanged();
    }
}

void ChoralBackend::setSopranoEnabled(bool on) {
    uint8_t next = on ? (m_voiceMask | 8) : (m_voiceMask & ~8);
    if (next != m_voiceMask) {
        m_voiceMask = next;
        emit voiceMaskChanged();
    }
}

void ChoralBackend::setFillInEnabled(bool on) {
    if (m_fillInEnabled != on) {
        m_fillInEnabled = on;
        emit optionsChanged();
        harmonize();
    }
}

void ChoralBackend::setModulationsEnabled(bool on) {
    if (m_modulationsEnabled != on) {
        m_modulationsEnabled = on;
        emit optionsChanged();
        harmonize();
    }
}

void ChoralBackend::setSeventhsEnabled(bool on) {
    if (m_seventhsEnabled != on) {
        m_seventhsEnabled = on;
        emit optionsChanged();
        harmonize();
    }
}

void ChoralBackend::setPicardyEnabled(bool on) {
    if (m_picardyEnabled != on) {
        m_picardyEnabled = on;
        emit optionsChanged();
        harmonize();
    }
}

void ChoralBackend::loadPreset(int index) {
    stop();
    if (chorust_load_preset(m_engine, static_cast<size_t>(index)) == 0) {
        m_currentPreset = index;
        m_solutionIndex = 0;
        m_selectedBeat = 0;
        emit currentPresetChanged();
        emit solutionIndexChanged();
        emit selectedBeatChanged();
        harmonize();
        const int bpm = m_state.value("bpm").toInt();
        if (bpm >= 40 && bpm <= 200) setBpm(bpm);
    }
}

bool ChoralBackend::importFile(const QUrl& fileUrl) {
    stop();
    const QString path = urlToLocalPath(fileUrl);
    const QByteArray utf8 = path.toUtf8();
    char* err = nullptr;
    const int32_t rc = chorust_import_file(m_engine, utf8.constData(), &err);
    if (rc != 0) {
        const QString msg = err ? QString::fromUtf8(err) : QString("Import failed");
        if (err) chorust_string_free(err);
        setStatus("Import error: " + msg);
        return false;
    }
    m_solutionIndex = 0;
    m_selectedBeat = 0;
    emit solutionIndexChanged();
    emit selectedBeatChanged();
    harmonize();
    const int detectedBpm = m_state.value("bpm").toInt();
    if (detectedBpm >= 40 && detectedBpm <= 200) {
        setBpm(detectedBpm);
    }
    return true;
}

void ChoralBackend::nextSolution() {
    m_solutionIndex = (m_solutionIndex + 1) % 12;
    emit solutionIndexChanged();
    harmonize();
}

void ChoralBackend::harmonize() {
    stop();
    char* err = nullptr;
    const int32_t rc = chorust_harmonize(
        m_engine,
        m_fillInEnabled ? 1 : 0,
        m_modulationsEnabled ? 1 : 0,
        m_seventhsEnabled ? 1 : 0,
        m_picardyEnabled ? 1 : 0,
        static_cast<size_t>(m_solutionIndex),
        &err
    );
    refreshState();
    if (rc == 0) {
        const auto stats = m_state.value("stats").toMap();
        const double ms = m_state.value("elapsedMs").toDouble();
        setStatus(QString("Harmonized in %1 ms — %2 nodes, %3 backtracks, %4 passing, %5 suspensions")
                      .arg(ms, 0, 'f', 1)
                      .arg(stats.value("nodesExplored").toInt())
                      .arg(stats.value("backtracks").toInt())
                      .arg(stats.value("passingNotes").toInt())
                      .arg(stats.value("suspensions").toInt()));
    } else {
        const QString msg = err ? QString::fromUtf8(err) : QString("Harmonization failed");
        if (err) chorust_string_free(err);
        setStatus("Error: " + msg);
    }
}

void ChoralBackend::setBeatPitch(int beatIndex, int midiPitch) {
    if (beatIndex < 0) return;
    if (chorust_set_beat(m_engine, static_cast<size_t>(beatIndex), midiPitch, -1) == 0) {
        m_selectedBeat = beatIndex;
        emit selectedBeatChanged();
        harmonize();
    }
}

void ChoralBackend::toggleBeatFermata(int beatIndex) {
    const auto beats = m_state.value("inputBeats").toList();
    if (beatIndex < 0 || beatIndex >= beats.size()) return;
    const auto b = beats[beatIndex].toMap();
    const bool nextFerm = !b.value("fermata").toBool();
    if (chorust_set_beat(m_engine, static_cast<size_t>(beatIndex), b.value("midi").toInt(), nextFerm ? 1 : 0) == 0) {
        harmonize();
    }
}

void ChoralBackend::appendBeat(int midiPitch) {
    if (chorust_append_beat(m_engine, midiPitch, 1) == 0) {
        harmonize();
    }
}

void ChoralBackend::removeLastBeat() {
    if (chorust_remove_last_beat(m_engine) == 0) {
        harmonize();
    }
}

void ChoralBackend::newCustomMelody(bool isMinor) {
    stop();
    if (chorust_clear_melody(m_engine, isMinor ? 1 : 0) == 0) {
        m_selectedBeat = 0;
        emit selectedBeatChanged();
        harmonize();
    }
}

void ChoralBackend::setKey(int tonicPc, bool isMinor) {
    if (chorust_set_key(m_engine, tonicPc, isMinor ? 1 : 0) == 0) {
        m_solutionIndex = 0;
        emit solutionIndexChanged();
        harmonize();
    }
}

void ChoralBackend::setMode(bool isMinor) {
    const int pc = m_state.value("tonicPc").toInt();
    setKey(pc, isMinor);
}

void ChoralBackend::setAnacrusis(bool on) {
    if (chorust_set_anacrusis(m_engine, on ? 1 : 0) == 0) {
        harmonize();
    }
}

void ChoralBackend::setFundProg(int idx) {
    if (chorust_set_fundprog(m_engine, idx) == 0) {
        harmonize();
    }
}

bool ChoralBackend::applySolfege(const QString& text) {
    stop();
    const QByteArray utf8 = text.toUtf8();
    char* err = nullptr;
    const int32_t rc = chorust_load_solfege(m_engine, utf8.constData(), &err);
    if (rc != 0) {
        const QString msg = err ? QString::fromUtf8(err) : QString("Invalid CHORAL solfege syntax");
        if (err) chorust_string_free(err);
        setStatus("Solfège parse error: " + msg);
        return false;
    }
    m_selectedBeat = 0;
    emit selectedBeatChanged();
    harmonize();
    return true;
}

QString ChoralBackend::exportSolfegeText() const {
    if (!m_engine) return {};
    char* s = chorust_export_solfege(m_engine);
    if (!s) return {};
    const QString out = QString::fromUtf8(s);
    chorust_string_free(s);
    return out;
}

void ChoralBackend::togglePlay() {
    if (m_playing) {
        stop();
    } else {
        play();
    }
}

void ChoralBackend::play() {
    stop();
    if (!m_state.value("harmonized").toBool()) {
        setStatus("Harmonize a melody first before playing.");
        return;
    }

    ChorustAudioBuffer buf = chorust_synthesize_pcm(
        m_engine,
        static_cast<uint32_t>(m_bpm),
        kSampleRate,
        static_cast<uint8_t>(m_timbre),
        m_voiceMask
    );
    if (!buf.samples || buf.sample_count == 0) {
        chorust_audio_free(buf);
        setStatus("No audio generated.");
        return;
    }

    m_pcmData.resize(static_cast<qsizetype>(buf.sample_count * sizeof(int16_t)));
    std::memcpy(m_pcmData.data(), buf.samples, buf.sample_count * sizeof(int16_t));
    m_sliceStarts.assign(buf.slice_starts, buf.slice_starts + buf.slice_start_count);
    chorust_audio_free(buf);

    QAudioFormat format;
    format.setSampleRate(static_cast<int>(kSampleRate));
    format.setChannelCount(2);
    format.setChannelConfig(QAudioFormat::ChannelConfigStereo);
    format.setSampleFormat(QAudioFormat::Int16);

    const QAudioDevice dev = QMediaDevices::defaultAudioOutput();
    if (dev.isNull()) {
        setStatus("No audio output device available.");
        return;
    }

    m_audioBuffer = std::make_unique<QBuffer>(&m_pcmData);
    m_audioBuffer->open(QIODevice::ReadOnly);

    m_audioSink = std::make_unique<QAudioSink>(dev, format);
    QAudioSink* sinkPtr = m_audioSink.get();
    connect(
        sinkPtr,
        &QAudioSink::stateChanged,
        this,
        [this, sinkPtr](QAudio::State st) {
            if (m_audioSink.get() != sinkPtr) return;
            if (st == QAudio::IdleState || st == QAudio::StoppedState) {
                if (m_playing) {
                    stop();
                }
            }
        },
        Qt::QueuedConnection
    );

    m_playing = true;
    m_activeSlice = 0;
    emit playingChanged();
    emit activeSliceChanged();

    m_audioSink->start(m_audioBuffer.get());
    m_playTimer.start();
    setStatus("Playing harmonized chorale…");
}

void ChoralBackend::stop() {
    m_playTimer.stop();
    const bool wasPlaying = m_playing;
    m_playing = false;

    if (m_audioSink) {
        m_audioSink->disconnect(this);
        m_audioSink->stop();
        m_audioSink.reset();
    }
    if (m_audioBuffer) {
        m_audioBuffer->close();
        m_audioBuffer.reset();
    }
    if (wasPlaying) {
        emit playingChanged();
    }
    if (m_activeSlice != -1) {
        m_activeSlice = -1;
        emit activeSliceChanged();
    }
}

void ChoralBackend::updatePlayhead() {
    if (!m_playing || !m_audioSink || m_sliceStarts.empty()) return;
    const qint64 elapsedUs = m_audioSink->processedUSecs();
    const uint64_t samplePos = static_cast<uint64_t>((elapsedUs * kSampleRate) / 1000000ULL);

    auto it = std::upper_bound(m_sliceStarts.begin(), m_sliceStarts.end(), static_cast<uint32_t>(samplePos));
    int sliceIdx = static_cast<int>(std::distance(m_sliceStarts.begin(), it)) - 1;
    const int maxSlice = static_cast<int>(m_sliceStarts.size()) - 2;
    if (sliceIdx < 0) sliceIdx = 0;
    if (sliceIdx > maxSlice) sliceIdx = maxSlice;

    if (sliceIdx != m_activeSlice) {
        m_activeSlice = sliceIdx;
        emit activeSliceChanged();
    }
}

QString ChoralBackend::urlToLocalPath(const QUrl& url) const {
    return url.isLocalFile() ? url.toLocalFile() : url.toString();
}

bool ChoralBackend::exportMidi(const QUrl& fileUrl) {
    const QString path = urlToLocalPath(fileUrl);
    ChorustBytes bytes = chorust_export_midi(m_engine, static_cast<uint32_t>(m_bpm));
    if (!bytes.data || bytes.len == 0) {
        chorust_bytes_free(bytes);
        setStatus("Nothing to export to MIDI.");
        return false;
    }
    QFile f(path);
    const bool ok = f.open(QIODevice::WriteOnly) &&
                    f.write(reinterpret_cast<const char*>(bytes.data), static_cast<qint64>(bytes.len)) ==
                        static_cast<qint64>(bytes.len);
    chorust_bytes_free(bytes);
    setStatus(ok ? ("Exported MIDI: " + path) : ("Failed to write MIDI: " + path));
    return ok;
}

bool ChoralBackend::exportMusicXml(const QUrl& fileUrl) {
    const QString path = urlToLocalPath(fileUrl);
    char* xml = chorust_export_musicxml(m_engine);
    if (!xml || std::strlen(xml) == 0) {
        if (xml) chorust_string_free(xml);
        setStatus("Nothing to export to MusicXML.");
        return false;
    }
    QFile f(path);
    const QByteArray data(xml);
    chorust_string_free(xml);
    const bool ok = f.open(QIODevice::WriteOnly) && f.write(data) == data.size();
    setStatus(ok ? ("Exported MusicXML: " + path) : ("Failed to write MusicXML: " + path));
    return ok;
}

bool ChoralBackend::exportWav(const QUrl& fileUrl) {
    const QString path = urlToLocalPath(fileUrl);
    ChorustBytes bytes = chorust_export_wav(
        m_engine,
        static_cast<uint32_t>(m_bpm),
        kSampleRate,
        static_cast<uint8_t>(m_timbre),
        m_voiceMask
    );
    if (!bytes.data || bytes.len == 0) {
        chorust_bytes_free(bytes);
        setStatus("Nothing to export to WAV.");
        return false;
    }
    QFile f(path);
    const bool ok = f.open(QIODevice::WriteOnly) &&
                    f.write(reinterpret_cast<const char*>(bytes.data), static_cast<qint64>(bytes.len)) ==
                        static_cast<qint64>(bytes.len);
    chorust_bytes_free(bytes);
    setStatus(ok ? ("Exported WAV: " + path) : ("Failed to write WAV: " + path));
    return ok;
}
