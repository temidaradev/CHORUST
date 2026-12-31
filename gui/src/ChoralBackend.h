#pragma once

#include <QAudioSink>
#include <QBuffer>
#include <QByteArray>
#include <QObject>
#include <QString>
#include <QTimer>
#include <QUrl>
#include <QVariantList>
#include <QVariantMap>

#include <memory>
#include <vector>

#include "chorust_ffi.h"

class ChoralBackend : public QObject {
    Q_OBJECT

    Q_PROPERTY(QVariantList presets READ presets CONSTANT)
    Q_PROPERTY(QVariantMap state READ state NOTIFY stateChanged)
    Q_PROPERTY(int currentPreset READ currentPreset NOTIFY currentPresetChanged)
    Q_PROPERTY(int solutionIndex READ solutionIndex NOTIFY solutionIndexChanged)
    Q_PROPERTY(bool playing READ playing NOTIFY playingChanged)
    Q_PROPERTY(int activeSlice READ activeSlice NOTIFY activeSliceChanged)
    Q_PROPERTY(int selectedBeat READ selectedBeat WRITE setSelectedBeat NOTIFY selectedBeatChanged)
    Q_PROPERTY(int bpm READ bpm WRITE setBpm NOTIFY bpmChanged)
    Q_PROPERTY(int timbre READ timbre WRITE setTimbre NOTIFY timbreChanged)
    Q_PROPERTY(bool bassEnabled READ bassEnabled WRITE setBassEnabled NOTIFY voiceMaskChanged)
    Q_PROPERTY(bool tenorEnabled READ tenorEnabled WRITE setTenorEnabled NOTIFY voiceMaskChanged)
    Q_PROPERTY(bool altoEnabled READ altoEnabled WRITE setAltoEnabled NOTIFY voiceMaskChanged)
    Q_PROPERTY(bool sopranoEnabled READ sopranoEnabled WRITE setSopranoEnabled NOTIFY voiceMaskChanged)
    Q_PROPERTY(bool fillInEnabled READ fillInEnabled WRITE setFillInEnabled NOTIFY optionsChanged)
    Q_PROPERTY(bool modulationsEnabled READ modulationsEnabled WRITE setModulationsEnabled NOTIFY optionsChanged)
    Q_PROPERTY(bool seventhsEnabled READ seventhsEnabled WRITE setSeventhsEnabled NOTIFY optionsChanged)
    Q_PROPERTY(bool picardyEnabled READ picardyEnabled WRITE setPicardyEnabled NOTIFY optionsChanged)
    Q_PROPERTY(QString statusMessage READ statusMessage NOTIFY statusMessageChanged)

public:
    explicit ChoralBackend(QObject* parent = nullptr);
    ~ChoralBackend() override;

    QVariantList presets() const { return m_presets; }
    QVariantMap state() const { return m_state; }
    int currentPreset() const { return m_currentPreset; }
    int solutionIndex() const { return m_solutionIndex; }
    bool playing() const { return m_playing; }
    int activeSlice() const { return m_activeSlice; }
    int selectedBeat() const { return m_selectedBeat; }
    int bpm() const { return m_bpm; }
    int timbre() const { return m_timbre; }
    bool bassEnabled() const { return (m_voiceMask & 1) != 0; }
    bool tenorEnabled() const { return (m_voiceMask & 2) != 0; }
    bool altoEnabled() const { return (m_voiceMask & 4) != 0; }
    bool sopranoEnabled() const { return (m_voiceMask & 8) != 0; }
    bool fillInEnabled() const { return m_fillInEnabled; }
    bool modulationsEnabled() const { return m_modulationsEnabled; }
    bool seventhsEnabled() const { return m_seventhsEnabled; }
    bool picardyEnabled() const { return m_picardyEnabled; }
    QString statusMessage() const { return m_statusMessage; }

    void setSelectedBeat(int beat);
    void setBpm(int bpm);
    void setTimbre(int timbre);
    void setBassEnabled(bool on);
    void setTenorEnabled(bool on);
    void setAltoEnabled(bool on);
    void setSopranoEnabled(bool on);
    void setFillInEnabled(bool on);
    void setModulationsEnabled(bool on);
    void setSeventhsEnabled(bool on);
    void setPicardyEnabled(bool on);

    Q_INVOKABLE void loadPreset(int index);
    Q_INVOKABLE bool importFile(const QUrl& fileUrl);
    Q_INVOKABLE void harmonize();
    Q_INVOKABLE void nextSolution();
    Q_INVOKABLE void setBeatPitch(int beatIndex, int midiPitch);
    Q_INVOKABLE void toggleBeatFermata(int beatIndex);
    Q_INVOKABLE void appendBeat(int midiPitch);
    Q_INVOKABLE void removeLastBeat();
    Q_INVOKABLE void newCustomMelody(bool isMinor);
    Q_INVOKABLE void setKey(int tonicPc, bool isMinor);
    Q_INVOKABLE void setMode(bool isMinor);
    Q_INVOKABLE void setAnacrusis(bool on);
    Q_INVOKABLE void setFundProg(int idx);
    Q_INVOKABLE bool applySolfege(const QString& text);
    Q_INVOKABLE QString exportSolfegeText() const;

    Q_INVOKABLE void togglePlay();
    Q_INVOKABLE void play();
    Q_INVOKABLE void stop();

    Q_INVOKABLE bool exportMidi(const QUrl& fileUrl);
    Q_INVOKABLE bool exportMusicXml(const QUrl& fileUrl);
    Q_INVOKABLE bool exportWav(const QUrl& fileUrl);

signals:
    void stateChanged();
    void currentPresetChanged();
    void solutionIndexChanged();
    void playingChanged();
    void activeSliceChanged();
    void selectedBeatChanged();
    void bpmChanged();
    void timbreChanged();
    void voiceMaskChanged();
    void optionsChanged();
    void statusMessageChanged();

private slots:
    void updatePlayhead();

private:
    void refreshState();
    void setStatus(const QString& msg);
    QString urlToLocalPath(const QUrl& url) const;

    ChorustEngine* m_engine = nullptr;
    QVariantList m_presets;
    QVariantMap m_state;
    int m_currentPreset = 0;
    int m_solutionIndex = 0;
    int m_selectedBeat = 0;

    bool m_playing = false;
    int m_activeSlice = -1;
    int m_bpm = 82;
    int m_timbre = 0;
    uint8_t m_voiceMask = 0x0F;

    bool m_fillInEnabled = true;
    bool m_modulationsEnabled = true;
    bool m_seventhsEnabled = true;
    bool m_picardyEnabled = true;

    QString m_statusMessage;

    std::unique_ptr<QAudioSink> m_audioSink;
    std::unique_ptr<QBuffer> m_audioBuffer;
    QByteArray m_pcmData;
    std::vector<uint32_t> m_sliceStarts;
    QTimer m_playTimer;
    static constexpr uint32_t kSampleRate = 44100;
};
