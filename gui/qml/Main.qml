import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts

ApplicationWindow {
    id: win
    visible: true
    width: 1360; height: 830
    minimumWidth: 1020; minimumHeight: 640
    title: "CHORUST — CHORAL Expert System (K. Ebcioğlu, 1986–1988)"
    color: th.windowBg

    property bool staffMode: true
    property bool showSchenker: true
    property bool showOrnaments: true

    Theme { id: th }

    Shortcut { sequence: "Space"; onActivated: backend.togglePlay() }
    Shortcut { sequence: "Ctrl+H"; onActivated: backend.harmonize() }
    Shortcut { sequence: "Ctrl+O"; onActivated: importDialog.open() }
    Shortcut { sequence: "Left"; onActivated: if (backend.selectedBeat > 0) backend.selectedBeat -= 1 }
    Shortcut { sequence: "Right"; onActivated: { let n = backend.state.inputBeats ? backend.state.inputBeats.length : 0; if (backend.selectedBeat + 1 < n) backend.selectedBeat += 1 } }

    function curBeat() { return (backend.playing && backend.activeSlice >= 0) ? Math.floor(backend.activeSlice / 2) : backend.selectedBeat }
    function curChord() { let s = backend.state.skeleton; let b = curBeat(); return (s && b >= 0 && b < s.length) ? s[b].roman : "---" }
    function pad2(v) { return v < 10 ? ("0" + v) : ("" + v) }

    FileDialog {
        id: importDialog
        title: "Import Audio / MIDI / BSL Melody"
        fileMode: FileDialog.OpenFile
        nameFilters: [
            "All Supported (*.flac *.mp3 *.wav *.ogg *.m4a *.opus *.mid *.midi *.bsl *.txt)",
            "Audio Files (*.flac *.mp3 *.wav *.ogg *.m4a *.opus)",
            "MIDI Files (*.mid *.midi)",
            "CHORAL BSL Solfège (*.bsl *.txt)"
        ]
        onAccepted: backend.importFile(selectedFile)
    }
    FileDialog { id: midiDialog; title: "Export MIDI"; fileMode: FileDialog.SaveFile; nameFilters: ["MIDI (*.mid)"]; defaultSuffix: "mid"; onAccepted: backend.exportMidi(selectedFile) }
    FileDialog { id: xmlDialog; title: "Export MusicXML"; fileMode: FileDialog.SaveFile; nameFilters: ["MusicXML (*.musicxml)"]; defaultSuffix: "musicxml"; onAccepted: backend.exportMusicXml(selectedFile) }
    FileDialog { id: wavDialog; title: "Export Stereo WAV"; fileMode: FileDialog.SaveFile; nameFilters: ["WAV (*.wav)"]; defaultSuffix: "wav"; onAccepted: backend.exportWav(selectedFile) }

    SolfegeDialog { id: solfegeDialog; theme: th }

    Dialog {
        id: aboutDialog
        modal: true; width: 490; anchors.centerIn: parent; padding: 0
        background: Rectangle { color: th.windowBg; border.color: th.bevelDeep }
        contentItem: ColumnLayout {
            spacing: 0
            Rectangle {
                Layout.fillWidth: true; height: 24
                gradient: Gradient { GradientStop { position: 0; color: th.titleTop } GradientStop { position: 1; color: th.titleBot } }
                Text { anchors { verticalCenter: parent.verticalCenter; left: parent.left; leftMargin: 8 } text: "About CHORUST — CHORAL (Dr. Kemal Ebcioğlu)"; color: "#ffffff"; font { family: "sans-serif"; pixelSize: 11; bold: true } }
            }
            ColumnLayout {
                Layout.fillWidth: true; Layout.margins: 12; spacing: 8
                Text { Layout.fillWidth: true; text: "CHORUST — Clean-Room Implementation of CHORAL"; color: th.textPrimary; font { family: "serif"; pixelSize: 15; bold: true } }
                Text {
                    Layout.fillWidth: true; wrapMode: Text.WordWrap; color: th.textPrimary; font { family: "sans-serif"; pixelSize: 11 }
                    text: "Based on Dr. Kemal Ebcioğlu's CHORAL expert system (SUNY Buffalo, 1986; IBM T.J. Watson Research Center, 1987–1990). Implements all 6 interlocking viewpoints, 10 Bachian clichés, RC 12628 §1.1.6–§2.2 rules, 24-key transposition, and universal FLAC/MP3/WAV/MIDI/BSL import."
                }
                Rectangle {
                    Layout.fillWidth: true; implicitHeight: refT.implicitHeight + 12; color: th.inputBg; border.color: th.inputBorder
                    Text {
                        id: refT; anchors { fill: parent; margins: 6 } wrapMode: Text.WordWrap; color: th.textPrimary; font { family: "monospace"; pixelSize: 10 }
                        text: "Papers (included in papers/):\n• RC 12628 (IBM Research Report, 328 pp., 1987)\n• Computer Music Journal, Vol. 12 No. 3 (1988)\n• Journal of Logic Programming, Vol. 8 No. 2 (1990)"
                    }
                }
                RowLayout { Item { Layout.fillWidth: true } ClassicButton { theme: th; text: "OK"; primary: true; minWidth: 70; onClicked: aboutDialog.close() } }
            }
        }
    }

    menuBar: MenuBar {
        background: Rectangle {
            gradient: Gradient { GradientStop { position: 0; color: th.toolbarTop } GradientStop { position: 1; color: th.toolbarMid } }
            Rectangle { anchors { bottom: parent.bottom; left: parent.left; right: parent.right } height: 1; color: th.bevelLo }
        }
        delegate: MenuBarItem {
            id: mbi
            contentItem: Text { text: mbi.text; color: mbi.highlighted ? "#ffffff" : th.textPrimary; font { family: "sans-serif"; pixelSize: 11 } verticalAlignment: Text.AlignVCenter }
            background: Rectangle { color: mbi.highlighted ? th.selectBg : "transparent" }
        }
        Menu {
            title: "File"
            MenuItem { text: "Import Audio / MIDI / BSL… (Ctrl+O)"; onTriggered: importDialog.open() }
            MenuItem { text: "Edit BSL Solfège…"; onTriggered: solfegeDialog.openWithCurrent() }
            MenuSeparator {}
            MenuItem { text: "New Melody (C major)"; onTriggered: backend.newCustomMelody(false) }
            MenuItem { text: "New Melody (A minor)"; onTriggered: backend.newCustomMelody(true) }
            MenuSeparator {}
            MenuItem { text: "Export MIDI (.mid)…"; onTriggered: midiDialog.open() }
            MenuItem { text: "Export MusicXML…"; onTriggered: xmlDialog.open() }
            MenuItem { text: "Export Stereo WAV…"; onTriggered: wavDialog.open() }
            MenuSeparator {}
            MenuItem { text: "Quit"; onTriggered: Qt.quit() }
        }
        Menu {
            title: "Chorale"
            MenuItem { text: "Harmonize (Ctrl+H)"; onTriggered: backend.harmonize() }
            MenuItem { text: "Next Alternative Solution"; onTriggered: backend.nextSolution() }
            MenuItem { text: "Play / Stop (Space)"; onTriggered: backend.togglePlay() }
            MenuSeparator {}
            MenuItem { text: "Append Beat"; onTriggered: backend.appendBeat(backend.state.isMinor ? 69 : 72) }
            MenuItem { text: "Remove Last Beat"; onTriggered: backend.removeLastBeat() }
        }
        Menu {
            title: "View"
            MenuItem { text: "Grand Staff"; onTriggered: win.staffMode = true }
            MenuItem { text: "Matrix Roll"; onTriggered: win.staffMode = false }
            MenuItem { text: th.darkPaper ? "Parchment Paper" : "Dark Slate Paper"; onTriggered: th.darkPaper = !th.darkPaper }
            MenuItem { text: "Toggle Schenkerian Slurs"; onTriggered: win.showSchenker = !win.showSchenker }
        }
        Menu {
            title: "Help"
            MenuItem { text: "About CHORAL (Dr. Kemal Ebcioğlu)…"; onTriggered: aboutDialog.open() }
        }
    }

    header: Rectangle {
        height: 74
        gradient: Gradient {
            GradientStop { position: 0.0; color: th.toolbarTop }
            GradientStop { position: 0.5; color: th.toolbarMid }
            GradientStop { position: 1.0; color: th.toolbarBot }
        }
        Rectangle { anchors { top: parent.top; left: parent.left; right: parent.right } height: 1; color: th.bevelHi; opacity: 0.6 }
        Rectangle { anchors { bottom: parent.bottom; left: parent.left; right: parent.right } height: 1; color: th.bevelLo }

        ColumnLayout {
            anchors { fill: parent; leftMargin: 8; rightMargin: 8; topMargin: 5; bottomMargin: 5 }
            spacing: 5

            RowLayout {
                Layout.fillWidth: true; spacing: 5

                ClassicButton { theme: th; text: "Import…"; bold: true; minWidth: 66; onClicked: importDialog.open() }

                ComboBox {
                    id: presetCombo
                    Layout.preferredWidth: 250; Layout.preferredHeight: 24
                    model: { let a = []; for (let i = 0; i < backend.presets.length; ++i) a.push(backend.presets[i].title); return a }
                    currentIndex: backend.currentPreset
                    onActivated: (i) => backend.loadPreset(i)
                    background: Rectangle { color: th.inputBg; border.color: th.inputBorder; radius: 2 }
                    contentItem: Text { leftPadding: 6; rightPadding: 18; text: presetCombo.displayText; color: th.textPrimary; font { family: "sans-serif"; pixelSize: 11 } verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight }
                }

                ClassicButton { theme: th; text: "Harmonize"; primary: true; minWidth: 78; onClicked: backend.harmonize() }
                ClassicButton { theme: th; text: "Alt #" + (backend.solutionIndex + 1); minWidth: 50; onClicked: backend.nextSolution() }

                Rectangle { width: 1; height: 20; color: th.bevelLo }

                ClassicButton { theme: th; text: backend.playing ? "■ Stop" : "▶ Play"; checkable: true; checked: backend.playing; bold: true; minWidth: 64; onClicked: backend.togglePlay() }

                // Recessed LCD Transport Display
                Rectangle {
                    Layout.preferredWidth: 230; Layout.preferredHeight: 25; radius: 2
                    color: th.lcdBg; border.color: th.bevelDeep
                    RowLayout {
                        anchors { fill: parent; leftMargin: 8; rightMargin: 8 } spacing: 6
                        Text { property int nB: backend.state.inputBeats ? backend.state.inputBeats.length : 0; text: "B " + win.pad2(win.curBeat() + 1) + "/" + win.pad2(nB); color: th.lcdText; font { family: "monospace"; pixelSize: 11; bold: true } }
                        Text { text: "|"; color: th.lcdDim; font { family: "monospace"; pixelSize: 11 } }
                        Text { text: win.curChord(); color: th.lcdText; font { family: "monospace"; pixelSize: 11; bold: true } Layout.fillWidth: true; elide: Text.ElideRight }
                        Text { text: backend.bpm + " BPM"; color: th.lcdDim; font { family: "monospace"; pixelSize: 10 } }
                    }
                }

                SpinBox {
                    from: 40; to: 160; stepSize: 2; value: backend.bpm; editable: true
                    Layout.preferredHeight: 24; Layout.preferredWidth: 72
                    onValueModified: backend.bpm = value
                    background: Rectangle { color: th.inputBg; border.color: th.inputBorder; radius: 2 }
                    contentItem: TextInput { text: parent.textFromValue(parent.value, parent.locale); color: th.textPrimary; font { family: "monospace"; pixelSize: 11 } horizontalAlignment: Qt.AlignHCenter; verticalAlignment: Qt.AlignVCenter }
                }

                ComboBox {
                    id: timbreCombo
                    Layout.preferredWidth: 102; Layout.preferredHeight: 24
                    model: ["Pipe Organ", "Harpsichord", "Choir Pad"]
                    currentIndex: backend.timbre
                    onActivated: (i) => backend.timbre = i
                    background: Rectangle { color: th.inputBg; border.color: th.inputBorder; radius: 2 }
                    contentItem: Text { leftPadding: 6; text: timbreCombo.displayText; color: th.textPrimary; font { family: "sans-serif"; pixelSize: 11 } verticalAlignment: Text.AlignVCenter }
                }

                Item { Layout.fillWidth: true }

                ClassicButton { theme: th; text: "BSL…"; minWidth: 46; onClicked: solfegeDialog.openWithCurrent() }
                ClassicButton { theme: th; text: "MIDI"; minWidth: 44; onClicked: midiDialog.open() }
                ClassicButton { theme: th; text: "XML"; minWidth: 40; onClicked: xmlDialog.open() }
                ClassicButton { theme: th; text: "WAV"; minWidth: 44; onClicked: wavDialog.open() }
                ClassicButton { theme: th; text: "About"; minWidth: 48; onClicked: aboutDialog.open() }
            }

            RowLayout {
                Layout.fillWidth: true; spacing: 6

                ClassicButton { theme: th; text: "Grand Staff"; checkable: true; checked: win.staffMode; minWidth: 74; onClicked: win.staffMode = true }
                ClassicButton { theme: th; text: "Matrix Roll"; checkable: true; checked: !win.staffMode; minWidth: 70; onClicked: win.staffMode = false }
                ClassicButton { theme: th; text: th.darkPaper ? "Parchment" : "Dark Paper"; minWidth: 72; onClicked: th.darkPaper = !th.darkPaper }

                Rectangle { width: 1; height: 18; color: th.bevelLo }

                // 24-Key Tonic + Mode Selector
                Text { text: "Key:"; color: th.textMuted; font { family: "sans-serif"; pixelSize: 11 } }
                ComboBox {
                    id: tonicCombo
                    Layout.preferredWidth: 56; Layout.preferredHeight: 22
                    model: ["C", "C#/Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"]
                    currentIndex: backend.state.tonicPc !== undefined ? backend.state.tonicPc : 0
                    onActivated: (pc) => backend.setKey(pc, backend.state.isMinor === true)
                    background: Rectangle { color: th.inputBg; border.color: th.inputBorder; radius: 2 }
                    contentItem: Text { leftPadding: 6; text: tonicCombo.displayText; color: th.textPrimary; font { family: "monospace"; pixelSize: 11 } verticalAlignment: Text.AlignVCenter }
                }
                ClassicButton { theme: th; text: "Maj"; checkable: true; checked: backend.state.isMinor !== true; minWidth: 36; onClicked: backend.setMode(false) }
                ClassicButton { theme: th; text: "Min"; checkable: true; checked: backend.state.isMinor === true; minWidth: 36; onClicked: backend.setMode(true) }

                Rectangle { width: 1; height: 18; color: th.bevelLo }

                ClassicCheckBox { theme: th; text: "Fill-In"; checked: backend.fillInEnabled; onToggled: backend.fillInEnabled = !backend.fillInEnabled }
                ClassicCheckBox { theme: th; text: "Mod"; checked: backend.modulationsEnabled; onToggled: backend.modulationsEnabled = !backend.modulationsEnabled }
                ClassicCheckBox { theme: th; text: "7ths"; checked: backend.seventhsEnabled; onToggled: backend.seventhsEnabled = !backend.seventhsEnabled }
                ClassicCheckBox { theme: th; text: "Picardy"; checked: backend.picardyEnabled; onToggled: backend.picardyEnabled = !backend.picardyEnabled }
                ClassicCheckBox { theme: th; text: "Schenker"; checked: win.showSchenker; onToggled: win.showSchenker = !win.showSchenker }

                Rectangle { width: 1; height: 18; color: th.bevelLo }

                ClassicCheckBox { theme: th; text: "S"; swatch: th.voiceColors[3]; checked: backend.sopranoEnabled; onToggled: backend.sopranoEnabled = !backend.sopranoEnabled }
                ClassicCheckBox { theme: th; text: "A"; swatch: th.voiceColors[2]; checked: backend.altoEnabled; onToggled: backend.altoEnabled = !backend.altoEnabled }
                ClassicCheckBox { theme: th; text: "T"; swatch: th.voiceColors[1]; checked: backend.tenorEnabled; onToggled: backend.tenorEnabled = !backend.tenorEnabled }
                ClassicCheckBox { theme: th; text: "B"; swatch: th.voiceColors[0]; checked: backend.bassEnabled; onToggled: backend.bassEnabled = !backend.bassEnabled }

                Item { Layout.fillWidth: true }

                ClassicButton { theme: th; text: "+ Beat"; minWidth: 48; onClicked: backend.appendBeat(backend.state.isMinor ? 69 : 72) }
                ClassicButton { theme: th; text: "− Beat"; minWidth: 48; onClicked: backend.removeLastBeat() }
            }
        }
    }

    SplitView {
        anchors { fill: parent; margins: 5 }
        orientation: Qt.Horizontal
        handle: Rectangle {
            implicitWidth: 6; color: th.windowBg
            Column { anchors.centerIn: parent; spacing: 3; Repeater { model: 5; Rectangle { width: 2; height: 2; color: th.bevelLo } } }
        }
        ScoreCanvas { id: scoreCanvas; theme: th; SplitView.fillWidth: true; SplitView.minimumWidth: 600; staffMode: win.staffMode; showSchenker: win.showSchenker; showOrnaments: win.showOrnaments }
        InspectorPanel { id: inspector; theme: th; SplitView.preferredWidth: 365; SplitView.minimumWidth: 290; SplitView.maximumWidth: 500 }
    }

    footer: Rectangle {
        height: 24; color: th.toolbarBot
        Rectangle { anchors { top: parent.top; left: parent.left; right: parent.right } height: 1; color: th.bevelLo }
        RowLayout {
            anchors { fill: parent; leftMargin: 5; rightMargin: 5; topMargin: 2; bottomMargin: 2 } spacing: 5
            Rectangle {
                Layout.fillWidth: true; Layout.fillHeight: true; color: th.cardBg; border.color: th.bevelLo
                Text { anchors { fill: parent; leftMargin: 6; rightMargin: 6 } verticalAlignment: Text.AlignVCenter; text: backend.statusMessage; color: th.textPrimary; font { family: "sans-serif"; pixelSize: 11 } elide: Text.ElideRight }
            }
            Rectangle {
                Layout.preferredWidth: 330; Layout.fillHeight: true; color: th.cardBg; border.color: th.bevelLo
                Text { anchors.centerIn: parent; text: scoreCanvas.hoverInfo.length > 0 ? scoreCanvas.hoverInfo : "Ctrl+O: Import FLAC/MP3/MIDI · Space: Play · R-click: Fermata"; color: th.textMuted; font { family: "sans-serif"; pixelSize: 10 } }
            }
            Rectangle {
                Layout.preferredWidth: 176; Layout.fillHeight: true; color: th.cardBg; border.color: th.bevelLo
                Text { anchors.centerIn: parent; text: "CHORAL · K. Ebcioğlu (1987)"; color: th.accentText; font { family: "monospace"; pixelSize: 10 } }
            }
        }
    }
}
