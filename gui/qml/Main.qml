import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts

ApplicationWindow {
    id: win
    visible: true
    width: 1420
    height: 860
    minimumWidth: 1080
    minimumHeight: 680
    title: "CHORUST — Kemal Ebcioğlu's CHORAL Bach Chorale Harmonizer"
    color: "#11141a"

    property bool staffMode: false
    property bool showSchenker: true
    property bool showOrnaments: true

    // Voice palette
    readonly property color colSoprano: "#f2cdcd"
    readonly property color colAlto: "#89b4fa"
    readonly property color colTenor: "#a6e3a1"
    readonly property color colBass: "#fab387"
    readonly property color colAccent: "#e5c07b"
    readonly property color colSurface: "#181c24"
    readonly property color colPanel: "#1d222c"
    readonly property color colBorder: "#2b3240"
    readonly property color colText: "#e6edf3"
    readonly property color colMuted: "#8b949e"

    FileDialog {
        id: midiSaveDialog
        title: "Export 4-Part Chorale as Standard MIDI"
        fileMode: FileDialog.SaveFile
        nameFilters: ["MIDI files (*.mid *.midi)"]
        defaultSuffix: "mid"
        onAccepted: backend.exportMidi(selectedFile)
    }

    FileDialog {
        id: xmlSaveDialog
        title: "Export 4-Part Chorale as MusicXML"
        fileMode: FileDialog.SaveFile
        nameFilters: ["MusicXML files (*.musicxml *.xml)"]
        defaultSuffix: "musicxml"
        onAccepted: backend.exportMusicXml(selectedFile)
    }

    FileDialog {
        id: wavSaveDialog
        title: "Export Synthesized Chorale as WAV"
        fileMode: FileDialog.SaveFile
        nameFilters: ["WAV Audio (*.wav)"]
        defaultSuffix: "wav"
        onAccepted: backend.exportWav(selectedFile)
    }

    SolfegeDialog {
        id: solfegeDialog
    }

    Dialog {
        id: aboutDialog
        title: "About CHORUST & Kemal Ebcioğlu's CHORAL"
        modal: true
        standardButtons: Dialog.Ok
        width: 540
        anchors.centerIn: parent
        background: Rectangle {
            color: colSurface
            border.color: colBorder
            radius: 10
        }
        contentItem: ColumnLayout {
            spacing: 10
            Text {
                Layout.fillWidth: true
                text: "CHORUST — Clean-Room Implementation of CHORAL"
                color: colAccent
                font.bold: true
                font.pixelSize: 15
            }
            Text {
                Layout.fillWidth: true
                text: "Based on the pioneering CHORAL expert system created by Dr. Kemal Ebcioğlu (S.U.N.Y. at Buffalo, 1986; IBM T.J. Watson Research Center, 1987–1990) for harmonizing four-part chorales in the style of J. S. Bach using multiple interlocking musical viewpoints, first-order predicate rules, priority-ranked heuristics, and intelligent backtracking."
                color: colText
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }
            Text {
                Layout.fillWidth: true
                text: "Original Papers (included in papers/):\n• K. Ebcioğlu, Report on the CHORAL Project (IBM Research Report RC 12628, 1987)\n• K. Ebcioğlu, An Expert System for Harmonizing Four-Part Chorales (Computer Music Journal, 1988)\n• K. Ebcioğlu, An Expert System for Harmonizing Chorales in the Style of J. S. Bach (Journal of Logic Programming, 1990)"
                color: colMuted
                font.pixelSize: 11
                wrapMode: Text.WordWrap
            }
        }
    }

    header: Rectangle {
        height: 98
        color: colSurface
        border.color: colBorder
        border.width: 1

        ColumnLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 14
            anchors.topMargin: 8
            anchors.bottomMargin: 8
            spacing: 8

            // Row 1: Brand, Presets, Harmonize, Transport, Tempo, Timbre, Export
            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                RowLayout {
                    spacing: 6
                    Rectangle {
                        width: 10; height: 26; radius: 3
                        color: colAccent
                    }
                    Column {
                        Text {
                            text: "CHORUST"
                            color: colAccent
                            font.pixelSize: 16
                            font.bold: true
                            font.letterSpacing: 1.5
                        }
                        Text {
                            text: "CHORAL by Dr. Kemal Ebcioğlu · 6 Viewpoints"
                            color: colMuted
                            font.pixelSize: 10
                        }
                    }
                }

                ComboBox {
                    id: presetCombo
                    Layout.preferredWidth: 310
                    Layout.preferredHeight: 32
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
                        color: colPanel
                        border.color: colBorder
                        radius: 6
                    }
                    contentItem: Text {
                        leftPadding: 10
                        rightPadding: 24
                        text: presetCombo.displayText
                        color: colText
                        font.pixelSize: 12
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                }

                Button {
                    text: "Harmonize"
                    Layout.preferredHeight: 32
                    onClicked: backend.harmonize()
                    background: Rectangle {
                        color: parent.down ? "#c9a45c" : (parent.hovered ? "#f0cf8e" : colAccent)
                        radius: 6
                    }
                    contentItem: Text {
                        text: parent.text
                        color: "#11141a"
                        font.bold: true
                        font.pixelSize: 12
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        leftPadding: 12; rightPadding: 12
                    }
                }

                Button {
                    text: backend.playing ? "■ Stop" : "▶ Play"
                    Layout.preferredHeight: 32
                    onClicked: backend.togglePlay()
                    background: Rectangle {
                        color: backend.playing ? "#e06c75" : (parent.hovered ? "#3a4559" : "#2b3546")
                        border.color: backend.playing ? "#e06c75" : colBorder
                        radius: 6
                    }
                    contentItem: Text {
                        text: parent.text
                        color: colText
                        font.bold: true
                        font.pixelSize: 12
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        leftPadding: 12; rightPadding: 12
                    }
                }

                RowLayout {
                    spacing: 4
                    Text { text: "BPM"; color: colMuted; font.pixelSize: 11 }
                    SpinBox {
                        from: 40; to: 160; stepSize: 2
                        value: backend.bpm
                        editable: true
                        Layout.preferredHeight: 30
                        Layout.preferredWidth: 88
                        onValueModified: backend.bpm = value
                        background: Rectangle {
                            color: colPanel; border.color: colBorder; radius: 5
                        }
                        contentItem: TextInput {
                            text: parent.textFromValue(parent.value, parent.locale)
                            color: colText
                            font.pixelSize: 12
                            horizontalAlignment: Qt.AlignHCenter
                            verticalAlignment: Qt.AlignVCenter
                        }
                    }
                }

                ComboBox {
                    id: timbreCombo
                    Layout.preferredWidth: 122
                    Layout.preferredHeight: 32
                    model: ["Pipe Organ", "Harpsichord", "Choir Pad"]
                    currentIndex: backend.timbre
                    onActivated: (idx) => backend.timbre = idx
                    background: Rectangle {
                        color: colPanel; border.color: colBorder; radius: 6
                    }
                    contentItem: Text {
                        leftPadding: 10
                        text: timbreCombo.displayText
                        color: colText
                        font.pixelSize: 12
                        verticalAlignment: Text.AlignVCenter
                    }
                }

                Item { Layout.fillWidth: true }

                Button {
                    text: "BSL Solfège…"
                    Layout.preferredHeight: 32
                    onClicked: solfegeDialog.openWithCurrent()
                    background: Rectangle {
                        color: parent.hovered ? "#2c3445" : colPanel
                        border.color: colBorder; radius: 6
                    }
                    contentItem: Text {
                        text: parent.text; color: colAccent; font.pixelSize: 12
                        leftPadding: 10; rightPadding: 10
                        verticalAlignment: Text.AlignVCenter
                    }
                }

                Button {
                    text: "MIDI"
                    Layout.preferredHeight: 32
                    onClicked: midiSaveDialog.open()
                    background: Rectangle {
                        color: parent.hovered ? "#2c3445" : colPanel
                        border.color: colBorder; radius: 6
                    }
                    contentItem: Text {
                        text: parent.text; color: colText; font.pixelSize: 12
                        leftPadding: 10; rightPadding: 10
                        verticalAlignment: Text.AlignVCenter
                    }
                }

                Button {
                    text: "MusicXML"
                    Layout.preferredHeight: 32
                    onClicked: xmlSaveDialog.open()
                    background: Rectangle {
                        color: parent.hovered ? "#2c3445" : colPanel
                        border.color: colBorder; radius: 6
                    }
                    contentItem: Text {
                        text: parent.text; color: colText; font.pixelSize: 12
                        leftPadding: 10; rightPadding: 10
                        verticalAlignment: Text.AlignVCenter
                    }
                }

                Button {
                    text: "WAV"
                    Layout.preferredHeight: 32
                    onClicked: wavSaveDialog.open()
                    background: Rectangle {
                        color: parent.hovered ? "#2c3445" : colPanel
                        border.color: colBorder; radius: 6
                    }
                    contentItem: Text {
                        text: parent.text; color: colText; font.pixelSize: 12
                        leftPadding: 10; rightPadding: 10
                        verticalAlignment: Text.AlignVCenter
                    }
                }

                Button {
                    text: "About"
                    Layout.preferredHeight: 32
                    onClicked: aboutDialog.open()
                    background: Rectangle {
                        color: parent.hovered ? "#2c3445" : colPanel
                        border.color: colBorder; radius: 6
                    }
                    contentItem: Text {
                        text: parent.text; color: colAccent; font.pixelSize: 12
                        leftPadding: 10; rightPadding: 10
                        verticalAlignment: Text.AlignVCenter
                    }
                }
            }

            // Row 2: View toggles, CHORAL options, Voice mute pills, Melody editing buttons
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                // View switch
                Rectangle {
                    height: 28; width: 176; radius: 6
                    color: colPanel; border.color: colBorder
                    RowLayout {
                        anchors.fill: parent; anchors.margins: 2; spacing: 2
                        Rectangle {
                            Layout.fillWidth: true; Layout.fillHeight: true; radius: 4
                            color: !win.staffMode ? "#303a4d" : "transparent"
                            Text {
                                anchors.centerIn: parent; text: "Piano Roll"
                                color: !win.staffMode ? colAccent : colMuted; font.pixelSize: 11; font.bold: !win.staffMode
                            }
                            MouseArea { anchors.fill: parent; onClicked: win.staffMode = false }
                        }
                        Rectangle {
                            Layout.fillWidth: true; Layout.fillHeight: true; radius: 4
                            color: win.staffMode ? "#303a4d" : "transparent"
                            Text {
                                anchors.centerIn: parent; text: "Grand Staff"
                                color: win.staffMode ? colAccent : colMuted; font.pixelSize: 11; font.bold: win.staffMode
                            }
                            MouseArea { anchors.fill: parent; onClicked: win.staffMode = true }
                        }
                    }
                }

                // Mode switch
                Rectangle {
                    height: 28; width: 132; radius: 6
                    color: colPanel; border.color: colBorder
                    property bool isMin: backend.state.isMinor === true
                    RowLayout {
                        anchors.fill: parent; anchors.margins: 2; spacing: 2
                        Rectangle {
                            Layout.fillWidth: true; Layout.fillHeight: true; radius: 4
                            color: !parent.parent.isMin ? "#303a4d" : "transparent"
                            Text {
                                anchors.centerIn: parent; text: "C maj"
                                color: !parent.parent.parent.isMin ? colText : colMuted; font.pixelSize: 11
                            }
                            MouseArea { anchors.fill: parent; onClicked: backend.setMode(false) }
                        }
                        Rectangle {
                            Layout.fillWidth: true; Layout.fillHeight: true; radius: 4
                            color: parent.parent.isMin ? "#303a4d" : "transparent"
                            Text {
                                anchors.centerIn: parent; text: "A min"
                                color: parent.parent.parent.isMin ? colText : colMuted; font.pixelSize: 11
                            }
                            MouseArea { anchors.fill: parent; onClicked: backend.setMode(true) }
                        }
                    }
                }

                // CHORAL Rule Toggles
                Repeater {
                    model: [
                        { label: "Fill-In", key: "fillin" },
                        { label: "Modulations", key: "mod" },
                        { label: "7ths", key: "sev" },
                        { label: "Picardy", key: "pic" },
                        { label: "Schenker Slurs", key: "sch" }
                    ]
                    delegate: Rectangle {
                        required property var modelData
                        property bool active: {
                            if (modelData.key === "fillin") return backend.fillInEnabled
                            if (modelData.key === "mod") return backend.modulationsEnabled
                            if (modelData.key === "sev") return backend.seventhsEnabled
                            if (modelData.key === "pic") return backend.picardyEnabled
                            return win.showSchenker
                        }
                        height: 28
                        implicitWidth: lbl.implicitWidth + 18
                        radius: 6
                        color: active ? "#273347" : colPanel
                        border.color: active ? colAccent : colBorder
                        Text {
                            id: lbl
                            anchors.centerIn: parent
                            text: modelData.label
                            color: active ? colAccent : colMuted
                            font.pixelSize: 11
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: {
                                if (modelData.key === "fillin") backend.fillInEnabled = !backend.fillInEnabled
                                else if (modelData.key === "mod") backend.modulationsEnabled = !backend.modulationsEnabled
                                else if (modelData.key === "sev") backend.seventhsEnabled = !backend.seventhsEnabled
                                else if (modelData.key === "pic") backend.picardyEnabled = !backend.picardyEnabled
                                else win.showSchenker = !win.showSchenker
                            }
                        }
                    }
                }

                Rectangle { width: 1; height: 20; color: colBorder }

                // SATB Voice playback toggles
                Repeater {
                    model: [
                        { label: "S", col: colSoprano, v: 3 },
                        { label: "A", col: colAlto, v: 2 },
                        { label: "T", col: colTenor, v: 1 },
                        { label: "B", col: colBass, v: 0 }
                    ]
                    delegate: Rectangle {
                        required property var modelData
                        property bool on: {
                            if (modelData.v === 3) return backend.sopranoEnabled
                            if (modelData.v === 2) return backend.altoEnabled
                            if (modelData.v === 1) return backend.tenorEnabled
                            return backend.bassEnabled
                        }
                        width: 28; height: 28; radius: 6
                        color: on ? Qt.rgba(modelData.col.r, modelData.col.g, modelData.col.b, 0.22) : colPanel
                        border.color: on ? modelData.col : colBorder
                        Text {
                            anchors.centerIn: parent
                            text: modelData.label
                            color: on ? modelData.col : colMuted
                            font.bold: true; font.pixelSize: 11
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: {
                                if (modelData.v === 3) backend.sopranoEnabled = !backend.sopranoEnabled
                                else if (modelData.v === 2) backend.altoEnabled = !backend.altoEnabled
                                else if (modelData.v === 1) backend.tenorEnabled = !backend.tenorEnabled
                                else backend.bassEnabled = !backend.bassEnabled
                            }
                        }
                    }
                }

                Item { Layout.fillWidth: true }

                // Melody edit shortcuts
                Button {
                    text: "+ Beat"
                    Layout.preferredHeight: 28
                    onClicked: backend.appendBeat(backend.state.isMinor ? 69 : 72)
                    background: Rectangle { color: parent.hovered ? "#2c3445" : colPanel; border.color: colBorder; radius: 5 }
                    contentItem: Text { text: parent.text; color: colText; font.pixelSize: 11; leftPadding: 8; rightPadding: 8; verticalAlignment: Text.AlignVCenter }
                }
                Button {
                    text: "− Beat"
                    Layout.preferredHeight: 28
                    onClicked: backend.removeLastBeat()
                    background: Rectangle { color: parent.hovered ? "#2c3445" : colPanel; border.color: colBorder; radius: 5 }
                    contentItem: Text { text: parent.text; color: colText; font.pixelSize: 11; leftPadding: 8; rightPadding: 8; verticalAlignment: Text.AlignVCenter }
                }
                Button {
                    text: "New Melody"
                    Layout.preferredHeight: 28
                    onClicked: backend.newCustomMelody(backend.state.isMinor === true)
                    background: Rectangle { color: parent.hovered ? "#2c3445" : colPanel; border.color: colBorder; radius: 5 }
                    contentItem: Text { text: parent.text; color: colText; font.pixelSize: 11; leftPadding: 8; rightPadding: 8; verticalAlignment: Text.AlignVCenter }
                }
            }
        }
    }

    // Main Workspace: Score Canvas (left) + CHORAL 6-Viewpoint Inspector (right)
    SplitView {
        anchors.fill: parent
        orientation: Qt.Horizontal

        handle: Rectangle {
            implicitWidth: 4
            color: SplitHandle.pressed ? colAccent : colBorder
        }

        ScoreCanvas {
            id: scoreCanvas
            SplitView.fillWidth: true
            SplitView.minimumWidth: 640
            staffMode: win.staffMode
            showSchenker: win.showSchenker
            showOrnaments: win.showOrnaments
        }

        InspectorPanel {
            id: inspector
            SplitView.preferredWidth: 380
            SplitView.minimumWidth: 310
            SplitView.maximumWidth: 520
        }
    }

    footer: Rectangle {
        height: 28
        color: colSurface
        border.color: colBorder
        border.width: 1

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12

            Text {
                text: backend.statusMessage
                color: colText
                font.pixelSize: 11
                elide: Text.ElideRight
                Layout.fillWidth: true
            }

            Text {
                text: "Left-click Soprano (C4–A5) to edit melody · Right-click beat to toggle fermata (𝄐)"
                color: colMuted
                font.pixelSize: 11
            }
        }
    }
}
