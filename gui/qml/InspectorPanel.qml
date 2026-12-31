import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Classic Win95 / Motif Tabbed Notebook Inspector (6 CHORAL Viewpoints)
Item {
    id: panel
    property int activeTab: 0

    readonly property color colFace: "#d4d0c8"
    readonly property color colLight: "#ffffff"
    readonly property color colShadow: "#808080"
    readonly property color colDark: "#404040"

    function currentBeatObj() {
        let skel = backend.state.skeleton
        if (!skel || backend.selectedBeat < 0 || backend.selectedBeat >= skel.length) return null
        return skel[backend.selectedBeat]
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Folder tab strip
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
                    width: tabTxt.implicitWidth + 20
                    height: selected ? 24 : 21
                    y: selected ? 0 : 3
                    color: colFace

                    Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: colLight }
                    Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.bottom: parent.bottom; width: 1; color: colLight }
                    Rectangle { anchors.top: parent.top; anchors.right: parent.right; anchors.bottom: parent.bottom; width: 1; color: colDark }
                    Rectangle { anchors.top: parent.top; anchors.right: parent.right; anchors.rightMargin: 1; anchors.bottom: parent.bottom; width: 1; color: colShadow }

                    Text {
                        id: tabTxt
                        anchors.centerIn: parent
                        text: modelData
                        color: "#000000"
                        font.family: "sans-serif"
                        font.pixelSize: 11
                        font.bold: selected
                    }

                    MouseArea { anchors.fill: parent; onClicked: panel.activeTab = index }
                }
            }
        }

        // Raised notebook page frame
        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: colFace

            Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: colLight }
            Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.bottom: parent.bottom; width: 1; color: colLight }
            Rectangle { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: colDark }
            Rectangle { anchors.top: parent.top; anchors.right: parent.right; anchors.bottom: parent.bottom; width: 1; color: colDark }
            Rectangle { anchors.bottom: parent.bottom; anchors.bottomMargin: 1; anchors.left: parent.left; anchors.leftMargin: 1; anchors.right: parent.right; anchors.rightMargin: 1; height: 1; color: colShadow }
            Rectangle { anchors.top: parent.top; anchors.topMargin: 1; anchors.right: parent.right; anchors.rightMargin: 1; anchors.bottom: parent.bottom; anchors.bottomMargin: 1; width: 1; color: colShadow }

            // TAB 0: Beat & Search Metrics
            ScrollView {
                anchors.fill: parent
                anchors.margins: 8
                visible: panel.activeTab === 0
                clip: true

                ColumnLayout {
                    width: panel.width - 24
                    spacing: 8

                    // Classic etched group box: Solver Metrics
                    Text { text: "CHORAL Solver Metrics"; color: "#000000"; font.family: "sans-serif"; font.pixelSize: 11; font.bold: true }
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: statGrid.implicitHeight + 12
                        color: "#ffffff"
                        border.color: colDark
                        GridLayout {
                            id: statGrid
                            anchors.fill: parent; anchors.margins: 6
                            columns: 2; rowSpacing: 3; columnSpacing: 8

                            Text { text: "Elapsed:"; color: "#444444"; font.family: "monospace"; font.pixelSize: 11 }
                            Text {
                                text: backend.state.elapsedMs !== undefined ? (Number(backend.state.elapsedMs).toFixed(2) + " ms") : "-"
                                color: "#000080"; font.family: "monospace"; font.pixelSize: 11; font.bold: true
                            }
                            Text { text: "Nodes:"; color: "#444444"; font.family: "monospace"; font.pixelSize: 11 }
                            Text { text: backend.state.stats ? ("" + backend.state.stats.nodesExplored) : "-"; color: "#000000"; font.family: "monospace"; font.pixelSize: 11 }
                            Text { text: "Backtracks:"; color: "#444444"; font.family: "monospace"; font.pixelSize: 11 }
                            Text { text: backend.state.stats ? ("" + backend.state.stats.backtracks) : "-"; color: "#000000"; font.family: "monospace"; font.pixelSize: 11 }
                            Text { text: "Candidates:"; color: "#444444"; font.family: "monospace"; font.pixelSize: 11 }
                            Text { text: backend.state.stats ? ("" + backend.state.stats.candidatesGenerated) : "-"; color: "#000000"; font.family: "monospace"; font.pixelSize: 11 }
                            Text { text: "Fill-In:"; color: "#444444"; font.family: "monospace"; font.pixelSize: 11 }
                            Text {
                                text: backend.state.stats
                                    ? (backend.state.stats.passingNotes + " pass, " + backend.state.stats.suspensions + " susp, " + backend.state.stats.neighborNotes + " neigh")
                                    : "-"
                                color: "#0b5d1e"; font.family: "monospace"; font.pixelSize: 11
                            }
                        }
                    }

                    // Selected Beat Voicing
                    property var beat: panel.currentBeatObj()
                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: "Selected Beat #" + (backend.selectedBeat + 1)
                            color: "#000000"; font.family: "sans-serif"; font.pixelSize: 11; font.bold: true
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: parent.parent.beat ? parent.parent.beat.roman : "-"
                            color: "#7a1212"; font.family: "serif"; font.pixelSize: 15; font.bold: true
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: beatCol.implicitHeight + 12
                        color: "#ffffff"
                        border.color: colDark

                        ColumnLayout {
                            id: beatCol
                            anchors.fill: parent; anchors.margins: 6; spacing: 6
                            property var beat: panel.currentBeatObj()

                            GridLayout {
                                Layout.fillWidth: true
                                columns: 4; columnSpacing: 4
                                Repeater {
                                    model: [
                                        { n: "SOP", i: 3, c: "#111111" },
                                        { n: "ALT", i: 2, c: "#003388" },
                                        { n: "TEN", i: 1, c: "#0b5d1e" },
                                        { n: "BAS", i: 0, c: "#7a1212" }
                                    ]
                                    delegate: Rectangle {
                                        required property var modelData
                                        Layout.fillWidth: true; height: 38
                                        color: "#fbf8ef"; border.color: "#808080"
                                        Column {
                                            anchors.centerIn: parent
                                            Text { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.n; color: modelData.c; font.family: "monospace"; font.pixelSize: 9; font.bold: true }
                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: (beatCol.beat && beatCol.beat.names) ? beatCol.beat.names[modelData.i] : "-"
                                                color: "#000000"; font.family: "monospace"; font.pixelSize: 12; font.bold: true
                                            }
                                        }
                                    }
                                }
                            }

                            Text {
                                text: beatCol.beat ? ("Score: " + beatCol.beat.score + (beatCol.beat.fermata ? "  [FERMATA CADENCE]" : "")) : ""
                                color: "#333333"; font.family: "monospace"; font.pixelSize: 10
                            }
                        }
                    }

                    // Active RC12628 heuristics
                    Text { text: "Active RC 12628 Heuristics (§1.1.7)"; color: "#000000"; font.family: "sans-serif"; font.pixelSize: 11; font.bold: true }
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: Math.max(80, hCol.implicitHeight + 12)
                        color: "#ffffff"
                        border.color: colDark
                        ColumnLayout {
                            id: hCol
                            anchors.fill: parent; anchors.margins: 6; spacing: 3
                            property var beat: panel.currentBeatObj()
                            Repeater {
                                model: (hCol.beat && hCol.beat.heuristics) ? hCol.beat.heuristics : []
                                delegate: Text {
                                    required property string modelData
                                    Layout.fillWidth: true
                                    text: "* " + modelData
                                    color: "#111111"
                                    font.family: "monospace"; font.pixelSize: 10
                                    wrapMode: Text.WordWrap
                                }
                            }
                        }
                    }
                }
            }

            // TAB 1: Rules & Counterpoint Audit
            ScrollView {
                anchors.fill: parent
                anchors.margins: 8
                visible: panel.activeTab === 1
                clip: true

                ColumnLayout {
                    width: panel.width - 24
                    spacing: 8

                    Text { text: "Views 3–5 Verification Audit"; color: "#000000"; font.family: "sans-serif"; font.pixelSize: 11; font.bold: true }
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: audCol.implicitHeight + 12
                        color: "#ffffff"; border.color: colDark
                        ColumnLayout {
                            id: audCol
                            anchors.fill: parent; anchors.margins: 6; spacing: 4
                            Repeater {
                                model: backend.state.audit || []
                                delegate: Text {
                                    required property string modelData
                                    Layout.fillWidth: true
                                    text: modelData
                                    color: modelData.indexOf("0 parallel 5ths, 0 parallel 8ves, 0 voice crossings") >= 0 ? "#0b5d1e" : "#111111"
                                    font.family: "monospace"; font.pixelSize: 10
                                    wrapMode: Text.WordWrap
                                }
                            }
                        }
                    }

                    Text { text: "Hard Constraint Rejections (RC 12628 §1.1.6)"; color: "#000000"; font.family: "sans-serif"; font.pixelSize: 11; font.bold: true }
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: rejCol.implicitHeight + 12
                        color: "#ffffff"; border.color: colDark
                        ColumnLayout {
                            id: rejCol
                            anchors.fill: parent; anchors.margins: 6; spacing: 3
                            Repeater {
                                model: (backend.state.stats && backend.state.stats.rejections) ? backend.state.stats.rejections : []
                                delegate: RowLayout {
                                    required property var modelData
                                    Layout.fillWidth: true
                                    Text {
                                        text: modelData.rule
                                        color: "#111111"; font.family: "monospace"; font.pixelSize: 10
                                        Layout.fillWidth: true; elide: Text.ElideRight
                                    }
                                    Text {
                                        text: "" + modelData.count
                                        color: "#990000"; font.family: "monospace"; font.pixelSize: 10; font.bold: true
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // TAB 2: View 6 Schenkerian Parser Output
            ScrollView {
                anchors.fill: parent
                anchors.margins: 8
                visible: panel.activeTab === 2
                clip: true

                ColumnLayout {
                    width: panel.width - 24
                    spacing: 8

                    Text { text: "View 6 — Schenkerian Parser (RC 12628 §2.2)"; color: "#000000"; font.family: "sans-serif"; font.pixelSize: 11; font.bold: true }
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: schCol.implicitHeight + 12
                        color: "#ffffff"; border.color: colDark
                        ColumnLayout {
                            id: schCol
                            anchors.fill: parent; anchors.margins: 6; spacing: 4
                            Repeater {
                                model: (backend.state.schenker && backend.state.schenker.summary) ? backend.state.schenker.summary : []
                                delegate: Text {
                                    required property string modelData
                                    Layout.fillWidth: true
                                    text: modelData
                                    color: "#111111"; font.family: "monospace"; font.pixelSize: 10
                                    wrapMode: Text.WordWrap
                                }
                            }
                        }
                    }

                    Text { text: "Descant (Soprano) Parse Symbols"; color: "#000000"; font.family: "sans-serif"; font.pixelSize: 11; font.bold: true }
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: descCol.implicitHeight + 12
                        color: "#ffffff"; border.color: colDark
                        ColumnLayout {
                            id: descCol
                            anchors.fill: parent; anchors.margins: 6; spacing: 2
                            Repeater {
                                model: (backend.state.schenker && backend.state.schenker.descantSlurs) ? backend.state.schenker.descantSlurs : []
                                delegate: Text {
                                    required property var modelData
                                    text: modelData.label + "  [level=" + modelData.level + "]"
                                    color: modelData.kind === "urlinie" ? "#990000" : "#003388"
                                    font.family: "monospace"; font.pixelSize: 10
                                }
                            }
                        }
                    }

                    Text { text: "Bass (Bassbrechung) Parse Symbols"; color: "#000000"; font.family: "sans-serif"; font.pixelSize: 11; font.bold: true }
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: bassCol.implicitHeight + 12
                        color: "#ffffff"; border.color: colDark
                        ColumnLayout {
                            id: bassCol
                            anchors.fill: parent; anchors.margins: 6; spacing: 2
                            Repeater {
                                model: (backend.state.schenker && backend.state.schenker.bassSlurs) ? backend.state.schenker.bassSlurs : []
                                delegate: Text {
                                    required property var modelData
                                    text: modelData.label + "  [level=" + modelData.level + "]"
                                    color: (modelData.kind === "td" || modelData.kind === "dt") ? "#990000" : "#553311"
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
