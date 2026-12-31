import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts

ApplicationWindow {
    id: win
    visible: true
    width: 1320
    height: 820
    minimumWidth: 1000
    minimumHeight: 640
    title: "CHORUST — CHORAL Expert System (K. Ebcioğlu, 1986–1988)"
    color: "#d4d0c8"

    // Default to authentic engraved Grand Staff sheet; toggleable to Matrix (Piano Roll)
    property bool staffMode: true
    property bool showSchenker: true
    property bool showOrnaments: true

    readonly property color colFace: "#d4d0c8"
    readonly property color colLight: "#ffffff"
    readonly property color colShadow: "#808080"
    readonly property color colDark: "#404040"
    readonly property color colPaper: "#fbf8ef"
    readonly property color colNavy: "#000080"

    FileDialog {
        id: midiSaveDialog
        title: "Export Standard MIDI File"
        fileMode: FileDialog.SaveFile
        nameFilters: ["MIDI files (*.mid *.midi)"]
        defaultSuffix: "mid"
        onAccepted: backend.exportMidi(selectedFile)
    }

    FileDialog {
        id: xmlSaveDialog
        title: "Export MusicXML Score"
        fileMode: FileDialog.SaveFile
        nameFilters: ["MusicXML files (*.musicxml *.xml)"]
        defaultSuffix: "musicxml"
        onAccepted: backend.exportMusicXml(selectedFile)
    }

    FileDialog {
        id: wavSaveDialog
        title: "Export Stereo WAV Audio"
        fileMode: FileDialog.SaveFile
        nameFilters: ["WAV Audio (*.wav)"]
        defaultSuffix: "wav"
        onAccepted: backend.exportWav(selectedFile)
    }

    SolfegeDialog {
        id: solfegeDialog
    }

    // Classic Win95 / Motif About Box
    Dialog {
        id: aboutDialog
        modal: true
        width: 490
        anchors.centerIn: parent
        padding: 0

        background: Rectangle {
            color: colFace
            border.color: colDark
            border.width: 1
            Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: colLight }
            Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.bottom: parent.bottom; width: 1; color: colLight }
        }

        contentItem: ColumnLayout {
            spacing: 0

            // Classic navy title bar
            Rectangle {
                Layout.fillWidth: true
                height: 24
                color: colNavy
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.leftMargin: 8
                    text: "About CHORUST — CHORAL (K. Ebcioğlu)"
                    color: "#ffffff"
                    font.family: "sans-serif"
                    font.pixelSize: 11
                    font.bold: true
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.margins: 14
                spacing: 10

                Text {
                    Layout.fillWidth: true
                    text: "CHORUST v0.1 — Clean-Room Implementation of CHORAL"
                    color: "#000000"
                    font.family: "serif"
                    font.pixelSize: 15
                    font.bold: true
                }

                Text {
                    Layout.fillWidth: true
                    text: "Based on the CHORAL expert system created by Dr. Kemal Ebcioğlu (S.U.N.Y. at Buffalo, 1986; IBM T.J. Watson Research Center, 1987–1990) for four-part Bach chorale harmonization using six interlocking musical viewpoints, first-order predicate rules, priority-ranked heuristics, and intelligent backtracking."
                    color: "#111111"
                    font.family: "sans-serif"
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: refText.implicitHeight + 14
                    color: "#ffffff"
                    border.color: colShadow
                    Text {
                        id: refText
                        anchors.fill: parent
                        anchors.margins: 7
                        text: "Original Papers (included in papers/):\n" +
                              "• RC 12628 (IBM Research Report, 328 pp., March 1987)\n" +
                              "• Computer Music Journal, Vol. 12 No. 3, MIT Press (1988)\n" +
                              "• Journal of Logic Programming, Vol. 8 No. 2, Elsevier (1990)"
                        color: "#000000"
                        font.family: "monospace"
                        font.pixelSize: 10
                        wrapMode: Text.WordWrap
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Item { Layout.fillWidth: true }
                    ClassicButton {
                        text: "OK"
                        minWidth: 74
                        bold: true
                        onClicked: aboutDialog.close()
                    }
                }
            }
        }
    }

    // Classic Menu Bar
    menuBar: MenuBar {
        background: Rectangle {
            color: colFace
            Rectangle {
                anchors.bottom: parent.bottom
                anchors.left: parent.left
                anchors.right: parent.right
                height: 1
                color: colShadow
            }
        }

        delegate: MenuBarItem {
            id: menuBarItem
            contentItem: Text {
                text: menuBarItem.text
                font.family: "sans-serif"
                font.pixelSize: 11
                color: menuBarItem.highlighted ? "#ffffff" : "#000000"
                horizontalAlignment: Text.AlignLeft
                verticalAlignment: Text.AlignVCenter
            }
            background: Rectangle {
                color: menuBarItem.highlighted ? colNavy : "transparent"
            }
        }

        Menu {
            title: "File"
            MenuItem { text: "New Melody (C major)"; onTriggered: backend.newCustomMelody(false) }
            MenuItem { text: "New Melody (A minor)"; onTriggered: backend.newCustomMelody(true) }
            MenuItem { text: "Edit BSL Solfège…"; onTriggered: solfegeDialog.openWithCurrent() }
            MenuSeparator {}
            MenuItem { text: "Export MIDI (.mid)…"; onTriggered: midiSaveDialog.open() }
            MenuItem { text: "Export MusicXML (.musicxml)…"; onTriggered: xmlSaveDialog.open() }
            MenuItem { text: "Export Stereo WAV (.wav)…"; onTriggered: wavSaveDialog.open() }
            MenuSeparator {}
            MenuItem { text: "Quit"; onTriggered: Qt.quit() }
        }

        Menu {
            title: "Chorale"
            MenuItem { text: "Harmonize Now"; onTriggered: backend.harmonize() }
            MenuItem { text: "Play / Stop Stereo Audio"; onTriggered: backend.togglePlay() }
            MenuSeparator {}
            MenuItem { text: "Append Beat"; onTriggered: backend.appendBeat(backend.state.isMinor ? 69 : 72) }
            MenuItem { text: "Remove Last Beat"; onTriggered: backend.removeLastBeat() }
            MenuSeparator {}
            MenuItem { text: "Key: C major"; onTriggered: backend.setMode(false) }
            MenuItem { text: "Key: A minor"; onTriggered: backend.setMode(true) }
        }

        Menu {
            title: "View"
            MenuItem { text: "Grand Staff (Engraved)"; onTriggered: win.staffMode = true }
            MenuItem { text: "Matrix Editor (Piano Roll)"; onTriggered: win.staffMode = false }
            MenuSeparator {}
            MenuItem { text: "Toggle Schenkerian Slurs"; onTriggered: win.showSchenker = !win.showSchenker }
            MenuItem { text: "Toggle Ornament Markers"; onTriggered: win.showOrnaments = !win.showOrnaments }
        }

        Menu {
            title: "Help"
            MenuItem { text: "About CHORAL (Dr. Kemal Ebcioğlu)…"; onTriggered: aboutDialog.open() }
        }
    }

    // Classic 2-row beveled workstation toolbar
    header: Rectangle {
        height: 68
        color: colFace

        // Bottom etched separator
        Rectangle { anchors.bottom: parent.bottom; anchors.bottomMargin: 1; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: colShadow }
        Rectangle { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: colLight }

        ColumnLayout {
            anchors.fill: parent
            anchors.leftMargin: 6
            anchors.rightMargin: 6
            anchors.topMargin: 4
            anchors.bottomMargin: 5
            spacing: 4

            // Row 1: Preset, Harmonize, Transport, Tempo, Timbre, Solfege, Export
            RowLayout {
                Layout.fillWidth: true
                spacing: 5

                Text { text: "Chorale:"; color: "#000000"; font.family: "sans-serif"; font.pixelSize: 11 }

                ComboBox {
                    id: presetCombo
                    Layout.preferredWidth: 290
                    Layout.preferredHeight: 23
                    model: {
                        let arr = []
                        for (let i = 0; i < backend.presets.length; ++i) {
                            arr.push(backend.presets[i].title)
                        }
                        return arr
                    }
                    currentIndex: backend.currentPreset
                    onActivated: (idx) => backend.loadPreset(idx)
                    background: Rectangle {
                        color: "#ffffff"
                        border.color: colDark
                        Rectangle { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: colLight }
                        Rectangle { anchors.top: parent.top; anchors.right: parent.right; anchors.bottom: parent.bottom; width: 1; color: colLight }
                    }
                    contentItem: Text {
                        leftPadding: 6; rightPadding: 20
                        text: presetCombo.displayText
                        color: "#000000"
                        font.family: "sans-serif"; font.pixelSize: 11
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                }

                ClassicButton {
                    text: "Harmonize"
                    bold: true
                    minWidth: 78
                    onClicked: backend.harmonize()
                }

                // Vertical etched divider
                Row {
                    spacing: 0
                    Rectangle { width: 1; height: 20; color: colShadow }
                    Rectangle { width: 1; height: 20; color: colLight }
                }

                ClassicButton {
                    text: backend.playing ? "■ Stop" : "▶ Play"
                    checkable: true
                    checked: backend.playing
                    minWidth: 66
                    onClicked: backend.togglePlay()
                }

                Text { text: "BPM:"; color: "#000000"; font.family: "sans-serif"; font.pixelSize: 11 }

                SpinBox {
                    from: 40; to: 160; stepSize: 2
                    value: backend.bpm
                    editable: true
                    Layout.preferredHeight: 23
                    Layout.preferredWidth: 76
                    onValueModified: backend.bpm = value
                    background: Rectangle {
                        color: "#ffffff"
                        border.color: colDark
                    }
                    contentItem: TextInput {
                        text: parent.textFromValue(parent.value, parent.locale)
                        color: "#000000"
                        font.family: "monospace"; font.pixelSize: 11
                        horizontalAlignment: Qt.AlignHCenter
                        verticalAlignment: Qt.AlignVCenter
                    }
                }

                Text { text: "Stop:"; color: "#000000"; font.family: "sans-serif"; font.pixelSize: 11 }

                ComboBox {
                    id: timbreCombo
                    Layout.preferredWidth: 108
                    Layout.preferredHeight: 23
                    model: ["Pipe Organ", "Harpsichord", "Choir Pad"]
                    currentIndex: backend.timbre
                    onActivated: (idx) => backend.timbre = idx
                    background: Rectangle {
                        color: "#ffffff"
                        border.color: colDark
                    }
                    contentItem: Text {
                        leftPadding: 6; rightPadding: 18
                        text: timbreCombo.displayText
                        color: "#000000"
                        font.family: "sans-serif"; font.pixelSize: 11
                        verticalAlignment: Text.AlignVCenter
                    }
                }

                Item { Layout.fillWidth: true }

                ClassicButton { text: "BSL Solfège…"; minWidth: 86; onClicked: solfegeDialog.openWithCurrent() }
                ClassicButton { text: "MIDI"; minWidth: 46; onClicked: midiSaveDialog.open() }
                ClassicButton { text: "MusicXML"; minWidth: 68; onClicked: xmlSaveDialog.open() }
                ClassicButton { text: "WAV"; minWidth: 44; onClicked: wavSaveDialog.open() }
                ClassicButton { text: "About"; minWidth: 50; onClicked: aboutDialog.open() }
            }

            // Row 2: View buttons, Key, Rule Checkboxes, SATB checkboxes, Edit buttons
            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                ClassicButton {
                    text: "Grand Staff"
                    checkable: true
                    checked: win.staffMode
                    minWidth: 78
                    onClicked: win.staffMode = true
                }
                ClassicButton {
                    text: "Matrix Roll"
                    checkable: true
                    checked: !win.staffMode
                    minWidth: 74
                    onClicked: win.staffMode = false
                }

                Row {
                    Rectangle { width: 1; height: 20; color: colShadow }
                    Rectangle { width: 1; height: 20; color: colLight }
                }

                ClassicButton {
                    text: "C maj"
                    checkable: true
                    checked: backend.state.isMinor !== true
                    minWidth: 48
                    onClicked: backend.setMode(false)
                }
                ClassicButton {
                    text: "A min"
                    checkable: true
                    checked: backend.state.isMinor === true
                    minWidth: 48
                    onClicked: backend.setMode(true)
                }

                Row {
                    Rectangle { width: 1; height: 20; color: colShadow }
                    Rectangle { width: 1; height: 20; color: colLight }
                }

                ClassicCheckBox { text: "Fill-In"; checked: backend.fillInEnabled; onToggled: backend.fillInEnabled = !backend.fillInEnabled }
                ClassicCheckBox { text: "Modulate"; checked: backend.modulationsEnabled; onToggled: backend.modulationsEnabled = !backend.modulationsEnabled }
                ClassicCheckBox { text: "7ths"; checked: backend.seventhsEnabled; onToggled: backend.seventhsEnabled = !backend.seventhsEnabled }
                ClassicCheckBox { text: "Picardy"; checked: backend.picardyEnabled; onToggled: backend.picardyEnabled = !backend.picardyEnabled }
                ClassicCheckBox { text: "Schenker"; checked: win.showSchenker; onToggled: win.showSchenker = !win.showSchenker }

                Row {
                    Rectangle { width: 1; height: 20; color: colShadow }
                    Rectangle { width: 1; height: 20; color: colLight }
                }

                Text { text: "Voices:"; color: "#000000"; font.family: "sans-serif"; font.pixelSize: 11 }
                ClassicCheckBox { text: "S"; indicatorColor: "#111111"; checked: backend.sopranoEnabled; onToggled: backend.sopranoEnabled = !backend.sopranoEnabled }
                ClassicCheckBox { text: "A"; indicatorColor: "#003388"; checked: backend.altoEnabled; onToggled: backend.altoEnabled = !backend.altoEnabled }
                ClassicCheckBox { text: "T"; indicatorColor: "#0b5d1e"; checked: backend.tenorEnabled; onToggled: backend.tenorEnabled = !backend.tenorEnabled }
                ClassicCheckBox { text: "B"; indicatorColor: "#7a1212"; checked: backend.bassEnabled; onToggled: backend.bassEnabled = !backend.bassEnabled }

                Item { Layout.fillWidth: true }

                ClassicButton { text: "+ Beat"; minWidth: 52; onClicked: backend.appendBeat(backend.state.isMinor ? 69 : 72) }
                ClassicButton { text: "− Beat"; minWidth: 52; onClicked: backend.removeLastBeat() }
                ClassicButton { text: "Clear"; minWidth: 48; onClicked: backend.newCustomMelody(backend.state.isMinor === true) }
            }
        }
    }

    // Main split workspace with classic 3D sunken wells
    SplitView {
        anchors.fill: parent
        anchors.margins: 4
        orientation: Qt.Horizontal

        handle: Rectangle {
            implicitWidth: 5
            color: colFace
            Rectangle { anchors.left: parent.left; anchors.top: parent.top; anchors.bottom: parent.bottom; width: 1; color: colLight }
            Rectangle { anchors.right: parent.right; anchors.top: parent.top; anchors.bottom: parent.bottom; width: 1; color: colShadow }
        }

        ScoreCanvas {
            id: scoreCanvas
            SplitView.fillWidth: true
            SplitView.minimumWidth: 600
            staffMode: win.staffMode
            showSchenker: win.showSchenker
            showOrnaments: win.showOrnaments
        }

        InspectorPanel {
            id: inspector
            SplitView.preferredWidth: 370
            SplitView.minimumWidth: 300
            SplitView.maximumWidth: 500
        }
    }

    // Classic sunken multi-pane Status Bar
    footer: Rectangle {
        height: 24
        color: colFace

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 4
            anchors.rightMargin: 4
            anchors.topMargin: 2
            anchors.bottomMargin: 2
            spacing: 4

            // Pane 1: status message
            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: colFace
                Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: colShadow }
                Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.bottom: parent.bottom; width: 1; color: colShadow }
                Rectangle { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: colLight }
                Rectangle { anchors.top: parent.top; anchors.right: parent.right; anchors.bottom: parent.bottom; width: 1; color: colLight }
                Text {
                    anchors.fill: parent
                    anchors.leftMargin: 6; anchors.rightMargin: 6
                    verticalAlignment: Text.AlignVCenter
                    text: backend.statusMessage
                    color: "#000000"
                    font.family: "sans-serif"; font.pixelSize: 11
                    elide: Text.ElideRight
                }
            }

            // Pane 2: edit hint
            Rectangle {
                Layout.preferredWidth: 330
                Layout.fillHeight: true
                color: colFace
                Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: colShadow }
                Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.bottom: parent.bottom; width: 1; color: colShadow }
                Rectangle { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: colLight }
                Rectangle { anchors.top: parent.top; anchors.right: parent.right; anchors.bottom: parent.bottom; width: 1; color: colLight }
                Text {
                    anchors.centerIn: parent
                    text: "Matrix: L-click C4–A5 edits Soprano · R-click toggles fermata"
                    color: "#222222"
                    font.family: "sans-serif"; font.pixelSize: 10
                }
            }

            // Pane 3: credit
            Rectangle {
                Layout.preferredWidth: 168
                Layout.fillHeight: true
                color: colFace
                Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: colShadow }
                Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.bottom: parent.bottom; width: 1; color: colShadow }
                Rectangle { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: colLight }
                Rectangle { anchors.top: parent.top; anchors.right: parent.right; anchors.bottom: parent.bottom; width: 1; color: colLight }
                Text {
                    anchors.centerIn: parent
                    text: "CHORAL · K. Ebcioğlu (1987)"
                    color: "#000000"
                    font.family: "monospace"; font.pixelSize: 10
                }
            }
        }
    }
}
