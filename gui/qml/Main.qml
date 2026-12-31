import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts

ApplicationWindow {
    id: win
    visible: true
    width: 1360
    height: 840
    minimumWidth: 1040
    minimumHeight: 660
    title: "CHORUST — CHORAL Expert System (K. Ebcioğlu, 1986–1988)"
    color: appTheme.windowBg

    property bool staffMode: true
    property bool showSchenker: true
    property bool showOrnaments: true

    Theme {
        id: appTheme
        currentIndex: 0 // KDE 4 Oxygen Dark (2008) default — switchable to Royale Noir, XP Luna, OS X Brushed Metal
        darkScorePaper: false
    }

    // Keyboard shortcuts
    Shortcut { sequence: "Space"; onActivated: backend.togglePlay() }
    Shortcut { sequence: "Ctrl+H"; onActivated: backend.harmonize() }
    Shortcut { sequence: "Left"; onActivated: if (backend.selectedBeat > 0) backend.selectedBeat = backend.selectedBeat - 1 }
    Shortcut {
        sequence: "Right"
        onActivated: {
            let n = backend.state.inputBeats ? backend.state.inputBeats.length : 0
            if (backend.selectedBeat + 1 < n) backend.selectedBeat = backend.selectedBeat + 1
        }
    }

    function currentDisplayBeat() {
        if (backend.playing && backend.activeSlice >= 0) {
            return Math.floor(backend.activeSlice / 2)
        }
        return backend.selectedBeat
    }

    function currentChordLabel() {
        let skel = backend.state.skeleton
        let b = currentDisplayBeat()
        if (skel && b >= 0 && b < skel.length) return skel[b].roman
        return "---"
    }

    function pad2(v) {
        return v < 10 ? ("0" + v) : ("" + v)
    }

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
        theme: appTheme
    }

    // Classic Gradient Title-Bar About Box
    Dialog {
        id: aboutDialog
        modal: true
        width: 510
        anchors.centerIn: parent
        padding: 0

        background: Rectangle {
            color: appTheme.windowBg
            border.color: appTheme.bevelDeep
            border.width: 1
            Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: appTheme.bevelHi }
            Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.bottom: parent.bottom; width: 1; color: appTheme.bevelHi }
        }

        contentItem: ColumnLayout {
            spacing: 0

            Rectangle {
                Layout.fillWidth: true
                height: 26
                gradient: Gradient {
                    GradientStop { position: 0.0; color: appTheme.titleTop }
                    GradientStop { position: 1.0; color: appTheme.titleBot }
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left; anchors.leftMargin: 10
                    text: "About CHORUST — CHORAL (Dr. Kemal Ebcioğlu)"
                    color: appTheme.titleText
                    font.family: "sans-serif"; font.pixelSize: 11; font.bold: true
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.margins: 14
                spacing: 10

                Text {
                    Layout.fillWidth: true
                    text: "CHORUST v0.1 — Clean-Room Implementation of CHORAL"
                    color: appTheme.textPrimary
                    font.family: "serif"; font.pixelSize: 15; font.bold: true
                }

                Text {
                    Layout.fillWidth: true
                    text: "Based on the CHORAL expert system created by Dr. Kemal Ebcioğlu (S.U.N.Y. at Buffalo, 1986; IBM T.J. Watson Research Center, 1987–1990) for four-part Bach chorale harmonization using six interlocking musical viewpoints, first-order predicate rules, priority-ranked heuristics, and intelligent backtracking."
                    color: appTheme.textPrimary
                    font.family: "sans-serif"; font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: refText.implicitHeight + 14
                    color: appTheme.inputBg
                    border.color: appTheme.inputBorder
                    Text {
                        id: refText
                        anchors.fill: parent; anchors.margins: 7
                        text: "Original Papers (included in papers/):\n" +
                              "• RC 12628 (IBM Research Report, 328 pp., March 1987)\n" +
                              "• Computer Music Journal, Vol. 12 No. 3, MIT Press (1988)\n" +
                              "• Journal of Logic Programming, Vol. 8 No. 2, Elsevier (1990)"
                        color: appTheme.textPrimary
                        font.family: "monospace"; font.pixelSize: 10
                        wrapMode: Text.WordWrap
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Item { Layout.fillWidth: true }
                    ClassicButton {
                        theme: appTheme
                        text: "OK"
                        primary: true
                        minWidth: 74
                        onClicked: aboutDialog.close()
                    }
                }
            }
        }
    }

    // Classic Native-style Menu Bar with subtle gradient
    menuBar: MenuBar {
        background: Rectangle {
            gradient: Gradient {
                GradientStop { position: 0.0; color: appTheme.toolbarTop }
                GradientStop { position: 1.0; color: appTheme.toolbarMid }
            }
            Rectangle {
                anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right
                height: 1; color: appTheme.bevelLo
            }
        }

        delegate: MenuBarItem {
            id: menuBarItem
            contentItem: Text {
                text: menuBarItem.text
                font.family: "sans-serif"; font.pixelSize: 11
                color: menuBarItem.highlighted ? "#ffffff" : appTheme.textPrimary
                horizontalAlignment: Text.AlignLeft
                verticalAlignment: Text.AlignVCenter
            }
            background: Rectangle {
                color: menuBarItem.highlighted ? appTheme.selectBg : "transparent"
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
            MenuItem { text: "Harmonize Now (Ctrl+H)"; onTriggered: backend.harmonize() }
            MenuItem { text: "Play / Stop Stereo Audio (Space)"; onTriggered: backend.togglePlay() }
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
            MenuItem { text: "Theme: KDE 4 Oxygen Dark (2008)"; onTriggered: appTheme.currentIndex = 0 }
            MenuItem { text: "Theme: Windows XP Royale Noir (2006)"; onTriggered: appTheme.currentIndex = 1 }
            MenuItem { text: "Theme: Windows XP Luna (2004)"; onTriggered: appTheme.currentIndex = 2 }
            MenuItem { text: "Theme: Mac OS X Brushed Metal (2006)"; onTriggered: appTheme.currentIndex = 3 }
            MenuSeparator {}
            MenuItem {
                text: appTheme.darkScorePaper ? "Score Paper: Cream Parchment" : "Score Paper: Dark Slate"
                onTriggered: appTheme.darkScorePaper = !appTheme.darkScorePaper
            }
            MenuItem { text: "Toggle Schenkerian Slurs"; onTriggered: win.showSchenker = !win.showSchenker }
            MenuItem { text: "Toggle Ornament Markers"; onTriggered: win.showOrnaments = !win.showOrnaments }
        }

        Menu {
            title: "Help"
            MenuItem { text: "About CHORAL (Dr. Kemal Ebcioğlu)…"; onTriggered: aboutDialog.open() }
        }
    }

    // Classic 2006–2008 Pro-Audio Metallic Gradient Toolbar (2 rows + Vintage LCD Transport)
    header: Rectangle {
        height: 76
        gradient: Gradient {
            GradientStop { position: 0.0; color: appTheme.toolbarTop }
            GradientStop { position: 0.52; color: appTheme.toolbarMid }
            GradientStop { position: 1.0; color: appTheme.toolbarBot }
        }

        // Top specular edge & bottom etched shadow
        Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: appTheme.bevelHi; opacity: 0.65 }
        Rectangle { anchors.bottom: parent.bottom; anchors.bottomMargin: 1; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: appTheme.bevelLo }
        Rectangle { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: appTheme.bevelHi; opacity: 0.35 }

        ColumnLayout {
            anchors.fill: parent
            anchors.leftMargin: 8
            anchors.rightMargin: 8
            anchors.topMargin: 5
            anchors.bottomMargin: 5
            spacing: 5

            // Row 1: Preset, Harmonize, Transport + Vintage LCD Display, Tempo, Timbre, Theme
            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Text { text: "Chorale:"; color: appTheme.textPrimary; font.family: "sans-serif"; font.pixelSize: 11 }

                ComboBox {
                    id: presetCombo
                    Layout.preferredWidth: 265
                    Layout.preferredHeight: 24
                    model: {
                        let arr = []
                        for (let i = 0; i < backend.presets.length; ++i) arr.push(backend.presets[i].title)
                        return arr
                    }
                    currentIndex: backend.currentPreset
                    onActivated: (idx) => backend.loadPreset(idx)
                    background: Rectangle {
                        color: appTheme.inputBg
                        border.color: appTheme.inputBorder
                        radius: 2
                    }
                    contentItem: Text {
                        leftPadding: 6; rightPadding: 20
                        text: presetCombo.displayText
                        color: appTheme.textPrimary
                        font.family: "sans-serif"; font.pixelSize: 11
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                }

                ClassicButton {
                    theme: appTheme
                    text: "Harmonize"
                    primary: true
                    minWidth: 80
                    onClicked: backend.harmonize()
                }

                // Etched divider
                Row {
                    Rectangle { width: 1; height: 22; color: appTheme.bevelLo }
                    Rectangle { width: 1; height: 22; color: appTheme.bevelHi; opacity: 0.5 }
                }

                ClassicButton {
                    theme: appTheme
                    text: backend.playing ? "■ Stop" : "▶ Play"
                    checkable: true
                    checked: backend.playing
                    bold: true
                    minWidth: 66
                    onClicked: backend.togglePlay()
                }

                // Authentic 2006 Pro-Audio Recessed Backlit LCD Transport Readout
                Rectangle {
                    Layout.preferredWidth: 232
                    Layout.preferredHeight: 26
                    radius: 2
                    color: appTheme.lcdBg
                    border.width: 1
                    border.color: appTheme.bevelDeep

                    // Inner top shadow for recessed glass depth
                    Rectangle {
                        anchors.top: parent.top; anchors.topMargin: 1
                        anchors.left: parent.left; anchors.leftMargin: 1
                        anchors.right: parent.right; anchors.rightMargin: 1
                        height: 2; color: "#000000"; opacity: 0.45
                    }
                    // Bottom bevel rim
                    Rectangle {
                        anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right
                        height: 1; color: appTheme.bevelHi; opacity: 0.35
                    }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 8; anchors.rightMargin: 8
                        spacing: 8

                        Text {
                            property int nB: backend.state.inputBeats ? backend.state.inputBeats.length : 0
                            text: "B " + win.pad2(win.currentDisplayBeat() + 1) + "/" + win.pad2(nB)
                            color: appTheme.lcdText
                            font.family: "monospace"; font.pixelSize: 11; font.bold: true
                        }
                        Text { text: "|"; color: appTheme.lcdDim; font.family: "monospace"; font.pixelSize: 11 }
                        Text {
                            text: win.currentChordLabel()
                            color: appTheme.lcdText
                            font.family: "monospace"; font.pixelSize: 11; font.bold: true
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                        }
                        Text {
                            text: backend.bpm + " BPM"
                            color: appTheme.lcdDim
                            font.family: "monospace"; font.pixelSize: 10
                        }
                    }
                }

                SpinBox {
                    from: 40; to: 160; stepSize: 2
                    value: backend.bpm
                    editable: true
                    Layout.preferredHeight: 24
                    Layout.preferredWidth: 74
                    onValueModified: backend.bpm = value
                    background: Rectangle {
                        color: appTheme.inputBg
                        border.color: appTheme.inputBorder
                        radius: 2
                    }
                    contentItem: TextInput {
                        text: parent.textFromValue(parent.value, parent.locale)
                        color: appTheme.textPrimary
                        font.family: "monospace"; font.pixelSize: 11
                        horizontalAlignment: Qt.AlignHCenter
                        verticalAlignment: Qt.AlignVCenter
                    }
                }

                ComboBox {
                    id: timbreCombo
                    Layout.preferredWidth: 104
                    Layout.preferredHeight: 24
                    model: ["Pipe Organ", "Harpsichord", "Choir Pad"]
                    currentIndex: backend.timbre
                    onActivated: (idx) => backend.timbre = idx
                    background: Rectangle {
                        color: appTheme.inputBg
                        border.color: appTheme.inputBorder
                        radius: 2
                    }
                    contentItem: Text {
                        leftPadding: 6; rightPadding: 18
                        text: timbreCombo.displayText
                        color: appTheme.textPrimary
                        font.family: "sans-serif"; font.pixelSize: 11
                        verticalAlignment: Text.AlignVCenter
                    }
                }

                Item { Layout.fillWidth: true }

                // Era Theme Switcher right in the toolbar!
                Text { text: "Style:"; color: appTheme.textMuted; font.family: "sans-serif"; font.pixelSize: 11 }
                ComboBox {
                    id: themeCombo
                    Layout.preferredWidth: 182
                    Layout.preferredHeight: 24
                    model: appTheme.names
                    currentIndex: appTheme.currentIndex
                    onActivated: (idx) => appTheme.currentIndex = idx
                    background: Rectangle {
                        color: appTheme.inputBg
                        border.color: appTheme.inputBorder
                        radius: 2
                    }
                    contentItem: Text {
                        leftPadding: 6; rightPadding: 18
                        text: themeCombo.displayText
                        color: appTheme.textPrimary
                        font.family: "sans-serif"; font.pixelSize: 11
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                }
            }

            // Row 2: View mode, Key, Rule Checkboxes, SATB Voice Mix, Edit & Export buttons
            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                ClassicButton {
                    theme: appTheme
                    text: "Grand Staff"
                    checkable: true; checked: win.staffMode
                    minWidth: 76
                    onClicked: win.staffMode = true
                }
                ClassicButton {
                    theme: appTheme
                    text: "Matrix Roll"
                    checkable: true; checked: !win.staffMode
                    minWidth: 72
                    onClicked: win.staffMode = false
                }
                ClassicButton {
                    theme: appTheme
                    text: appTheme.darkScorePaper ? "Parchment" : "Dark Paper"
                    visible: appTheme.isDark
                    minWidth: 72
                    onClicked: appTheme.darkScorePaper = !appTheme.darkScorePaper
                }

                Row {
                    Rectangle { width: 1; height: 20; color: appTheme.bevelLo }
                    Rectangle { width: 1; height: 20; color: appTheme.bevelHi; opacity: 0.5 }
                }

                ClassicButton {
                    theme: appTheme; text: "C maj"
                    checkable: true; checked: backend.state.isMinor !== true
                    minWidth: 46; onClicked: backend.setMode(false)
                }
                ClassicButton {
                    theme: appTheme; text: "A min"
                    checkable: true; checked: backend.state.isMinor === true
                    minWidth: 46; onClicked: backend.setMode(true)
                }

                Row {
                    Rectangle { width: 1; height: 20; color: appTheme.bevelLo }
                    Rectangle { width: 1; height: 20; color: appTheme.bevelHi; opacity: 0.5 }
                }

                ClassicCheckBox { theme: appTheme; text: "Fill-In"; checked: backend.fillInEnabled; onToggled: backend.fillInEnabled = !backend.fillInEnabled }
                ClassicCheckBox { theme: appTheme; text: "Modulate"; checked: backend.modulationsEnabled; onToggled: backend.modulationsEnabled = !backend.modulationsEnabled }
                ClassicCheckBox { theme: appTheme; text: "7ths"; checked: backend.seventhsEnabled; onToggled: backend.seventhsEnabled = !backend.seventhsEnabled }
                ClassicCheckBox { theme: appTheme; text: "Picardy"; checked: backend.picardyEnabled; onToggled: backend.picardyEnabled = !backend.picardyEnabled }
                ClassicCheckBox { theme: appTheme; text: "Schenker"; checked: win.showSchenker; onToggled: win.showSchenker = !win.showSchenker }

                Row {
                    Rectangle { width: 1; height: 20; color: appTheme.bevelLo }
                    Rectangle { width: 1; height: 20; color: appTheme.bevelHi; opacity: 0.5 }
                }

                ClassicCheckBox { theme: appTheme; text: "S"; swatchColor: appTheme.voiceColors[3]; checked: backend.sopranoEnabled; onToggled: backend.sopranoEnabled = !backend.sopranoEnabled }
                ClassicCheckBox { theme: appTheme; text: "A"; swatchColor: appTheme.voiceColors[2]; checked: backend.altoEnabled; onToggled: backend.altoEnabled = !backend.altoEnabled }
                ClassicCheckBox { theme: appTheme; text: "T"; swatchColor: appTheme.voiceColors[1]; checked: backend.tenorEnabled; onToggled: backend.tenorEnabled = !backend.tenorEnabled }
                ClassicCheckBox { theme: appTheme; text: "B"; swatchColor: appTheme.voiceColors[0]; checked: backend.bassEnabled; onToggled: backend.bassEnabled = !backend.bassEnabled }

                Item { Layout.fillWidth: true }

                ClassicButton { theme: appTheme; text: "+ Beat"; minWidth: 50; onClicked: backend.appendBeat(backend.state.isMinor ? 69 : 72) }
                ClassicButton { theme: appTheme; text: "− Beat"; minWidth: 50; onClicked: backend.removeLastBeat() }
                ClassicButton { theme: appTheme; text: "BSL…"; minWidth: 46; onClicked: solfegeDialog.openWithCurrent() }
                ClassicButton { theme: appTheme; text: "MIDI"; minWidth: 44; onClicked: midiSaveDialog.open() }
                ClassicButton { theme: appTheme; text: "XML"; minWidth: 42; onClicked: xmlSaveDialog.open() }
                ClassicButton { theme: appTheme; text: "WAV"; minWidth: 44; onClicked: wavSaveDialog.open() }
            }
        }
    }

    // Main Split Workspace
    SplitView {
        anchors.fill: parent
        anchors.margins: 6
        orientation: Qt.Horizontal

        handle: Rectangle {
            implicitWidth: 6
            color: appTheme.windowBg
            // Classic 3-dot splitter grip (KDE Oxygen / XP / Aqua)
            Column {
                anchors.centerIn: parent
                spacing: 3
                Repeater {
                    model: 5
                    Rectangle { width: 2; height: 2; color: appTheme.bevelLo }
                }
            }
        }

        ScoreCanvas {
            id: scoreCanvas
            theme: appTheme
            SplitView.fillWidth: true
            SplitView.minimumWidth: 620
            staffMode: win.staffMode
            showSchenker: win.showSchenker
            showOrnaments: win.showOrnaments
        }

        InspectorPanel {
            id: inspector
            theme: appTheme
            SplitView.preferredWidth: 375
            SplitView.minimumWidth: 300
            SplitView.maximumWidth: 520
        }
    }

    // Classic Multi-Pane Sunken Status Bar
    footer: Rectangle {
        height: 25
        gradient: Gradient {
            GradientStop { position: 0.0; color: appTheme.toolbarMid }
            GradientStop { position: 1.0; color: appTheme.toolbarBot }
        }
        Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: appTheme.bevelLo }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 5; anchors.rightMargin: 5
            anchors.topMargin: 3; anchors.bottomMargin: 2
            spacing: 5

            // Pane 1: Status
            Rectangle {
                Layout.fillWidth: true; Layout.fillHeight: true
                color: appTheme.cardBg
                border.color: appTheme.bevelLo
                Rectangle { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: appTheme.bevelHi; opacity: 0.35 }
                Text {
                    anchors.fill: parent; anchors.leftMargin: 7; anchors.rightMargin: 7
                    verticalAlignment: Text.AlignVCenter
                    text: backend.statusMessage
                    color: appTheme.textPrimary
                    font.family: "sans-serif"; font.pixelSize: 11
                    elide: Text.ElideRight
                }
            }

            // Pane 2: Shortcuts & Hover Hint
            Rectangle {
                Layout.preferredWidth: 340; Layout.fillHeight: true
                color: appTheme.cardBg
                border.color: appTheme.bevelLo
                Rectangle { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: appTheme.bevelHi; opacity: 0.35 }
                Text {
                    anchors.centerIn: parent
                    text: scoreCanvas.hoverInfo.length > 0
                        ? scoreCanvas.hoverInfo
                        : "Space: Play/Stop · ←/→: Beat · Matrix L-click: Edit Soprano · R-click: Fermata"
                    color: appTheme.textMuted
                    font.family: "sans-serif"; font.pixelSize: 10
                }
            }

            // Pane 3: Attribution
            Rectangle {
                Layout.preferredWidth: 185; Layout.fillHeight: true
                color: appTheme.cardBg
                border.color: appTheme.bevelLo
                Rectangle { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: appTheme.bevelHi; opacity: 0.35 }
                Text {
                    anchors.centerIn: parent
                    text: "CHORAL · K. Ebcioğlu (1987)"
                    color: appTheme.accentText
                    font.family: "monospace"; font.pixelSize: 10
                }
            }
        }
    }
}
