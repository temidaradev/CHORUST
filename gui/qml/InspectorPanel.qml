import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Classic KDE Oxygen / Windows XP / Mac Aqua Tabbed Notebook Inspector
Item {
    id: panel
    required property var theme
    property int activeTab: 0

    function currentBeatObj() {
        let skel = backend.state.skeleton
        if (!skel || backend.selectedBeat < 0 || backend.selectedBeat >= skel.length) return null
        return skel[backend.selectedBeat]
    }

    function maxRejectionCount() {
        let arr = (backend.state.stats && backend.state.stats.rejections) ? backend.state.stats.rejections : []
        let m = 1
        for (let i = 0; i < arr.length; ++i) {
            if (arr[i].count > m) m = arr[i].count
        }
        return m
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Overlapping Raised Era Folder Tabs
        Row {
            id: tabRow
            Layout.fillWidth: true
            spacing: 2
            z: 2

            Repeater {
                model: ["Beat & Stats", "Rules & Audit", "Schenker"]
                delegate: Rectangle {
                    required property string modelData
                    required property int index
                    property bool selected: panel.activeTab === index
                    width: tabTxt.implicitWidth + 22
                    height: selected ? 26 : 22
                    y: selected ? 0 : 4
                    radius: 2

                    gradient: Gradient {
                        GradientStop { position: 0.0; color: selected ? panel.theme.toolbarTop : panel.theme.btnMid }
                        GradientStop { position: 1.0; color: selected ? panel.theme.windowBg : panel.theme.btnBot }
                    }
                    border.width: 1
                    border.color: selected ? panel.theme.bevelLo : panel.theme.btnBorder

                    // Active XP/KDE top accent stripe on selected tab
                    Rectangle {
                        visible: selected
                        anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right
                        height: 2
                        color: panel.theme.btnHoverRing
                    }
                    // Hide bottom border on selected tab so it merges seamlessly into notebook page
                    Rectangle {
                        visible: selected
                        anchors.bottom: parent.bottom; anchors.bottomMargin: -1
                        anchors.left: parent.left; anchors.leftMargin: 1
                        anchors.right: parent.right; anchors.rightMargin: 1
                        height: 2
                        color: panel.theme.windowBg
                    }

                    Text {
                        id: tabTxt
                        anchors.centerIn: parent
                        text: modelData
                        color: selected ? panel.theme.textPrimary : panel.theme.textMuted
                        font.family: "sans-serif"; font.pixelSize: 11; font.bold: selected
                    }

                    MouseArea { anchors.fill: parent; onClicked: panel.activeTab = index }
                }
            }
        }

        // Raised Notebook Page Body
        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: panel.theme.windowBg
            border.width: 1
            border.color: panel.theme.bevelLo

            // Inner 1px specular highlight
            Rectangle {
                anchors.fill: parent; anchors.margins: 1
                color: "transparent"
                border.width: 1; border.color: panel.theme.bevelHi; opacity: 0.35
            }

            // TAB 0: Beat & Solver Metrics
            ScrollView {
                anchors.fill: parent
                anchors.margins: 8
                visible: panel.activeTab === 0
                clip: true

                ColumnLayout {
                    width: panel.width - 26
                    spacing: 10

                    GroupFrame {
                        theme: panel.theme
                        title: "CHORAL Search & Fill-In Metrics"
                        Layout.fillWidth: true

                        Rectangle {
                            width: parent.width
                            height: statGrid.implicitHeight + 12
                            color: panel.theme.inputBg
                            border.color: panel.theme.inputBorder
                            radius: 2

                            GridLayout {
                                id: statGrid
                                anchors.fill: parent; anchors.margins: 6
                                columns: 2; rowSpacing: 3; columnSpacing: 8

                                Text { text: "Elapsed:"; color: panel.theme.textMuted; font.family: "monospace"; font.pixelSize: 11 }
                                Text {
                                    text: backend.state.elapsedMs !== undefined ? (Number(backend.state.elapsedMs).toFixed(2) + " ms") : "-"
                                    color: panel.theme.accentText; font.family: "monospace"; font.pixelSize: 11; font.bold: true
                                }
                                Text { text: "Nodes:"; color: panel.theme.textMuted; font.family: "monospace"; font.pixelSize: 11 }
                                Text { text: backend.state.stats ? ("" + backend.state.stats.nodesExplored) : "-"; color: panel.theme.textPrimary; font.family: "monospace"; font.pixelSize: 11 }
                                Text { text: "Backtracks:"; color: panel.theme.textMuted; font.family: "monospace"; font.pixelSize: 11 }
                                Text { text: backend.state.stats ? ("" + backend.state.stats.backtracks) : "-"; color: panel.theme.textPrimary; font.family: "monospace"; font.pixelSize: 11 }
                                Text { text: "Candidates:"; color: panel.theme.textMuted; font.family: "monospace"; font.pixelSize: 11 }
                                Text { text: backend.state.stats ? ("" + backend.state.stats.candidatesGenerated) : "-"; color: panel.theme.textPrimary; font.family: "monospace"; font.pixelSize: 11 }
                                Text { text: "Fill-In:"; color: panel.theme.textMuted; font.family: "monospace"; font.pixelSize: 11 }
                                Text {
                                    text: backend.state.stats
                                        ? (backend.state.stats.passingNotes + " pass, " + backend.state.stats.suspensions + " susp, " + backend.state.stats.neighborNotes + " neigh")
                                        : "-"
                                    color: panel.theme.okText; font.family: "monospace"; font.pixelSize: 11
                                }
                            }
                        }
                    }

                    GroupFrame {
                        id: beatGrp
                        theme: panel.theme
                        property var beat: panel.currentBeatObj()
                        title: "Selected Beat #" + (backend.selectedBeat + 1) + (beat ? (" — " + beat.roman) : "")
                        Layout.fillWidth: true

                        ColumnLayout {
                            width: parent.width
                            spacing: 6

                            GridLayout {
                                Layout.fillWidth: true
                                columns: 4; columnSpacing: 4
                                Repeater {
                                    model: [
                                        { n: "SOP", i: 3 },
                                        { n: "ALT", i: 2 },
                                        { n: "TEN", i: 1 },
                                        { n: "BAS", i: 0 }
                                    ]
                                    delegate: Rectangle {
                                        required property var modelData
                                        Layout.fillWidth: true; height: 42
                                        radius: 2
                                        color: panel.theme.inputBg
                                        border.color: panel.theme.inputBorder
                                        // Top colored voice strip
                                        Rectangle {
                                            anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right
                                            height: 3
                                            color: panel.theme.voiceColors[modelData.i]
                                        }
                                        Column {
                                            anchors.centerIn: parent
                                            anchors.verticalCenterOffset: 2
                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: modelData.n
                                                color: panel.theme.textMuted
                                                font.family: "monospace"; font.pixelSize: 9; font.bold: true
                                            }
                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: (beatGrp.beat && beatGrp.beat.names) ? beatGrp.beat.names[modelData.i] : "-"
                                                color: panel.theme.textPrimary
                                                font.family: "monospace"; font.pixelSize: 12; font.bold: true
                                            }
                                        }
                                    }
                                }
                            }

                            Text {
                                text: beatGrp.beat
                                    ? ("Heuristic Score: " + beatGrp.beat.score + (beatGrp.beat.fermata ? "   [FERMATA CADENCE]" : ""))
                                    : ""
                                color: panel.theme.textMuted
                                font.family: "monospace"; font.pixelSize: 10
                            }
                        }
                    }

                    GroupFrame {
                        theme: panel.theme
                        title: "Active RC 12628 Heuristics (§1.1.7)"
                        Layout.fillWidth: true

                        Rectangle {
                            width: parent.width
                            height: Math.max(82, hCol.implicitHeight + 12)
                            color: panel.theme.inputBg
                            border.color: panel.theme.inputBorder
                            radius: 2

                            ColumnLayout {
                                id: hCol
                                anchors.fill: parent; anchors.margins: 6; spacing: 3
                                property var beat: panel.currentBeatObj()
                                Repeater {
                                    model: (hCol.beat && hCol.beat.heuristics) ? hCol.beat.heuristics : []
                                    delegate: Text {
                                        required property string modelData
                                        Layout.fillWidth: true
                                        text: "• " + modelData
                                        color: panel.theme.textPrimary
                                        font.family: "monospace"; font.pixelSize: 10
                                        wrapMode: Text.WordWrap
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // TAB 1: Rules & Audit with classic horizontal meter bars
            ScrollView {
                anchors.fill: parent
                anchors.margins: 8
                visible: panel.activeTab === 1
                clip: true

                ColumnLayout {
                    width: panel.width - 26
                    spacing: 10

                    GroupFrame {
                        theme: panel.theme
                        title: "Views 3–5 Counterpoint Audit"
                        Layout.fillWidth: true

                        Rectangle {
                            width: parent.width
                            height: audCol.implicitHeight + 12
                            color: panel.theme.inputBg
                            border.color: panel.theme.inputBorder
                            radius: 2

                            ColumnLayout {
                                id: audCol
                                anchors.fill: parent; anchors.margins: 6; spacing: 4
                                Repeater {
                                    model: backend.state.audit || []
                                    delegate: Text {
                                        required property string modelData
                                        Layout.fillWidth: true
                                        text: modelData
                                        color: modelData.indexOf("0 parallel 5ths, 0 parallel 8ves, 0 voice crossings") >= 0
                                            ? panel.theme.okText : panel.theme.textPrimary
                                        font.family: "monospace"; font.pixelSize: 10
                                        wrapMode: Text.WordWrap
                                    }
                                }
                            }
                        }
                    }

                    GroupFrame {
                        theme: panel.theme
                        title: "Hard Constraint Pruning (RC 12628 §1.1.6)"
                        Layout.fillWidth: true

                        Rectangle {
                            width: parent.width
                            height: rejCol.implicitHeight + 12
                            color: panel.theme.inputBg
                            border.color: panel.theme.inputBorder
                            radius: 2

                            ColumnLayout {
                                id: rejCol
                                anchors.fill: parent; anchors.margins: 6; spacing: 5
                                Repeater {
                                    model: (backend.state.stats && backend.state.stats.rejections) ? backend.state.stats.rejections : []
                                    delegate: ColumnLayout {
                                        required property var modelData
                                        Layout.fillWidth: true
                                        spacing: 2
                                        RowLayout {
                                            Layout.fillWidth: true
                                            Text {
                                                text: modelData.rule
                                                color: panel.theme.textPrimary
                                                font.family: "monospace"; font.pixelSize: 10
                                                Layout.fillWidth: true; elide: Text.ElideRight
                                            }
                                            Text {
                                                text: "" + modelData.count
                                                color: panel.theme.dangerText
                                                font.family: "monospace"; font.pixelSize: 10; font.bold: true
                                            }
                                        }
                                        // Classic sunken progress bar meter
                                        Rectangle {
                                            Layout.fillWidth: true
                                            height: 6
                                            color: panel.theme.cardBg
                                            border.color: panel.theme.bevelLo
                                            Rectangle {
                                                anchors.left: parent.left; anchors.top: parent.top; anchors.bottom: parent.bottom
                                                anchors.margins: 1
                                                width: Math.max(3, (parent.width - 2) * (modelData.count / panel.maxRejectionCount()))
                                                gradient: Gradient {
                                                    GradientStop { position: 0.0; color: panel.theme.primaryTop }
                                                    GradientStop { position: 1.0; color: panel.theme.primaryBot }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // TAB 2: View 6 — Schenkerian Analysis
            ScrollView {
                anchors.fill: parent
                anchors.margins: 8
                visible: panel.activeTab === 2
                clip: true

                ColumnLayout {
                    width: panel.width - 26
                    spacing: 10

                    GroupFrame {
                        theme: panel.theme
                        title: "View 6 — Schenkerian Parser (RC 12628 §2.2)"
                        Layout.fillWidth: true

                        Rectangle {
                            width: parent.width
                            height: schCol.implicitHeight + 12
                            color: panel.theme.inputBg
                            border.color: panel.theme.inputBorder
                            radius: 2
                            ColumnLayout {
                                id: schCol
                                anchors.fill: parent; anchors.margins: 6; spacing: 4
                                Repeater {
                                    model: (backend.state.schenker && backend.state.schenker.summary) ? backend.state.schenker.summary : []
                                    delegate: Text {
                                        required property string modelData
                                        Layout.fillWidth: true
                                        text: modelData
                                        color: panel.theme.textPrimary
                                        font.family: "monospace"; font.pixelSize: 10
                                        wrapMode: Text.WordWrap
                                    }
                                }
                            }
                        }
                    }

                    GroupFrame {
                        theme: panel.theme
                        title: "Descant (Soprano) Parse Tree"
                        Layout.fillWidth: true

                        Rectangle {
                            width: parent.width
                            height: descCol.implicitHeight + 12
                            color: panel.theme.inputBg
                            border.color: panel.theme.inputBorder
                            radius: 2
                            ColumnLayout {
                                id: descCol
                                anchors.fill: parent; anchors.margins: 6; spacing: 2
                                Repeater {
                                    model: (backend.state.schenker && backend.state.schenker.descantSlurs) ? backend.state.schenker.descantSlurs : []
                                    delegate: Text {
                                        required property var modelData
                                        text: modelData.label + "  [lvl=" + modelData.level + "]"
                                        color: modelData.kind === "urlinie" ? panel.theme.dangerText : panel.theme.accentText
                                        font.family: "monospace"; font.pixelSize: 10
                                    }
                                }
                            }
                        }
                    }

                    GroupFrame {
                        theme: panel.theme
                        title: "Bass (Bassbrechung) Parse Tree"
                        Layout.fillWidth: true

                        Rectangle {
                            width: parent.width
                            height: bassCol.implicitHeight + 12
                            color: panel.theme.inputBg
                            border.color: panel.theme.inputBorder
                            radius: 2
                            ColumnLayout {
                                id: bassCol
                                anchors.fill: parent; anchors.margins: 6; spacing: 2
                                Repeater {
                                    model: (backend.state.schenker && backend.state.schenker.bassSlurs) ? backend.state.schenker.bassSlurs : []
                                    delegate: Text {
                                        required property var modelData
                                        text: modelData.label + "  [lvl=" + modelData.level + "]"
                                        color: (modelData.kind === "td" || modelData.kind === "dt") ? panel.theme.dangerText : panel.theme.textPrimary
                                        font.family: "monospace"; font.pixelSize: 10
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
